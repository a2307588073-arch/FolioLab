use super::files::MAX_PDF_BYTES;
use super::transport;
use crate::collab::protocol::{DiscoveredGroup, JoinRequest, JoinResponse, SyncEvent, WsMessage};
use crate::collab::server::DISCOVERY_PORT;
use crate::models::{valid_hash, GroupInfo, UserIdentity};
use axum::{
    body::{self, Body},
    http::{header, Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::net::UdpSocket;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    atomic::{AtomicI64, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc as tokio_mpsc;
use tokio_tungstenite::tungstenite::Message;

pub(crate) fn address(value: &str) -> Result<String, String> {
    let addr = value
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .parse::<std::net::SocketAddr>()
        .map_err(|_| "请输入 IP:端口，例如 192.168.1.42:19876。".to_string())?;
    if addr.port() == 0 || addr.ip().is_unspecified() || addr.ip().is_multicast() {
        return Err("无效的群组地址。".into());
    }
    Ok(addr.to_string())
}

async fn json_response<T: serde::de::DeserializeOwned>(
    addr: &str,
    request: Request<Body>,
) -> Result<T, String> {
    let read = async {
        let response = transport::request(addr, request).await?;
        if response.status() != StatusCode::OK {
            return Err(match response.status().as_u16() {
                401 => "邀请码、访问令牌或成员身份无效。已加入的群组请使用重新连接。".to_owned(),
                429 => "尝试次数过多，请一分钟后重试。".to_owned(),
                code => format!("群组 HTTP 请求失败（{code}）。"),
            });
        }
        let buf = body::to_bytes(Body::new(response.into_body()), 8 * 1024 * 1024)
            .await
            .map_err(|e| e.to_string())?;
        serde_json::from_slice(&buf).map_err(|e| format!("解析群组响应失败：{e}"))
    };
    tokio::time::timeout(Duration::from_secs(30), read)
        .await
        .map_err(|_| "群组响应超时。")?
}

pub(crate) fn join_group(host_addr: &str, req: &JoinRequest) -> Result<JoinResponse, String> {
    let addr = address(host_addr)?;
    let request = Request::post("/api/join")
        .header(header::HOST, &addr)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(req).map_err(|e| e.to_string())?,
        ))
        .map_err(|e| e.to_string())?;
    transport::run(json_response(&addr, request))
}

pub(crate) fn fetch_sync_events(
    host_addr: &str,
    token: &str,
    since: i64,
) -> Result<Vec<SyncEvent>, String> {
    let addr = address(host_addr)?;
    let request = Request::get(format!("/api/sync?since={since}"))
        .header(header::HOST, &addr)
        .header("X-Group-Token", token)
        .body(Body::empty())
        .map_err(|e| e.to_string())?;
    transport::run(json_response(&addr, request))
}

pub(crate) fn upload_group_pdf(
    host_addr: &str,
    token: &str,
    sha256: &str,
    pdf_path: &Path,
    progress: impl FnMut(u64, u64) + Send + 'static,
) -> Result<(), String> {
    if !valid_hash(sha256) {
        return Err("无效的文件哈希。".into());
    }
    let addr = address(host_addr)?;
    transport::run(async {
        let head = Request::head(format!("/api/files/{sha256}"))
            .header(header::HOST, &addr)
            .header("X-Group-Token", token)
            .body(Body::empty())
            .map_err(|e| e.to_string())?;
        match transport::request(&addr, head).await?.status() {
            StatusCode::OK => return Ok(()),
            StatusCode::NOT_FOUND => {}
            code => return Err(format!("检查群组文件失败：{code}")),
        }
        let file = tokio::fs::File::open(pdf_path)
            .await
            .map_err(|e| e.to_string())?;
        let size = file.metadata().await.map_err(|e| e.to_string())?.len();
        if size == 0 || size > MAX_PDF_BYTES {
            return Err("文件为空或超过 1 GiB。".into());
        }
        let stream = futures_util::stream::try_unfold(
            (file, 0_u64, progress),
            move |(mut file, sent, mut progress)| async move {
                let mut buf = vec![0; 64 * 1024];
                let n = file.read(&mut buf).await?;
                buf.truncate(n);
                let sent = sent + n as u64;
                if n > 0 {
                    progress(sent, size);
                }
                Ok::<_, std::io::Error>((n > 0).then_some((buf, (file, sent, progress))))
            },
        );
        let req = Request::post("/api/files/upload")
            .header(header::HOST, &addr)
            .header("X-Group-Token", token)
            .header("X-SHA256", sha256)
            .header(header::CONTENT_TYPE, "application/pdf")
            .header(header::CONTENT_LENGTH, size)
            .body(Body::from_stream(stream))
            .map_err(|e| e.to_string())?;
        let status = transport::request(&addr, req).await?.status();
        if !matches!(status, StatusCode::OK | StatusCode::CREATED) {
            return Err(format!("PDF 上传失败，请核对文件格式与哈希（{status}）。"));
        }
        Ok(())
    })
}

pub(crate) fn download_group_pdf(
    host_addr: &str,
    token: &str,
    sha256: &str,
    dest_path: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    if !valid_hash(sha256) {
        return Err("无效的文件哈希。".into());
    }
    if dest_path.is_file() && crate::pdf_tools::file_hash(dest_path)? == sha256 {
        return Ok(());
    }
    if let Some(dir) = dest_path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let addr = address(host_addr)?;
    let partial = dest_path.with_extension("part");
    let mut offset = fs::metadata(&partial).map_or(0, |m| m.len());
    if offset > 0 && crate::pdf_tools::file_hash(&partial)? == sha256 {
        return fs::rename(&partial, dest_path).map_err(|e| e.to_string());
    }
    transport::run(async {
        let get = |n: u64| {
            let mut req = Request::get(format!("/api/files/{sha256}"))
                .header(header::HOST, &addr)
                .header("X-Group-Token", token);
            if n > 0 {
                req = req.header(header::RANGE, format!("bytes={n}-"));
            }
            req.body(Body::empty()).map_err(|e| e.to_string())
        };
        let mut resp = transport::request(&addr, get(offset)?).await?;
        if resp.status() == StatusCode::RANGE_NOT_SATISFIABLE && offset > 0 {
            offset = 0;
            resp = transport::request(&addr, get(0)?).await?;
        }
        match resp.status() {
            StatusCode::OK => offset = 0,
            StatusCode::PARTIAL_CONTENT
                if resp
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|s| s.to_str().ok())
                    .is_some_and(|s| s.starts_with(&format!("bytes {offset}-"))) => {}
            code => return Err(format!("群组返回错误的下载状态或分段范围（{code}）。")),
        }
        let size = resp
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|s| s.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .and_then(|n| n.checked_add(offset))
            .filter(|n| *n <= MAX_PDF_BYTES)
            .ok_or("文件过大或长度异常。")?;
        let mut stream = Body::new(resp.into_body()).into_data_stream();
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(offset > 0)
            .truncate(offset == 0)
            .open(&partial)
            .map_err(|e| e.to_string())?;
        let mut bytes = offset;
        let mut last = Instant::now();
        progress(bytes, size);
        while let Some(data) = tokio::time::timeout(Duration::from_secs(30), stream.next())
            .await
            .map_err(|_| "下载超时。")?
        {
            let data = data.map_err(|e| e.to_string())?;
            bytes += data.len() as u64;
            if bytes > size {
                return Err("文件超过声明的大小。".into());
            }
            file.write_all(&data).map_err(|e| e.to_string())?;
            if last.elapsed() >= Duration::from_millis(75) || bytes == size {
                progress(bytes, size);
                last = Instant::now();
            }
        }
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        if bytes != size {
            return Err("下载中断，再次下载将继续传输。".into());
        }
        if crate::pdf_tools::file_hash(&partial)? != sha256 {
            let _ = fs::remove_file(&partial);
            return Err("SHA-256 校验失败，未打开该文件，请重新下载。".into());
        }
        fs::rename(&partial, dest_path).map_err(|e| e.to_string())
    })
}

/// Listen briefly for LAN UDP discovery beacons from group hosts.
pub(crate) fn discover_lan_groups(timeout_ms: u64) -> Result<Vec<DiscoveredGroup>, String> {
    let mut found: HashMap<String, DiscoveredGroup> = HashMap::new();
    let sock = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))
        .map_err(|e| format!("无法监听发现端口，可手动直连：{e}"))?;
    sock.set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 2048];
    while Instant::now() < deadline {
        if let Ok((len, source)) = sock.recv_from(&mut buf) {
            if let Ok(mut info) = serde_json::from_slice::<DiscoveredGroup>(&buf[..len]) {
                let Ok(addr) = info.host_addr.parse::<std::net::SocketAddr>() else {
                    continue;
                };
                if uuid::Uuid::parse_str(&info.group_id).is_err()
                    || info.group_name.chars().count() > 100
                {
                    continue;
                }
                info.host_addr = std::net::SocketAddr::new(source.ip(), addr.port()).to_string();
                found.insert(info.group_id.clone(), info);
            }
        }
    }
    Ok(found.into_values().collect())
}

pub(crate) enum Incoming {
    Ready,
    Offline(String),
    Message(Box<WsMessage>),
    Replay(Vec<SyncEvent>),
}

#[derive(Clone, Default)]
pub(crate) struct Wakeup(Arc<std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>>);
impl Wakeup {
    pub fn install(&self, make: impl FnOnce() -> Box<dyn Fn() + Send + Sync>) {
        self.0.get_or_init(make);
    }
    pub fn notify(&self) {
        if let Some(callback) = self.0.get() {
            callback();
        }
    }
}
struct Events {
    tx: mpsc::Sender<Incoming>,
    wake: Wakeup,
}
impl Events {
    fn send(&self, event: Incoming) -> Result<(), ()> {
        self.tx.send(event).map_err(|_| ())?;
        self.wake.notify();
        Ok(())
    }
}

pub(crate) struct CollabConnection {
    out_tx: tokio_mpsc::UnboundedSender<String>,
    in_rx: Receiver<Incoming>,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
    committed: Arc<AtomicI64>,
}

impl Drop for CollabConnection {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl CollabConnection {
    pub fn connect(group: GroupInfo, user: UserIdentity, wake: Wakeup) -> Self {
        let (out_tx, mut out_rx) = tokio_mpsc::unbounded_channel::<String>();
        let (tx, in_rx) = mpsc::channel();
        let in_tx = Events { tx, wake };
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
        let committed = Arc::new(AtomicI64::new(group.last_seq));
        let last = committed.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let keep_connected = async {
                    loop {
                        let result = session(&group, &user, &last, &in_tx, &mut out_rx).await;
                        let message = result.err().unwrap_or_else(|| "连接中断".into());
                        if in_tx.send(Incoming::Offline(message)).is_err() {
                            return;
                        }
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                };
                tokio::select! { _=shutdown_rx=>{}, _=keep_connected=>{} }
            });
        });
        Self {
            out_tx,
            in_rx,
            shutdown_tx: Some(shutdown_tx),
            committed,
        }
    }

    pub fn mark_committed(&self, seq: i64) {
        self.committed.fetch_max(seq, Ordering::Release);
    }
    pub fn send(&self, msg: &WsMessage) -> Result<(), String> {
        let json = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        self.out_tx
            .send(json)
            .map_err(|_| "群组连接已关闭".to_owned())
    }
    pub fn poll(&self) -> Vec<Incoming> {
        let mut batch = vec![];
        for event in self.in_rx.try_iter().take(96) {
            let replay = matches!(&event, Incoming::Replay(_));
            batch.push(event);
            if replay {
                break;
            }
        }
        batch
    }
}

async fn session(
    group: &GroupInfo,
    user: &UserIdentity,
    committed: &AtomicI64,
    tx: &Events,
    out_rx: &mut tokio_mpsc::UnboundedReceiver<String>,
) -> Result<(), String> {
    while out_rx.try_recv().is_ok() {} // SQLite outbox is replayed on Ready.
    let addr = address(&group.host_addr)?;
    let ws_url = format!(
        "ws://{addr}/ws?token={}&user_id={}&user_name={}&user_color={}",
        url_encode(&group.access_token),
        url_encode(&user.user_id),
        url_encode(&user.user_name),
        url_encode(&user.user_color)
    );
    let (stream, _) = tokio::time::timeout(
        Duration::from_secs(8),
        tokio_tungstenite::client_async(&ws_url, transport::connect(&addr).await?),
    )
    .await
    .map_err(|_| "连接超时")?
    .map_err(|_| "无法连接群主，请检查地址和访问令牌")?;
    let (mut write, mut read) = stream.split();
    let mut since = committed.load(Ordering::Acquire);
    loop {
        let host = addr.clone();
        let token = group.access_token.clone();
        let backlog = tokio::task::spawn_blocking(move || fetch_sync_events(&host, &token, since))
            .await
            .map_err(|e| e.to_string())??;
        if backlog.is_empty() {
            break;
        }
        for event in &backlog {
            if event.seq != since + 1 {
                return Err("同步日志不连续".into());
            }
            since = event.seq;
        }
        tx.send(Incoming::Replay(backlog))
            .map_err(|_| "接收端已关闭")?;
    }
    tx.send(Incoming::Ready).map_err(|_| "接收端已关闭")?;
    loop {
        tokio::select! {
            outgoing=out_rx.recv()=>{
                let Some(json)=outgoing else{break};
                tokio::time::timeout(Duration::from_secs(15),write.send(Message::Text(json.into())))
                    .await.map_err(|_|"发送超时")?.map_err(|_|"发送失败")?;
            }
            next=tokio::time::timeout(Duration::from_secs(45),read.next())=>{
                match next {
                    Ok(Some(Ok(Message::Text(text))))=>{
                        let msg=serde_json::from_str::<WsMessage>(&text).map_err(|_|"消息格式错误")?;
                        tx.send(Incoming::Message(Box::new(msg))).map_err(|_|"接收端已关闭")?;
                    }
                    Ok(Some(Ok(Message::Ping(bytes))))=>{
                        write.send(Message::Pong(bytes)).await.map_err(|_|"心跳失败")?;
                    }
                    Ok(Some(Ok(Message::Close(_))))=>break,
                    Ok(Some(Ok(_)))=>{},
                    _=>break,
                }
            }
        }
    }
    Ok(())
}

fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
