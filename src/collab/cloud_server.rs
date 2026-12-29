//! Multi-group cloud relay & storage server for FolioLab.
//! Hosts unlimited independent collaboration rooms over a single public IP:Port (e.g. 0.0.0.0:19876),
//! requiring no domain name or ICP filing. All group journals, members, PINs, and PDFs persist on disk.
use super::files::{handle_download, handle_upload};
use super::protocol::{
    AccountGroupRecord, AuthLoginRequest, AuthProfileRequest, AuthRegisterRequest, AuthResponse,
    CreateGroupRequest, CreateGroupResponse, JoinRequest,
};
use super::server::{handle_join_with_prefix, handle_sync, handle_ws, HubState, SyncQuery, WsQuery};
use super::store::valid_profile;
use crate::models::{now, valid_color, GroupInfo};
use axum::body::Body;
use axum::extract::{ws::WebSocketUpgrade, ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::SocketAddr;
#[cfg(test)]
use std::path::Path as FsPath;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const PASSWORD_ROUNDS: u32 = 50_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RoomMeta {
    owner_id: String,
    group: GroupInfo,
}

struct AccountRow {
    user_id: String,
    username: String,
    display_name: String,
    user_color: String,
    password_salt: String,
    password_hash: String,
}

struct CloudInner {
    data_dir: PathBuf,
    server_key: Option<String>,
    accounts_db: Connection,
    hubs: HashMap<String, HubState>,
    join_attempts: HashMap<std::net::IpAddr, (Instant, u16)>,
    auth_attempts: HashMap<std::net::IpAddr, (Instant, u16)>,
    create_attempts: HashMap<std::net::IpAddr, (Instant, u16)>,
}

fn hash_password(password: &str, salt: &str) -> String {
    let mut buf = format!("{salt}:{password}").into_bytes();
    let mut digest = [0u8; 32];
    for _ in 0..PASSWORD_ROUNDS {
        let mut h = Sha256::new();
        h.update(&buf);
        h.update(salt.as_bytes());
        digest = h.finalize().into();
        buf = digest.to_vec();
    }
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn valid_username(u: &str) -> bool {
    let len = u.chars().count();
    (3..=32).contains(&len)
        && !u.chars().any(|c| c.is_whitespace() || c.is_control())
        && u.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn init_accounts_db(path: &std::path::Path) -> Result<Connection, String> {
    let db = Connection::open(path).map_err(|e| format!("无法打开账号数据库：{e}"))?;
    db.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS accounts (
             user_id TEXT PRIMARY KEY,
             username TEXT NOT NULL UNIQUE COLLATE NOCASE,
             display_name TEXT NOT NULL,
             user_color TEXT NOT NULL,
             password_salt TEXT NOT NULL,
             password_hash TEXT NOT NULL,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS sessions (
             token TEXT PRIMARY KEY,
             user_id TEXT NOT NULL,
             created_at TEXT NOT NULL,
             FOREIGN KEY(user_id) REFERENCES accounts(user_id) ON DELETE CASCADE
         );",
    )
    .map_err(|e| format!("初始化账号表失败：{e}"))?;
    Ok(db)
}

#[derive(Clone)]
pub(crate) struct CloudState {
    inner: Arc<Mutex<CloudInner>>,
}

impl CloudState {
    pub fn open(data_dir: PathBuf, server_key: Option<String>) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir).map_err(|e| format!("无法创建数据目录：{e}"))?;
        let accounts_db = init_accounts_db(&data_dir.join("accounts.sqlite3"))?;
        let mut hubs = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&data_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let meta_path = path.join("meta.json");
                let Ok(raw) = std::fs::read_to_string(&meta_path) else {
                    continue;
                };
                let Ok(meta) = serde_json::from_str::<RoomMeta>(&raw) else {
                    continue;
                };
                if Uuid::parse_str(&meta.group.id).is_err() {
                    continue;
                }
                if let Ok(hub) = HubState::open(meta.group.clone(), meta.owner_id, path) {
                    hubs.insert(meta.group.id, hub);
                }
            }
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(CloudInner {
                data_dir,
                server_key: server_key
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
                accounts_db,
                hubs,
                join_attempts: HashMap::new(),
                auth_attempts: HashMap::new(),
                create_attempts: HashMap::new(),
            })),
        })
    }

    pub fn group_count(&self) -> usize {
        self.inner.lock().unwrap().hubs.len()
    }

    fn get_hub(&self, group_id: &str) -> Option<HubState> {
        self.inner.lock().unwrap().hubs.get(group_id).cloned()
    }

    fn groups_for_user(&self, user_id: &str) -> Vec<AccountGroupRecord> {
        let hubs: Vec<HubState> = self.inner.lock().unwrap().hubs.values().cloned().collect();
        let mut groups: Vec<AccountGroupRecord> = hubs
            .iter()
            .filter_map(|h| h.account_group_record(user_id))
            .collect();
        groups.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.group_name.cmp(&b.group_name)));
        groups
    }
}

pub(crate) fn cloud_router(state: CloudState) -> Router {
    Router::new()
        .route("/api/health", get(handle_health))
        .route("/api/auth/register", post(handle_auth_register))
        .route("/api/auth/login", post(handle_auth_login))
        .route("/api/auth/groups", get(handle_auth_groups))
        .route("/api/auth/profile", post(handle_auth_profile))
        .route("/api/auth/logout", post(handle_auth_logout))
        .route("/api/groups/create", post(handle_create_group))
        .route("/api/join", post(handle_root_join))
        .route("/g/{group_id}/api/join", post(handle_group_join))
        .route("/g/{group_id}/api/sync", get(handle_group_sync))
        .route("/g/{group_id}/api/dissolve", post(handle_group_dissolve))
        .route("/g/{group_id}/api/files/upload", post(handle_group_upload))
        .route("/g/{group_id}/api/files/{sha256}", get(handle_group_download))
        .route("/g/{group_id}/ws", get(handle_group_ws))
        .with_state(state)
}

#[allow(dead_code)]
pub(crate) async fn serve_cloud(
    bind: SocketAddr,
    data_dir: PathBuf,
    server_key: Option<String>,
) -> Result<(), String> {
    let state = CloudState::open(data_dir, server_key)?;
    let count = state.group_count();
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|e| format!("监听 {bind} 失败：{e}"))?;
    let actual = listener.local_addr().unwrap_or(bind);
    println!("FolioLab Cloud Server listening on http://{actual} (loaded {count} group(s))");
    axum::serve(
        listener,
        cloud_router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .map_err(|e| format!("服务器运行异常：{e}"))
}

#[cfg(test)]
pub(crate) struct RunningCloudServer {
    pub addr: String,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

#[cfg(test)]
impl Drop for RunningCloudServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

#[cfg(test)]
pub(crate) fn start_test_cloud_server(
    data_dir: &FsPath,
    server_key: Option<String>,
) -> Result<RunningCloudServer, String> {
    let state = CloudState::open(data_dir.to_path_buf(), server_key)?;
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<SocketAddr, String>>();
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
        else {
            let _ = ready_tx.send(Err("Failed to build tokio runtime".into()));
            return;
        };
        rt.block_on(async move {
            let listener = match tokio::net::TcpListener::bind(("127.0.0.1", 0)).await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
            };
            let actual = listener.local_addr().unwrap();
            let _ = ready_tx.send(Ok(actual));
            let _ = axum::serve(
                listener,
                cloud_router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await;
        });
    });
    let actual = ready_rx
        .recv_timeout(Duration::from_secs(10))
        .map_err(|_| "Cloud server failed to start".to_owned())??;
    Ok(RunningCloudServer {
        addr: actual.to_string(),
        shutdown_tx: Some(shutdown_tx),
    })
}

async fn handle_health(State(cloud): State<CloudState>) -> impl IntoResponse {
    let groups = cloud.group_count();
    Json(serde_json::json!({
        "ok": true,
        "service": "foliolab-server",
        "version": env!("CARGO_PKG_VERSION"),
        "groups": groups,
        "accounts": true,
    }))
}

fn is_rate_limited(
    map: &mut HashMap<std::net::IpAddr, (Instant, u16)>,
    ip: std::net::IpAddr,
    limit: u16,
) -> bool {
    let now_at = Instant::now();
    map.retain(|_, (at, _)| now_at.duration_since(*at) < Duration::from_secs(60));
    map.get(&ip).is_some_and(|(_, count)| *count >= limit)
}

fn record_rate_attempt(
    map: &mut HashMap<std::net::IpAddr, (Instant, u16)>,
    ip: std::net::IpAddr,
) {
    let now_at = Instant::now();
    map.retain(|_, (at, _)| now_at.duration_since(*at) < Duration::from_secs(60));
    let entry = map.entry(ip).or_insert((now_at, 0));
    entry.1 = entry.1.saturating_add(1);
}

fn account_by_token(db: &Connection, headers: &HeaderMap) -> Option<(String, AccountRow)> {
    let token = headers.get("x-auth-token")?.to_str().ok()?.trim().to_owned();
    if token.is_empty() {
        return None;
    }
    let row = db
        .query_row(
            "SELECT a.user_id, a.username, a.display_name, a.user_color, a.password_salt, a.password_hash
             FROM sessions s JOIN accounts a ON a.user_id = s.user_id
             WHERE s.token = ?1",
            [&token],
            |r| {
                Ok(AccountRow {
                    user_id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    user_color: r.get(3)?,
                    password_salt: r.get(4)?,
                    password_hash: r.get(5)?,
                })
            },
        )
        .ok()?;
    Some((token, row))
}

async fn handle_auth_register(
    State(cloud): State<CloudState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<AuthRegisterRequest>,
) -> Response {
    let username = req.username.trim().to_owned();
    if !valid_username(&username) {
        return (
            StatusCode::BAD_REQUEST,
            "用户名需为 3–32 位字母、数字、中文或 _ - .，不能含空格。",
        )
            .into_response();
    }
    if req.password.len() < 6 || req.password.len() > 128 {
        return (StatusCode::BAD_REQUEST, "密码长度需为 6–128 位。").into_response();
    }
    let display_name = if req.display_name.trim().is_empty() {
        username.clone()
    } else {
        req.display_name.trim().to_owned()
    };
    if display_name.chars().count() > 40 || display_name.chars().any(char::is_control) {
        return (StatusCode::BAD_REQUEST, "昵称需为 1–40 个有效字符。").into_response();
    }
    let user_color = if valid_color(&req.user_color) {
        req.user_color.clone()
    } else {
        "#CC785C".to_owned()
    };

    // Check rate limit before expensive hashing, and compute the password hash off the mutex lock.
    {
        let mut inner = cloud.inner.lock().unwrap();
        if is_rate_limited(&mut inner.auth_attempts, addr.ip(), 20) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
    }
    let salt = Uuid::new_v4().simple().to_string();
    let password_for_hash = req.password.clone();
    let salt_for_hash = salt.clone();
    let Ok(pw_hash) = tokio::task::spawn_blocking(move || {
        hash_password(&password_for_hash, &salt_for_hash)
    })
    .await
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let (auth_token, user_id) = {
        let mut inner = cloud.inner.lock().unwrap();
        if is_rate_limited(&mut inner.auth_attempts, addr.ip(), 20) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        let exists: Option<String> = inner
            .accounts_db
            .query_row(
                "SELECT user_id FROM accounts WHERE username = ?1 COLLATE NOCASE",
                [&username],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if exists.is_some() {
            record_rate_attempt(&mut inner.auth_attempts, addr.ip());
            return (StatusCode::CONFLICT, "该用户名已被注册，请换一个或直接登录。").into_response();
        }

        // Only adopt an existing unclaimed user_id if either no room references it yet OR the caller
        // presents a valid (group_id, access_token) proof belonging to that user_id on this server.
        let mut chosen_user_id = Uuid::new_v4().to_string();
        if let Some(candidate) = req.existing_user_id.as_deref().map(str::trim) {
            if Uuid::parse_str(candidate).is_ok() {
                let claimed: Option<String> = inner
                    .accounts_db
                    .query_row(
                        "SELECT user_id FROM accounts WHERE user_id = ?1",
                        [candidate],
                        |r| r.get(0),
                    )
                    .optional()
                    .unwrap_or(None);
                if claimed.is_none() {
                    let referenced_by_room = inner.hubs.values().any(|h| h.has_user(candidate));
                    let has_valid_proof = req.claim_proofs.iter().any(|proof| {
                        inner
                            .hubs
                            .get(proof.group_id.trim())
                            .is_some_and(|h| h.verify_member_token(candidate, proof.access_token.trim()))
                    });
                    if !referenced_by_room || has_valid_proof {
                        chosen_user_id = candidate.to_owned();
                    }
                }
            }
        }

        let created = now();
        if let Err(err) = inner.accounts_db.execute(
            "INSERT INTO accounts(user_id, username, display_name, user_color, password_salt, password_hash, created_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![chosen_user_id, username, display_name, user_color, salt, pw_hash, created],
        ) {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("创建账号失败：{err}")).into_response();
        }

        let token = Uuid::new_v4().to_string();
        if let Err(err) = inner.accounts_db.execute(
            "INSERT INTO sessions(token, user_id, created_at) VALUES(?1, ?2, ?3)",
            params![token, chosen_user_id, created],
        ) {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("创建登录会话失败：{err}")).into_response();
        }
        (token, chosen_user_id)
    };

    let groups = cloud.groups_for_user(&user_id);
    Json(AuthResponse {
        auth_token,
        user_id,
        username,
        display_name,
        user_color,
        groups,
    })
    .into_response()
}

async fn handle_auth_login(
    State(cloud): State<CloudState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<AuthLoginRequest>,
) -> Response {
    let username = req.username.trim().to_owned();
    if username.is_empty() || req.password.is_empty() {
        return (StatusCode::BAD_REQUEST, "请输入用户名和密码。").into_response();
    }

    // Fetch account under short lock, then run password KDF off-lock (with dummy hash on miss).
    let maybe_acc: Option<AccountRow> = {
        let mut inner = cloud.inner.lock().unwrap();
        if is_rate_limited(&mut inner.auth_attempts, addr.ip(), 20) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        inner
            .accounts_db
            .query_row(
                "SELECT user_id, username, display_name, user_color, password_salt, password_hash
                 FROM accounts WHERE username = ?1 COLLATE NOCASE",
                [&username],
                |r| {
                    Ok(AccountRow {
                        user_id: r.get(0)?,
                        username: r.get(1)?,
                        display_name: r.get(2)?,
                        user_color: r.get(3)?,
                        password_salt: r.get(4)?,
                        password_hash: r.get(5)?,
                    })
                },
            )
            .optional()
            .unwrap_or(None)
    };

    let salt_for_check = maybe_acc
        .as_ref()
        .map(|a| a.password_salt.clone())
        .unwrap_or_else(|| "00000000000000000000000000000000".to_owned());
    let password_for_check = req.password.clone();
    let Ok(computed) = tokio::task::spawn_blocking(move || {
        hash_password(&password_for_check, &salt_for_check)
    })
    .await
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let (auth_token, acc) = {
        let mut inner = cloud.inner.lock().unwrap();
        let Some(acc) = maybe_acc else {
            record_rate_attempt(&mut inner.auth_attempts, addr.ip());
            return (StatusCode::UNAUTHORIZED, "用户名或密码不正确。").into_response();
        };
        if !constant_time_eq(&computed, &acc.password_hash) {
            record_rate_attempt(&mut inner.auth_attempts, addr.ip());
            return (StatusCode::UNAUTHORIZED, "用户名或密码不正确。").into_response();
        }
        let token = Uuid::new_v4().to_string();
        if let Err(err) = inner.accounts_db.execute(
            "INSERT INTO sessions(token, user_id, created_at) VALUES(?1, ?2, ?3)",
            params![token, acc.user_id, now()],
        ) {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("创建登录会话失败：{err}")).into_response();
        }
        (token, acc)
    };

    let groups = cloud.groups_for_user(&acc.user_id);
    Json(AuthResponse {
        auth_token,
        user_id: acc.user_id,
        username: acc.username,
        display_name: acc.display_name,
        user_color: acc.user_color,
        groups,
    })
    .into_response()
}

async fn handle_auth_groups(State(cloud): State<CloudState>, headers: HeaderMap) -> Response {
    let Some((token, acc)) = ({
        let inner = cloud.inner.lock().unwrap();
        account_by_token(&inner.accounts_db, &headers)
    }) else {
        return (StatusCode::UNAUTHORIZED, "登录会话已失效，请重新登录。").into_response();
    };
    let groups = cloud.groups_for_user(&acc.user_id);
    Json(AuthResponse {
        auth_token: token,
        user_id: acc.user_id,
        username: acc.username,
        display_name: acc.display_name,
        user_color: acc.user_color,
        groups,
    })
    .into_response()
}

async fn handle_auth_profile(
    State(cloud): State<CloudState>,
    headers: HeaderMap,
    Json(req): Json<AuthProfileRequest>,
) -> Response {
    let display_name = req.display_name.trim().to_owned();
    if display_name.is_empty()
        || display_name.chars().count() > 40
        || display_name.chars().any(char::is_control)
        || !valid_color(&req.user_color)
    {
        return (StatusCode::BAD_REQUEST, "请输入 1–40 字的有效昵称和颜色。").into_response();
    }
    let inner = cloud.inner.lock().unwrap();
    let Some((_, acc)) = account_by_token(&inner.accounts_db, &headers) else {
        return (StatusCode::UNAUTHORIZED, "登录会话已失效，请重新登录。").into_response();
    };
    if let Err(err) = inner.accounts_db.execute(
        "UPDATE accounts SET display_name = ?1, user_color = ?2 WHERE user_id = ?3",
        params![display_name, req.user_color, acc.user_id],
    ) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn handle_auth_logout(State(cloud): State<CloudState>, headers: HeaderMap) -> Response {
    if let Some(token) = headers.get("x-auth-token").and_then(|v| v.to_str().ok()) {
        let inner = cloud.inner.lock().unwrap();
        let _ = inner
            .accounts_db
            .execute("DELETE FROM sessions WHERE token = ?1", [token.trim()]);
    }
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn handle_create_group(
    State(cloud): State<CloudState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CreateGroupRequest>,
) -> Response {
    let group_name = req.group_name.trim().to_owned();
    if group_name.is_empty()
        || group_name.chars().count() > 80
        || group_name.chars().any(char::is_control)
    {
        return (StatusCode::BAD_REQUEST, "群组名称需为 1–80 个有效字符。").into_response();
    }
    if !valid_profile(&req.user_id, &req.user_name, &req.user_color) {
        return (StatusCode::BAD_REQUEST, "创建者身份信息无效。").into_response();
    }

    let mut inner = cloud.inner.lock().unwrap();
    if is_rate_limited(&mut inner.create_attempts, addr.ip(), 10) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    if let Some(expected_key) = inner.server_key.clone() {
        let provided = req.server_key.as_deref().unwrap_or("").trim();
        if !constant_time_eq(provided, &expected_key) {
            record_rate_attempt(&mut inner.create_attempts, addr.ip());
            return (StatusCode::FORBIDDEN, "服务器创建口令不正确。").into_response();
        }
    }

    // Bind room ownership to the authenticated account if X-Auth-Token is provided;
    // block unauthenticated callers from impersonating an already-registered account's user_id.
    let owner_id = if headers.get("x-auth-token").is_some() {
        let Some((_, acc)) = account_by_token(&inner.accounts_db, &headers) else {
            record_rate_attempt(&mut inner.create_attempts, addr.ip());
            return (StatusCode::UNAUTHORIZED, "登录会话已失效，请重新登录。").into_response();
        };
        acc.user_id
    } else {
        let claimed: Option<String> = inner
            .accounts_db
            .query_row(
                "SELECT user_id FROM accounts WHERE user_id = ?1",
                [&req.user_id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if claimed.is_some() {
            record_rate_attempt(&mut inner.create_attempts, addr.ip());
            return (StatusCode::UNAUTHORIZED, "该用户已绑定云端账号，请先登录后再创建群组。").into_response();
        }
        req.user_id.clone()
    };
    record_rate_attempt(&mut inner.create_attempts, addr.ip());

    let existing_pins: Vec<String> = inner.hubs.values().map(HubState::group_pin).collect();
    let mut pin = String::new();
    for _ in 0..64 {
        let candidate = format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000);
        if !existing_pins.iter().any(|p| p == &candidate) {
            pin = candidate;
            break;
        }
    }
    if pin.is_empty() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "无法分配唯一邀请码。").into_response();
    }

    let group_id = Uuid::new_v4().to_string();
    let token = Uuid::new_v4().to_string();
    let group = GroupInfo {
        id: group_id.clone(),
        name: group_name.clone(),
        role: "host".to_owned(),
        host_addr: String::new(),
        pin: pin.clone(),
        access_token: token.clone(),
        last_seq: 0,
        created_at: now(),
    };
    let room_dir = inner.data_dir.join(&group_id);
    if let Err(err) = std::fs::create_dir_all(&room_dir) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    let meta = RoomMeta {
        owner_id: owner_id.clone(),
        group: group.clone(),
    };
    let Ok(meta_json) = serde_json::to_string_pretty(&meta) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if let Err(err) = std::fs::write(room_dir.join("meta.json"), meta_json) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    let hub = match HubState::open(group, owner_id, room_dir) {
        Ok(h) => h,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err).into_response(),
    };
    inner.hubs.insert(group_id.clone(), hub);

    Json(CreateGroupResponse {
        group_id: group_id.clone(),
        group_name,
        pin,
        token,
        current_seq: 0,
        route_prefix: Some(format!("/g/{group_id}")),
    })
    .into_response()
}

/// Root-level `/api/join` finds the target room by its unique 6-digit PIN so classmates
/// only need `IP:19876` + `6-digit PIN` to join any cloud room.
async fn handle_root_join(
    State(cloud): State<CloudState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<JoinRequest>,
) -> Response {
    let pin = req.pin.trim().to_owned();
    let matched: Option<(String, HubState)> = {
        let mut inner = cloud.inner.lock().unwrap();
        if is_rate_limited(&mut inner.join_attempts, addr.ip(), 15) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        let found = inner
            .hubs
            .iter()
            .find(|(_, hub)| hub.group_pin() == pin)
            .map(|(gid, hub)| (gid.clone(), hub.clone()));
        if found.is_none() {
            record_rate_attempt(&mut inner.join_attempts, addr.ip());
        }
        found
    };
    let Some((group_id, hub)) = matched else {
        return (StatusCode::UNAUTHORIZED, "邀请码无效或房间不存在。").into_response();
    };
    handle_join_with_prefix(hub, addr.ip(), req, Some(format!("/g/{group_id}"))).await
}

async fn handle_group_join(
    State(cloud): State<CloudState>,
    Path(group_id): Path<String>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<JoinRequest>,
) -> Response {
    let Some(hub) = cloud.get_hub(&group_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    handle_join_with_prefix(hub, addr.ip(), req, Some(format!("/g/{group_id}"))).await
}

async fn handle_group_sync(
    State(cloud): State<CloudState>,
    Path(group_id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<SyncQuery>,
) -> Response {
    let Some(hub) = cloud.get_hub(&group_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    handle_sync(State(hub), headers, Query(q)).await
}

async fn handle_group_dissolve(
    State(cloud): State<CloudState>,
    Path(group_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let token = headers
        .get("x-group-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
        .to_owned();
    let Some(hub) = cloud.get_hub(&group_id) else {
        return (StatusCode::NOT_FOUND, "群组不存在或已被解散。").into_response();
    };
    if Uuid::parse_str(&group_id).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if !hub.is_owner_token(&token) {
        return (StatusCode::FORBIDDEN, "只有群主可以解散群组。").into_response();
    }
    let room_dir = {
        let mut inner = cloud.inner.lock().unwrap();
        inner.hubs.remove(&group_id);
        inner.data_dir.join(&group_id)
    };
    drop(hub);
    let _ = std::fs::remove_dir_all(&room_dir);
    Json(serde_json::json!({ "ok": true, "dissolved": group_id })).into_response()
}

async fn handle_group_upload(
    State(cloud): State<CloudState>,
    Path(group_id): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let Some(hub) = cloud.get_hub(&group_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    handle_upload(State(hub), headers, body).await
}

async fn handle_group_download(
    State(cloud): State<CloudState>,
    Path((group_id, sha256)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let Some(hub) = cloud.get_hub(&group_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    handle_download(State(hub), headers, Path(sha256)).await
}

async fn handle_group_ws(
    State(cloud): State<CloudState>,
    Path(group_id): Path<String>,
    Query(q): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(hub) = cloud.get_hub(&group_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    handle_ws(State(hub), Query(q), ws).await
}
