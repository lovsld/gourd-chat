//! 刷新、登出、启动恢复，以及带鉴权的 /api 请求封装（设计文档 4.3、4.4）

use reqwest::header::{AUTHORIZATION, COOKIE, ORIGIN};
use reqwest::{Client, Method, StatusCode};
use serde::de::DeserializeOwned;

use super::cookie::{REFRESH_COOKIE, extract_refresh};
use super::{AuthData, AuthState, Session, User, now_secs};
use crate::error::{AppError, AppResult};
use crate::http;
use crate::secrets::{self, StoredSession};

/// 距离过期不到这么多秒就先刷新
const REFRESH_MARGIN_SECS: i64 = 60;

/// 登录 / 两步验证 / 刷新成功后，保存刷新令牌并建立内存会话
pub async fn establish(
    state: &AuthState,
    origin: &str,
    data: AuthData,
    headers: &reqwest::header::HeaderMap,
) -> AppResult<User> {
    let refresh_token = extract_refresh(headers)
        .ok_or_else(|| AppError::Internal("服务器响应缺少刷新令牌 Cookie".into()))?;
    secrets::save_session(
        origin,
        &StoredSession { refresh_token: refresh_token.clone(), sid: data.session.sid.clone(), user_id: data.user.id },
    )?;
    *state.session.lock().await = Some(Session {
        origin: origin.to_owned(),
        access_token: data.access_token,
        access_expires_at: data.access_expires_at,
        sid: data.session.sid,
        refresh_token,
        user_id: data.user.id,
    });
    Ok(data.user)
}

/// 清掉内存和钥匙串里的登录态。会话已被服务端判定失效（吊销、重放、封禁），
/// 设备不再受信：设备 sk- 令牌一并清出钥匙串，重新登录时会从服务端重新准备。
async fn drop_session(state: &AuthState, origin: &str) -> AppResult<()> {
    crate::log_warn!("会话已失效，清除本地凭据");
    let user_id = {
        let mut guard = state.session.lock().await;
        let user_id = guard.as_ref().map(|s| s.user_id);
        *guard = None;
        user_id
    };
    secrets::delete_session(origin)?;
    if let Some(user_id) = user_id {
        secrets::delete_relay_key(origin, user_id)?;
    }
    Ok(())
}

/// 调用刷新接口。调用方必须持有 `refresh_lock`。
async fn refresh_with(client: &Client, state: &AuthState, origin: &str, stored: &StoredSession) -> AppResult<User> {
    let req = client
        .post(format!("{origin}/api/user/auth/refresh"))
        .header(COOKIE, format!("{REFRESH_COOKIE}={}", stored.refresh_token))
        .header("X-Auth-Session", &stored.sid)
        .header(ORIGIN, origin);
    let resp = http::send::<AuthData>(req).await?;
    let code = resp.body.code.clone().unwrap_or_default();
    match resp.status {
        // 令牌失效、会话被吊销、刷新令牌被重复使用：都只能重新登录
        StatusCode::UNAUTHORIZED | StatusCode::CONFLICT => {
            crate::log_warn!("刷新被拒绝（HTTP {}），需要重新登录", resp.status.as_u16());
            drop_session(state, origin).await?;
            return Err(AppError::unauthenticated());
        }
        StatusCode::FORBIDDEN if code == "AUTH_ORIGIN_FORBIDDEN" => {
            crate::log_warn!("刷新被拒绝：请求来源未被服务器信任");
            return Err(AppError::Api("服务器拒绝了本机的请求来源，请联系管理员".into()));
        }
        _ => {}
    }
    let headers = resp.headers.clone();
    let data = resp.into_data()?;
    establish(state, origin, data, &headers).await
}

/// 启动时静默刷新。没有保存的会话或会话已失效返回 None；网络错误原样返回，不清钥匙串。
pub async fn restore(client: &Client, state: &AuthState, origin: &str) -> AppResult<Option<User>> {
    let _guard = state.refresh_lock.lock().await;
    let Some(stored) = secrets::load_session(origin)? else {
        crate::log_info!("启动恢复：本机没有已保存的登录");
        return Ok(None);
    };
    match refresh_with(client, state, origin, &stored).await {
        Ok(user) => {
            crate::log_info!("启动恢复成功：user_id={}", user.id);
            Ok(Some(user))
        }
        Err(AppError::Unauthenticated(_)) => {
            crate::log_warn!("启动恢复：已保存的会话已失效");
            Ok(None)
        }
        Err(e) => {
            crate::log_warn!("启动恢复失败，保留本地登录态：{e}");
            Err(e)
        }
    }
}

/// 取一个可用的访问令牌。`stale` 是刚被服务端判定 401 的令牌，传入时强制刷新。
async fn access_token(client: &Client, state: &AuthState, stale: Option<&str>) -> AppResult<(String, String)> {
    let usable = |s: &Session| match stale {
        Some(t) => s.access_token != t,
        None => s.access_expires_at - now_secs() > REFRESH_MARGIN_SECS,
    };
    {
        let guard = state.session.lock().await;
        let s = guard.as_ref().ok_or_else(AppError::unauthenticated)?;
        if usable(s) {
            return Ok((s.origin.clone(), s.access_token.clone()));
        }
    }
    // 单飞：拿到锁后再检查一次，别的请求可能已经刷新过了
    let _guard = state.refresh_lock.lock().await;
    let (origin, stored) = {
        let guard = state.session.lock().await;
        let s = guard.as_ref().ok_or_else(AppError::unauthenticated)?;
        if usable(s) {
            return Ok((s.origin.clone(), s.access_token.clone()));
        }
        let stored = StoredSession { refresh_token: s.refresh_token.clone(), sid: s.sid.clone(), user_id: s.user_id };
        (s.origin.clone(), stored)
    };
    refresh_with(client, state, &origin, &stored).await?;
    let guard = state.session.lock().await;
    let s = guard.as_ref().ok_or_else(AppError::unauthenticated)?;
    Ok((s.origin.clone(), s.access_token.clone()))
}

/// 当前登录的服务器源和用户 ID
pub async fn current(state: &AuthState) -> AppResult<(String, i64)> {
    let guard = state.session.lock().await;
    let s = guard.as_ref().ok_or_else(AppError::unauthenticated)?;
    Ok((s.origin.clone(), s.user_id))
}

/// 带访问令牌调用 /api/*；收到 401 时刷新一次再重试一次
pub async fn api_request<T: DeserializeOwned>(
    client: &Client,
    state: &AuthState,
    method: Method,
    path: &str,
    body: Option<&serde_json::Value>,
) -> AppResult<T> {
    let mut stale: Option<String> = None;
    loop {
        let (origin, token) = access_token(client, state, stale.as_deref()).await?;
        let mut req = client
            .request(method.clone(), format!("{origin}{path}"))
            .header(AUTHORIZATION, format!("Bearer {token}"));
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = http::send::<T>(req).await?;
        if resp.status == StatusCode::UNAUTHORIZED && stale.is_none() {
            stale = Some(token);
            continue;
        }
        return resp.into_data();
    }
}

/// 登出：通知服务端吊销会话，不论结果都清掉本地登录态和设备 sk- 令牌
pub async fn logout(client: &Client, state: &AuthState, origin: &str) -> AppResult<()> {
    let _guard = state.refresh_lock.lock().await;
    let session = state.session.lock().await.take();
    if let Some(s) = session {
        let req = client
            .post(format!("{}/api/user/auth/logout", s.origin))
            .header(AUTHORIZATION, format!("Bearer {}", s.access_token))
            .header(COOKIE, format!("{REFRESH_COOKIE}={}", s.refresh_token))
            .header("X-Auth-Session", &s.sid)
            .header(ORIGIN, &s.origin);
        let _ = req.send().await;
        // 先清设备令牌再清会话：两者任一失败都不该让另一份凭据留在钥匙串里
        let relay = secrets::delete_relay_key(&s.origin, s.user_id);
        let cleared = secrets::delete_session(&s.origin);
        relay?;
        cleared?;
    }
    secrets::delete_session(origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::{StoredRelayKey, StoredSession};
    use keyring_core::{Entry, mock};
    use serde_json::{Value, json};
    use std::sync::Arc;
    use std::sync::Mutex as StdMutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    // 钥匙串 mock store 是进程级全局：所有碰它的测试串行执行
    static KEYRING_LOCK: StdMutex<()> = StdMutex::new(());

    fn fresh_store() {
        keyring_core::set_default_store(mock::Store::new().unwrap());
    }

    /// 给指定条目注入一次失败（mock store 的语义：下次调用失败并自动清除）
    fn poison_refresh_entry(origin: &str) {
        let entry = Entry::new("gourdchat", &format!("gourdchat/{origin}/refresh")).unwrap();
        let cred = entry.as_any().downcast_ref::<mock::Cred>().unwrap();
        cred.set_error(keyring_core::Error::Invalid(
            "mock 写入失败".into(),
            "测试注入".into(),
        ));
    }

    async fn put_session(state: &AuthState, origin: &str, refresh: &str, expires_at: i64) {
        secrets::save_session(
            origin,
            &StoredSession {
                refresh_token: refresh.into(),
                sid: "sid-1".into(),
                user_id: 7,
            },
        )
        .unwrap();
        *state.session.lock().await = Some(Session {
            origin: origin.into(),
            access_token: "acc-old".into(),
            access_expires_at: expires_at,
            sid: "sid-1".into(),
            refresh_token: refresh.into(),
            user_id: 7,
        });
    }

    async fn put_relay_key(origin: &str) {
        secrets::save_relay_key(
            origin,
            7,
            &StoredRelayKey {
                token_id: 1,
                name: "GourdChat-aabbccdd".into(),
                key: "sk-test".into(),
                group: Some("".into()),
            },
        )
        .unwrap();
    }

    struct MockApi {
        refresh_hits: AtomicUsize,
        self_hits: AtomicUsize,
        rotate: AtomicUsize,
        refresh_status: AtomicUsize,
        last_cookie: StdMutex<Option<String>>,
    }

    /// 本地假服务器：处理刷新（可设 401）、/api/user/self 和登出。记录刷新请求带的 Cookie。
    async fn start_mock_api() -> (String, Arc<MockApi>) {
        let api = Arc::new(MockApi {
            refresh_hits: AtomicUsize::new(0),
            self_hits: AtomicUsize::new(0),
            rotate: AtomicUsize::new(0),
            refresh_status: AtomicUsize::new(200),
            last_cookie: StdMutex::new(None),
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let task_api = api.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let api = task_api.clone();
                tokio::spawn(async move { handle(stream, api).await });
            }
        });
        (origin, api)
    }

    async fn handle(mut stream: TcpStream, api: Arc<MockApi>) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 2048];
        let head_end = loop {
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break p + 4;
            }
            let n = stream.read(&mut chunk).await.unwrap_or(0);
            if n == 0 {
                return;
            }
            buf.extend_from_slice(&chunk[..n]);
        };
        let head = String::from_utf8_lossy(&buf[..head_end]);
        let mut words = head.lines().next().unwrap_or("").split(' ');
        let (method, path) = (
            words.next().unwrap_or("").to_owned(),
            words.next().unwrap_or("").to_owned(),
        );
        let mut cookie = None;
        for line in head.lines().skip(1) {
            if let Some((name, value)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("cookie") {
                    cookie = Some(value.trim().to_owned());
                }
            }
        }
        match (method.as_str(), path.as_str()) {
            ("POST", "/api/user/auth/refresh") => {
                *api.last_cookie.lock().unwrap() = cookie;
                api.refresh_hits.fetch_add(1, Ordering::SeqCst);
                if api.refresh_status.load(Ordering::SeqCst) == 401 {
                    respond(
                        &mut stream,
                        401,
                        r#"{"success":false,"message":"revoked"}"#,
                        &[],
                    )
                    .await;
                } else {
                    let rot = api.rotate.fetch_add(1, Ordering::SeqCst) + 1;
                    let body = json!({
                        "success": true,
                        "data": {
                            "access_token": format!("acc-{rot}"),
                            "access_expires_at": now_secs() + 3600,
                            "session": {"sid": "sid-1"},
                            "user": {"id": 7, "username": "e2e-user"}
                        }
                    })
                    .to_string();
                    respond(
                        &mut stream,
                        200,
                        &body,
                        &[format!("new_api_refresh=sid-1.secret-{rot}; Path=/")],
                    )
                    .await;
                }
            }
            ("GET", "/api/user/self") => {
                api.self_hits.fetch_add(1, Ordering::SeqCst);
                respond(
                    &mut stream,
                    200,
                    r#"{"success":true,"data":{"id":7,"username":"e2e-user"}}"#,
                    &[],
                )
                .await;
            }
            ("POST", "/api/user/auth/logout") => {
                respond(&mut stream, 200, r#"{"success":true,"data":null}"#, &[]).await;
            }
            _ => {
                respond(
                    &mut stream,
                    404,
                    r#"{"success":false,"message":"not found"}"#,
                    &[],
                )
                .await
            }
        }
    }

    async fn respond(stream: &mut TcpStream, status: u16, body: &str, cookies: &[String]) {
        let mut head = format!(
            "HTTP/1.1 {} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
            status,
            body.len()
        );
        for c in cookies {
            head.push_str(&format!("Set-Cookie: {c}\r\n"));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes()).await;
        let _ = stream.write_all(body.as_bytes()).await;
        let _ = stream.shutdown().await;
    }

    /// 一个没有监听的地址：连接立即被拒
    async fn dead_origin() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        format!("http://127.0.0.1:{port}")
    }

    #[tokio::test]
    async fn refresh_rotates_token_and_persists() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, api) = start_mock_api().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs()).await;
        let client = http::build_client();

        let v: Value = api_request(&client, &state, Method::GET, "/api/user/self", None)
            .await
            .unwrap();
        assert_eq!(v["id"], 7, "into_data 返回 data 本体");
        assert_eq!(api.refresh_hits.load(Ordering::SeqCst), 1);
        assert_eq!(api.self_hits.load(Ordering::SeqCst), 1);
        // 刷新请求确实带着钥匙串里的旧刷新令牌
        assert_eq!(
            api.last_cookie.lock().unwrap().as_deref(),
            Some("new_api_refresh=sid-1.secret-0")
        );

        let stored = secrets::load_session(&origin).unwrap().unwrap();
        assert_eq!(
            stored.refresh_token, "sid-1.secret-1",
            "轮换后的新刷新令牌应写回钥匙串"
        );
        let guard = state.session.lock().await;
        let s = guard.as_ref().unwrap();
        assert_eq!(s.access_token, "acc-1");
        assert_eq!(s.refresh_token, "sid-1.secret-1");
        assert!(s.access_expires_at > now_secs() + 3000);
    }

    #[tokio::test]
    async fn valid_token_skips_refresh() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, api) = start_mock_api().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs() + 3600).await;
        let client = http::build_client();

        let _: Value = api_request(&client, &state, Method::GET, "/api/user/self", None)
            .await
            .unwrap();
        assert_eq!(api.refresh_hits.load(Ordering::SeqCst), 0);
        assert_eq!(api.self_hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            secrets::load_session(&origin)
                .unwrap()
                .unwrap()
                .refresh_token,
            "sid-1.secret-0"
        );
    }

    #[tokio::test]
    async fn concurrent_requests_refresh_once() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, api) = start_mock_api().await;
        let state = Arc::new(AuthState::default());
        put_session(&state, &origin, "sid-1.secret-0", now_secs()).await;
        let client = http::build_client();

        let mut tasks = Vec::new();
        for _ in 0..6 {
            let (c, s) = (client.clone(), state.clone());
            tasks.push(tokio::spawn(async move {
                api_request::<Value>(&c, &s, Method::GET, "/api/user/self", None).await
            }));
        }
        for t in tasks {
            t.await.unwrap().expect("并发请求都应成功");
        }
        assert_eq!(
            api.refresh_hits.load(Ordering::SeqCst),
            1,
            "单飞锁：6 个并发只刷新一次"
        );
        assert_eq!(api.self_hits.load(Ordering::SeqCst), 6);
    }

    #[tokio::test]
    async fn revoked_session_clears_keyring_including_device_token() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, api) = start_mock_api().await;
        api.refresh_status.store(401, Ordering::SeqCst);
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs()).await;
        put_relay_key(&origin).await;
        let client = http::build_client();

        let err = api_request::<Value>(&client, &state, Method::GET, "/api/user/self", None)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Unauthenticated(_)), "{err:?}");
        assert!(state.session.lock().await.is_none());
        assert!(
            secrets::load_session(&origin).unwrap().is_none(),
            "失效会话应清出钥匙串"
        );
        assert!(
            secrets::load_relay_key(&origin, 7).unwrap().is_none(),
            "设备失效后 sk- 令牌也应清出钥匙串"
        );
    }

    #[tokio::test]
    async fn network_failure_keeps_saved_login() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let origin = dead_origin().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs()).await;
        let client = http::build_client();

        let err = restore(&client, &state, &origin).await.unwrap_err();
        assert!(matches!(err, AppError::Network(_)), "{err:?}");
        assert_eq!(
            secrets::load_session(&origin)
                .unwrap()
                .unwrap()
                .refresh_token,
            "sid-1.secret-0",
            "网络错误不得清钥匙串"
        );
        assert!(
            state.session.lock().await.is_some(),
            "网络错误不得清内存会话"
        );
    }

    #[tokio::test]
    async fn keyring_write_failure_propagates() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, api) = start_mock_api().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs()).await;
        poison_refresh_entry(&origin);
        let client = http::build_client();

        let err = api_request::<Value>(&client, &state, Method::GET, "/api/user/self", None)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Keyring(_)), "{err:?}");
        assert_eq!(api.refresh_hits.load(Ordering::SeqCst), 1);
        assert!(
            state.session.lock().await.is_some(),
            "写入失败时会话保持原样"
        );
        assert_eq!(
            secrets::load_session(&origin)
                .unwrap()
                .unwrap()
                .refresh_token,
            "sid-1.secret-0"
        );
    }

    #[tokio::test]
    async fn logout_clears_both_entries() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let (origin, _api) = start_mock_api().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs() + 3600).await;
        put_relay_key(&origin).await;
        let client = http::build_client();

        logout(&client, &state, &origin).await.unwrap();
        assert!(state.session.lock().await.is_none());
        assert!(secrets::load_session(&origin).unwrap().is_none());
        assert!(
            secrets::load_relay_key(&origin, 7).unwrap().is_none(),
            "登出应清掉设备 sk- 令牌"
        );
    }

    #[tokio::test]
    async fn logout_offline_still_clears_local_credentials() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let origin = dead_origin().await;
        let state = AuthState::default();
        put_session(&state, &origin, "sid-1.secret-0", now_secs() + 3600).await;
        put_relay_key(&origin).await;
        let client = http::build_client();

        logout(&client, &state, &origin).await.unwrap();
        assert!(state.session.lock().await.is_none());
        assert!(secrets::load_session(&origin).unwrap().is_none());
        assert!(secrets::load_relay_key(&origin, 7).unwrap().is_none());
    }

    #[tokio::test]
    async fn restore_without_valid_saved_session() {
        let _guard = KEYRING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        fresh_store();
        let origin = dead_origin().await;
        let state = AuthState::default();
        let client = http::build_client();

        // 首次启动：钥匙串为空
        assert!(restore(&client, &state, &origin).await.unwrap().is_none());
        // 条目内容损坏：视同没有，不报错
        Entry::new("gourdchat", &format!("gourdchat/{origin}/refresh"))
            .unwrap()
            .set_password("not-json")
            .unwrap();
        assert!(restore(&client, &state, &origin).await.unwrap().is_none());
    }
}
