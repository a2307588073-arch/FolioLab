//! HTTP/1.1 and WebSocket use the same byte stream. For a Windows host and
//! its own UI, use an OS-local pipe instead of relying on TCP hairpinning.
use axum::body::Body;
use hyper::{body::Incoming, Request, Response};
use hyper_util::rt::TokioIo;
use std::{net::SocketAddr, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};

pub(super) trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

#[cfg(windows)]
fn pipe(port: u16) -> String {
    format!(r"\\.\pipe\LocalPaperVault-v6-{port}")
}

#[cfg(windows)]
pub(super) mod local {
    use super::*;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    struct Listener {
        pending: NamedPipeServer,
        address: SocketAddr,
    }
    impl axum::serve::Listener for Listener {
        type Io = NamedPipeServer;
        type Addr = SocketAddr;
        async fn accept(&mut self) -> (Self::Io, Self::Addr) {
            loop {
                if self.pending.connect().await.is_err() {
                    let _ = self.pending.disconnect();
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    continue;
                }
                match ServerOptions::new()
                    .reject_remote_clients(true)
                    .create(pipe(self.address.port()))
                {
                    Ok(next) => return (std::mem::replace(&mut self.pending, next), self.address),
                    Err(_) => {
                        let _ = self.pending.disconnect();
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        }
        fn local_addr(&self) -> std::io::Result<SocketAddr> {
            Ok(self.address)
        }
    }

    pub fn serve(port: u16, app: axum::Router) -> Result<(), String> {
        let pending = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(pipe(port))
            .map_err(|e| format!("无法创建本机连接端点：{e}"))?;
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = Listener { pending, address };
        let app = app.layer(axum::Extension(axum::extract::ConnectInfo(address)));
        tokio::spawn(async move {
            let _ = axum::serve(listener, app.into_make_service()).await;
        });
        Ok(())
    }
}

pub(super) async fn connect(host_port: &str) -> Result<Box<dyn Stream>, String> {
    let trimmed = host_port.trim();
    if trimmed.is_empty() {
        return Err("群组地址格式错误。".into());
    }
    #[cfg(windows)]
    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        if addr.ip().is_loopback() {
            use tokio::net::windows::named_pipe::ClientOptions;
            // ERROR_PIPE_BUSY is transient during simultaneous HTTP and WS opens.
            for _ in 0..100 {
                match ClientOptions::new().open(pipe(addr.port())) {
                    Ok(client) => return Ok(Box::new(client)),
                    Err(e) if e.raw_os_error() == Some(231) => {
                        tokio::time::sleep(Duration::from_millis(10)).await
                    }
                    Err(_) => break,
                }
            }
        }
    }
    // Supports IPv4:port, [IPv6]:port, and DNS hostnames like lab.example.com:19876.
    let socket = tokio::time::timeout(
        Duration::from_secs(8),
        tokio::net::TcpStream::connect(trimmed),
    )
    .await
    .map_err(|_| format!("无法连接 {trimmed}，请检查服务器地址、端口防火墙与网络。"))?
    .map_err(|e| format!("连接服务器失败（{trimmed}）：{e}"))?;
    let _ = socket.set_nodelay(true);
    Ok(Box::new(socket))
}

pub(super) async fn request(
    addr: &str,
    request: Request<Body>,
) -> Result<Response<Incoming>, String> {
    let io = TokioIo::new(connect(addr).await?);
    let (mut conn, driver) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| e.to_string())?;
    tokio::spawn(async move {
        let _ = driver.await;
    });
    tokio::time::timeout(Duration::from_secs(300), conn.send_request(request))
        .await
        .map_err(|_| "群组 HTTP 请求超时。".to_owned())?
        .map_err(|e| e.to_string())
}

pub(super) fn run<T>(
    task: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(task)
}
