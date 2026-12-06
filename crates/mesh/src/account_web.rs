use super::*;
use axum::{
    extract::{ConnectInfo, Path},
    routing::post,
};
use std::net::IpAddr;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    username: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateAccount {
    username: String,
    password: String,
    #[serde(default)]
    is_admin: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPassword {
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangePassword {
    current_password: Option<String>,
    new_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Disabled {
    disabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    invitation_code: String,
    username: String,
    password: String,
}

pub(super) fn router() -> Router<Arc<Hub>> {
    Router::new()
        .route("/v1/auth/login", post(login))
        .route("/v1/auth/register", post(register))
        .route(
            "/v1/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route("/v1/invitations/{id}/revoke", post(revoke_invitation))
        .route("/v1/account/password", post(change_password))
        .route(
            "/v1/admin/accounts",
            get(list_accounts).post(create_account),
        )
        .route("/v1/admin/accounts/{id}/password", post(reset_password))
        .route("/v1/admin/accounts/{id}/disabled", post(disable_account))
        .layer(DefaultBodyLimit::max(4096))
}

pub(super) fn credential(account: crate::accounts::Account) -> Credential {
    Credential {
        account_id: account.id,
        token_sha256: String::new(),
        role: "client".into(),
        node_id: None,
        name: account.username,
        operations: None,
        can_enroll_nodes: true,
    }
}

pub(super) fn same_origin(hub: &Hub, headers: &HeaderMap) -> bool {
    if let Some(origin) = headers.get(header::ORIGIN) {
        return hub
            .public_url
            .as_deref()
            .is_some_and(|expected| origin.to_str().ok() == Some(expected.trim_end_matches('/')));
    }
    headers.get("sec-fetch-site").is_none_or(|value| {
        value
            .to_str()
            .ok()
            .is_some_and(|value| value == "same-origin" || value == "none")
    })
}

pub(super) fn client_ip(headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
    if peer.ip().is_loopback()
        && let Some(value) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
        && let Some(value) = value.split(',').next_back()
        && let Ok(ip) = value.trim().parse()
    {
        return ip;
    }
    peer.ip()
}

fn limited(hub: &Hub, key: String, maximum: u32) -> bool {
    let Ok(mut limits) = hub.auth_limits.lock() else {
        return true;
    };
    let minute = now() / 60;
    limits.retain(|_, (window, _)| *window == minute);
    if !limits.contains_key(&key) && limits.len() >= 2048 {
        return true;
    }
    let entry = limits.entry(key).or_insert((minute, 0));
    entry.1 += 1;
    entry.1 > maximum
}

pub(super) fn auth_limited(hub: &Hub, headers: &HeaderMap, peer: SocketAddr, name: &str) -> bool {
    let ip = client_ip(headers, peer);
    limited(hub, format!("login-ip:{ip}"), 20)
        || limited(hub, format!("login-account:{ip}:{name}"), 10)
}

pub(super) fn session_response(hub: &Hub, credential: &Credential) -> Response {
    match hub.create_web_session(credential) {
        Ok((id, expires_at)) => {
            let account = crate::accounts::get(
                &hub.db.lock().expect("database lock"),
                &credential.account_id,
            );
            let mut response = Json(json!({
                "authenticated":true,"expires_at":expires_at,
                "account":account.ok().flatten().map(|a| a.json()),
            }))
            .into_response();
            response.headers_mut().insert(
                header::SET_COOKIE,
                web_cookie(hub, &id, WEB_SESSION_LIFETIME),
            );
            web_no_store(response)
        }
        Err(_) => web_no_store(StatusCode::TOO_MANY_REQUESTS.into_response()),
    }
}

async fn login(
    State(hub): State<Arc<Hub>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(request): Json<Login>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let name = crate::accounts::username(&request.username).unwrap_or_default();
    if auth_limited(&hub, &headers, peer, &name) {
        return web_no_store(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    let record = {
        let db = hub.db.lock().expect("database lock");
        crate::accounts::login_record(&db, &name).ok().flatten()
    };
    let valid = crate::accounts::verify_password_async(
        request.password,
        record.as_ref().and_then(|r| r.1.clone()),
    )
    .await;
    let Some((account, _)) = record.filter(|r| valid && !r.0.disabled) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    session_response(&hub, &credential(account))
}

fn administrator(hub: &Hub, headers: &HeaderMap) -> Option<Credential> {
    let credential = hub.authenticate_web(headers)?;
    let db = hub.db.lock().ok()?;
    crate::accounts::enabled(&db, &credential.account_id)
        .filter(|account| account.is_admin)
        .map(|_| credential)
}

async fn list_accounts(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    if administrator(&hub, &headers).is_none() {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let result = crate::accounts::list(&hub.db.lock().expect("database lock")).map(|accounts| {
        accounts
            .iter()
            .map(|account| account.json())
            .collect::<Vec<_>>()
    });
    match result {
        Ok(accounts) => web_no_store(Json(json!({"accounts":accounts})).into_response()),
        Err(_) => web_no_store(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    }
}

async fn create_account(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Json(request): Json<CreateAccount>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    if administrator(&hub, &headers).is_none() {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let encoded = match crate::accounts::hash_password_async(request.password).await {
        Ok(encoded) => encoded,
        Err(error) => {
            return web_no_store((StatusCode::BAD_REQUEST, error.to_string()).into_response());
        }
    };
    match crate::accounts::create(
        &hub.db.lock().expect("database lock"),
        &request.username,
        &encoded,
        request.is_admin,
    ) {
        Ok(account) => web_no_store(Json(account.json()).into_response()),
        Err(error) => web_no_store((StatusCode::CONFLICT, error.to_string()).into_response()),
    }
}

async fn reset_password(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<NewPassword>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    if administrator(&hub, &headers).is_none() || crate::accounts::account_id(&id).is_err() {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let encoded = match crate::accounts::hash_password_async(request.password).await {
        Ok(encoded) => encoded,
        Err(error) => {
            return web_no_store((StatusCode::BAD_REQUEST, error.to_string()).into_response());
        }
    };
    match crate::accounts::set_password(&hub.db.lock().expect("database lock"), &id, &encoded) {
        Ok(account) => {
            hub.revoke_account_sessions(&id);
            web_no_store(Json(account.json()).into_response())
        }
        Err(_) => web_no_store(StatusCode::NOT_FOUND.into_response()),
    }
}

async fn disable_account(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<Disabled>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    if administrator(&hub, &headers).is_none() || crate::accounts::account_id(&id).is_err() {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    match crate::accounts::set_disabled(
        &hub.db.lock().expect("database lock"),
        &id,
        request.disabled,
    ) {
        Ok(account) => {
            hub.revoke_account_sessions(&id);
            hub.revoke_account_connections(&id, request.disabled);
            web_no_store(Json(account.json()).into_response())
        }
        Err(error) => web_no_store((StatusCode::CONFLICT, error.to_string()).into_response()),
    }
}

async fn change_password(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Json(request): Json<ChangePassword>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let Some(credential) = hub.authenticate_web(&headers) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    let existing = {
        let db = hub.db.lock().expect("database lock");
        crate::accounts::login_record(&db, &credential.name)
            .ok()
            .flatten()
    };
    if let Some((_, Some(hash))) = existing
        && credential.token_sha256.is_empty()
    {
        let Some(current) = request.current_password else {
            return web_no_store(StatusCode::UNAUTHORIZED.into_response());
        };
        if !crate::accounts::verify_password_async(current, Some(hash)).await {
            return web_no_store(StatusCode::UNAUTHORIZED.into_response());
        }
    }
    let encoded = match crate::accounts::hash_password_async(request.new_password).await {
        Ok(encoded) => encoded,
        Err(error) => {
            return web_no_store((StatusCode::BAD_REQUEST, error.to_string()).into_response());
        }
    };
    match crate::accounts::set_password(
        &hub.db.lock().expect("database lock"),
        &credential.account_id,
        &encoded,
    ) {
        Ok(_) => {
            hub.revoke_account_sessions(&credential.account_id);
            let mut response = Json(json!({"authenticated":false})).into_response();
            response
                .headers_mut()
                .insert(header::SET_COOKIE, web_cookie(&hub, "", 0));
            web_no_store(response)
        }
        Err(_) => web_no_store(StatusCode::NOT_FOUND.into_response()),
    }
}

async fn register(
    State(hub): State<Arc<Hub>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(request): Json<Register>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let name = crate::accounts::username(&request.username).unwrap_or_default();
    if auth_limited(&hub, &headers, peer, &format!("register:{name}")) {
        return web_no_store(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    let encoded = match crate::accounts::hash_password_async(request.password).await {
        Ok(encoded) => encoded,
        Err(_) => {
            return web_no_store(
                (
                    StatusCode::BAD_REQUEST,
                    "password must contain 12-256 bytes",
                )
                    .into_response(),
            );
        }
    };
    let mut db = hub.db.lock().expect("database lock");
    match super::invites::redeem(
        &mut db,
        &request.invitation_code,
        &request.username,
        &encoded,
    ) {
        Ok(account) => web_no_store(Json(account.json()).into_response()),
        Err(_) => web_no_store(
            (
                StatusCode::BAD_REQUEST,
                "registration failed; check invitation code and username",
            )
                .into_response(),
        ),
    }
}

async fn create_invitation(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let Some(credential) = hub.authenticate_web(&headers) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    match super::invites::issue(
        &hub.db.lock().expect("database lock"),
        &credential.account_id,
    ) {
        Ok((code, invitation)) => {
            let mut value = invitation;
            value["code"] = json!(code);
            web_no_store(Json(value).into_response())
        }
        Err(_) => web_no_store(StatusCode::TOO_MANY_REQUESTS.into_response()),
    }
}

async fn list_invitations(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    let Some(credential) = hub.authenticate_web(&headers) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    match super::invites::list(
        &hub.db.lock().expect("database lock"),
        &credential.account_id,
    ) {
        Ok(invitations) => web_no_store(Json(json!({"invitations":invitations})).into_response()),
        Err(_) => web_no_store(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    }
}

async fn revoke_invitation(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if !same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    let Some(credential) = hub.authenticate_web(&headers) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    match super::invites::revoke(
        &hub.db.lock().expect("database lock"),
        &credential.account_id,
        &id,
    ) {
        Ok(()) => web_no_store(Json(json!({"revoked":true})).into_response()),
        Err(_) => web_no_store(StatusCode::CONFLICT.into_response()),
    }
}
