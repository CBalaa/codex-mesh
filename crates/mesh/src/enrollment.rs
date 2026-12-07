//! Browser approval of individually generated node credentials. Only hashes persist.
use super::*;
use axum::extract::Path;

const LIFETIME: i64 = 600;

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS enrollments (
        request_id TEXT PRIMARY KEY, node_id TEXT NOT NULL UNIQUE,
        account_id TEXT, node_name TEXT NOT NULL, hostname TEXT NOT NULL,
        token_sha256 TEXT NOT NULL UNIQUE, claim_sha256 TEXT NOT NULL UNIQUE,
        user_code TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending',
        expires_at INTEGER NOT NULL, created_at INTEGER NOT NULL);",
    )?;
    Ok(())
}

pub(super) fn validate_public_url(value: &str) -> Result<String> {
    let url = reqwest::Url::parse(value)?;
    let loopback = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    });
    anyhow::ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && loopback),
        "public-url requires HTTPS (HTTP allowed only on loopback)"
    );
    anyhow::ensure!(
        url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/",
        "public-url must be an origin without credentials, path, query or fragment"
    );
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

pub(super) fn router() -> Router<Arc<Hub>> {
    Router::new()
        .route("/v1/enrollment/start", post(start))
        .route("/v1/enrollment/{id}", get(metadata))
        .route("/v1/enrollment/{id}/poll", post(poll))
        .route("/v1/enrollment/{id}/decision", post(decision))
        .route("/v1/enrollment/{id}/complete", post(complete))
        .route("/v1/enrollment/{id}/cancel", post(cancel))
        .layer(DefaultBodyLimit::max(4096))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    node_name: String,
    hostname: String,
    token_sha256: String,
    claim_sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    decision: String,
    user_code: String,
}

fn error(status: StatusCode, message: &str) -> Response {
    let mut response = (status, Json(json!({"error":message}))).into_response();
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
}
fn output(value: Value) -> Response {
    let mut response = Json(value).into_response();
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
}
fn valid_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
fn limited(hub: &Hub, key: &str, max: u32) -> bool {
    let Ok(mut limits) = hub.enrollment_limits.lock() else {
        return true;
    };
    let minute = now() / 60;
    limits.retain(|_, (window, _)| *window == minute);
    if !limits.contains_key(key) && limits.len() >= 2048 {
        return true;
    }
    let entry = limits.entry(key.to_owned()).or_insert((minute, 0));
    entry.1 += 1;
    entry.1 > max
}
fn bearer_digest(headers: &HeaderMap) -> Option<String> {
    let token = headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    if !(32..=256).contains(&token.len()) {
        return None;
    }
    Some(format!("{:x}", Sha256::digest(token.as_bytes())))
}
fn same_digest(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

#[derive(Debug)]
struct Enrollment {
    id: String,
    node_id: String,
    account_id: Option<String>,
    node_name: String,
    hostname: String,
    digest: String,
    claim: String,
    code: String,
    status: String,
    expires: i64,
}
fn read(db: &Connection, id: &str) -> Result<Enrollment> {
    anyhow::ensure!(Uuid::parse_str(id).is_ok(), "unknown enrollment");
    db.execute("UPDATE enrollments SET status='expired' WHERE request_id=?1 AND status='pending' AND expires_at<=?2", params![id,now()])?;
    Ok(db.query_row("SELECT request_id,node_id,account_id,node_name,hostname,token_sha256,claim_sha256,user_code,status,expires_at FROM enrollments WHERE request_id=?1", [id], |row| Ok(Enrollment {
        id:row.get(0)?,node_id:row.get(1)?,account_id:row.get(2)?,node_name:row.get(3)?,hostname:row.get(4)?,digest:row.get(5)?,claim:row.get(6)?,code:row.get(7)?,status:row.get(8)?,expires:row.get(9)?,
    }))?)
}
fn finalize_approval(hub: &Hub, entry: &Enrollment) -> Result<()> {
    let _mutation = hub
        .credential_mutation
        .lock()
        .map_err(|_| anyhow!("credential mutation lock"))?;
    let entry = {
        let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
        read(&db, &entry.id)?
    };
    anyhow::ensure!(entry.status == "approving", "enrollment is not approving");
    let account = entry
        .account_id
        .as_deref()
        .context("enrollment account missing")?;
    let nodes: i64 = hub
        .db
        .lock()
        .map_err(|_| anyhow!("database unavailable"))?
        .query_row(
            "SELECT count(*) FROM nodes WHERE account_id=?1",
            [account],
            |row| row.get(0),
        )?;
    anyhow::ensure!(
        nodes < crate::accounts::MAX_ACCOUNT_NODES as i64,
        "account node capacity reached"
    );
    let credentials = hub
        .credentials_file
        .as_ref()
        .context("Hub credentials file is unavailable")?;
    crate::credentials::provision_node_hash(
        credentials,
        account,
        &format!("browser-{}", entry.id),
        &entry.node_id,
        &entry.digest,
    )?;
    hub.db
        .lock()
        .map_err(|_| anyhow!("database unavailable"))?
        .execute(
            "UPDATE enrollments SET status='approved' WHERE request_id=?1 AND status='approving'",
            [&entry.id],
        )?;
    Ok(())
}
pub(super) fn recover(hub: &Hub) -> Result<()> {
    let ids = {
        let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
        let mut statement =
            db.prepare("SELECT request_id FROM enrollments WHERE status='approving'")?;
        statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?
    };
    for id in ids {
        let entry = {
            let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
            read(&db, &id)?
        };
        if finalize_approval(hub, &entry).is_err() {
            // One damaged/full credential document must not stop all message routing.
            // Leave the durable state intact; a later poll/approval retries after repair.
            tracing::warn!(request_id = %id, "node enrollment requires credential repair; Hub continues serving");
        }
    }
    Ok(())
}
async fn start(State(hub): State<Arc<Hub>>, Json(request): Json<Start>) -> Response {
    let Some(origin) = hub.public_url.as_ref() else {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "browser enrollment unavailable; configure Hub --public-url or use --node-token-file",
        );
    };
    if limited(&hub, "start", 30) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "too many enrollment requests; retry later",
        );
    }
    if !valid_text(&request.node_name, 128)
        || !valid_text(&request.hostname, 255)
        || !valid_digest(&request.token_sha256)
        || !valid_digest(&request.claim_sha256)
        || request.token_sha256 == request.claim_sha256
    {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid machine information or credential digest",
        );
    }
    let result = (|| -> Result<Value> {
        let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
        // A lost start response can be retried with the same local secrets.
        let existing: Option<String> = db
            .query_row(
                "SELECT request_id FROM enrollments WHERE token_sha256=?1 AND claim_sha256=?2",
                params![request.token_sha256, request.claim_sha256],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            let entry = read(&db, &id)?;
            anyhow::ensure!(
                entry.node_name == request.node_name && entry.hostname == request.hostname,
                "existing enrollment has different machine information"
            );
            return Ok(
                json!({"request_id":entry.id,"node_id":entry.node_id,"user_code":entry.code,
                "verification_uri":format!("{origin}/activate/{id}"),"expires_at":entry.expires,"interval":3}),
            );
        }
        db.execute(
            "DELETE FROM enrollments WHERE expires_at<?1 AND status!='approving'",
            [now() - 86400],
        )?;
        let pending: i64 = db.query_row(
            "SELECT count(*) FROM enrollments WHERE status='pending' AND expires_at>?1",
            [now()],
            |row| row.get(0),
        )?;
        anyhow::ensure!(pending < 100, "too many pending enrollment requests");
        let id = Uuid::new_v4().to_string();
        let node = Uuid::new_v4().to_string();
        let random = Uuid::new_v4().simple().to_string().to_uppercase();
        let code = format!("{}-{}", &random[..4], &random[4..8]);
        let expiry = now() + LIFETIME;
        db.execute("INSERT INTO enrollments(request_id,node_id,node_name,hostname,token_sha256,claim_sha256,user_code,expires_at,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,node,request.node_name,request.hostname,request.token_sha256,request.claim_sha256,code,expiry,now()])?;
        Ok(
            json!({"request_id":id,"node_id":node,"user_code":code,"verification_uri":format!("{origin}/activate/{id}"),"expires_at":expiry,"interval":3}),
        )
    })();
    match result {
        Ok(value) => output(value),
        Err(_) => error(
            StatusCode::CONFLICT,
            "could not create enrollment; pending capacity or duplicate credentials; retry later",
        ),
    }
}
async fn metadata(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if limited(&hub, "metadata", 1200) {
        return error(StatusCode::TOO_MANY_REQUESTS, "too many requests");
    }
    let manager = if headers.contains_key(header::AUTHORIZATION) {
        hub.authenticate(&headers)
    } else {
        if !account_web::same_origin(&hub, &headers) {
            return error(StatusCode::FORBIDDEN, "cross-origin request rejected");
        }
        hub.authenticate_web(&headers)
    };
    let Some(manager) = manager.filter(|credential| credential.role == "client") else {
        return error(StatusCode::UNAUTHORIZED, "login required");
    };
    let result = hub.db.lock().ok().and_then(|db| read(&db, &id).ok());
    match result {
        Some(e)
            if e.account_id
                .as_deref()
                .is_none_or(|account| account == manager.account_id) =>
        {
            output(
                json!({"node_name":e.node_name,"hostname":e.hostname,"user_code":e.code,"status":if e.status=="approving" {"pending"} else {&e.status},"expires_at":e.expires}),
            )
        }
        _ => error(StatusCode::NOT_FOUND, "unknown enrollment"),
    }
}
fn claim(hub: &Hub, id: &str, headers: &HeaderMap) -> Result<Enrollment> {
    let digest = bearer_digest(headers).context("claim credential required")?;
    let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
    let entry = read(&db, id)?;
    anyhow::ensure!(
        same_digest(&digest, &entry.claim),
        "invalid claim credential"
    );
    Ok(entry)
}
async fn poll(State(hub): State<Arc<Hub>>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    if limited(&hub, &format!("poll:{id}"), 30) || limited(&hub, "poll-total", 3000) {
        return error(StatusCode::TOO_MANY_REQUESTS, "poll too frequently");
    }
    match claim(&hub, &id, &headers) {
        Ok(mut entry) => {
            if entry.status == "approving" {
                if finalize_approval(&hub, &entry).is_err() {
                    return error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "approved credential registration needs administrator repair; rerun setup after repair",
                    );
                }
                entry.status = "approved".into();
            }
            output(
                json!({"status":entry.status,"node_id":entry.node_id,"expires_at":entry.expires}),
            )
        }
        Err(_) => error(
            StatusCode::UNAUTHORIZED,
            "invalid enrollment or claim credential",
        ),
    }
}
async fn decision(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(request): Json<Decision>,
) -> Response {
    if limited(&hub, "decision", 60) {
        return error(StatusCode::TOO_MANY_REQUESTS, "too many approval attempts");
    }
    let manager = if headers.contains_key("authorization") {
        hub.authenticate(&headers)
    } else {
        if !account_web::same_origin(&hub, &headers) {
            return error(StatusCode::FORBIDDEN, "cross-origin request rejected");
        }
        hub.authenticate_web(&headers)
    };
    let Some(manager) = manager.filter(|c| c.role == "client" && c.can_enroll_nodes) else {
        return error(
            StatusCode::FORBIDDEN,
            "management token lacks node enrollment permission",
        );
    };
    if !matches!(request.decision.as_str(), "approve" | "deny") {
        return error(StatusCode::BAD_REQUEST, "decision must be approve or deny");
    }
    let result = (|| -> Result<Value> {
        let entry = {
            let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
            let mut entry = read(&db, &id)?;
            anyhow::ensure!(
                entry
                    .account_id
                    .as_deref()
                    .is_none_or(|account| account == manager.account_id),
                "unknown enrollment"
            );
            anyhow::ensure!(
                same_digest(&request.user_code, &entry.code),
                "confirmation code mismatch"
            );
            if matches!(entry.status.as_str(), "approved" | "completed")
                && request.decision == "approve"
            {
                return Ok(json!({"status":entry.status}));
            }
            if entry.status == "denied" && request.decision == "deny" {
                return Ok(json!({"status":"denied"}));
            }
            anyhow::ensure!(
                entry.status == "pending"
                    || (entry.status == "approving" && request.decision == "approve"),
                "enrollment is no longer pending"
            );
            if request.decision == "approve" && entry.account_id.is_none() {
                let pending: i64 = db.query_row(
                    "SELECT count(*) FROM enrollments WHERE account_id=?1 AND status IN ('pending','approving') AND expires_at>?2",
                    params![manager.account_id, now()], |row| row.get(0),
                )?;
                anyhow::ensure!(
                    pending < crate::accounts::MAX_ACCOUNT_ENROLLMENTS as i64,
                    "account enrollment capacity reached"
                );
            }
            entry.status = if request.decision == "approve" {
                "approving"
            } else {
                "denied"
            }
            .to_owned();
            entry.account_id = Some(manager.account_id.clone());
            db.execute(
                "UPDATE enrollments SET account_id=?1,status=?2 WHERE request_id=?3",
                params![entry.account_id, entry.status, id],
            )?;
            entry
        };
        if entry.status == "approving" {
            finalize_approval(&hub, &entry)?;
        }
        hub.audit(
            &Actor {
                credential: manager.clone(),
                generation: None,
                controller: None,
            },
            if request.decision == "approve" {
                "enrollment.approve"
            } else {
                "enrollment.deny"
            },
            true,
        );
        Ok(json!({"status":if request.decision=="approve" {"approved"}else{"denied"}}))
    })();
    match result {
        Ok(value) => output(value),
        Err(_) => error(
            StatusCode::CONFLICT,
            "enrollment could not be updated; verify code/state and retry",
        ),
    }
}
async fn finish(hub: Arc<Hub>, id: String, headers: HeaderMap, target: &str) -> Response {
    if limited(&hub, "finish", 300) {
        return error(StatusCode::TOO_MANY_REQUESTS, "too many requests");
    }
    let result = (|| -> Result<Value> {
        let digest = bearer_digest(&headers).context("claim credential required")?;
        let db = hub.db.lock().map_err(|_| anyhow!("database unavailable"))?;
        let entry = read(&db, &id)?;
        anyhow::ensure!(
            same_digest(&digest, &entry.claim),
            "invalid claim credential"
        );
        let allowed = entry.status == target
            || (target == "completed" && entry.status == "approved")
            || (target == "cancelled" && entry.status == "pending");
        anyhow::ensure!(allowed, "enrollment cannot transition to requested state");
        db.execute(
            "UPDATE enrollments SET status=?1 WHERE request_id=?2",
            params![target, id],
        )?;
        Ok(json!({"status":target}))
    })();
    match result {
        Ok(value) => output(value),
        Err(_) => error(
            StatusCode::CONFLICT,
            "invalid claim credential or enrollment state",
        ),
    }
}
async fn complete(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    finish(hub, id, headers, "completed").await
}
async fn cancel(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    finish(hub, id, headers, "cancelled").await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    fn fixture() -> (Arc<Hub>, PathBuf, String, String) {
        let root = std::env::temp_dir().join(format!("mesh-enroll-{}", Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let credentials = root.join("credentials.json");
        let manager_token = root.join("manager.token");
        crate::credentials::run(crate::credentials::Command::Issue {
            credentials: credentials.clone(),
            token_file: manager_token.clone(),
            name: "manager".into(),
            role: "client".into(),
            node_id: None,
            account_id: None,
        })
        .unwrap();
        let manager = std::fs::read_to_string(&manager_token)
            .unwrap()
            .trim()
            .to_owned();
        let grants = serde_json::from_slice(&std::fs::read(&credentials).unwrap()).unwrap();
        let mut hub = Hub::open(root.join("test.sqlite"), grants).unwrap();
        hub.credentials_file = Some(credentials);
        hub.public_url = Some("https://mesh.example".into());
        (Arc::new(hub), root, manager, "c".repeat(64))
    }
    fn headers(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", format!("Bearer {token}").parse().unwrap());
        headers
    }
    async fn body(response: Response) -> Value {
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
    }
    async fn new_application(hub: Arc<Hub>, claim: &str) -> Value {
        let request = Start {
            node_name: "test-node".into(),
            hostname: "test-host".into(),
            token_sha256: format!(
                "{:x}",
                Sha256::digest(b"node-token-secret-of-at-least-32-characters")
            ),
            claim_sha256: format!("{:x}", Sha256::digest(claim.as_bytes())),
        };
        let response = start(State(hub), Json(request)).await;
        assert_eq!(response.status(), StatusCode::OK);
        body(response).await
    }
    #[tokio::test]
    async fn browser_approval_requires_explicit_permission_and_private_claim() {
        let (hub, root, manager, claim_secret) = fixture();
        let application = new_application(hub.clone(), &claim_secret).await;
        let id = application["request_id"].as_str().unwrap().to_owned();
        let retry = new_application(hub.clone(), &claim_secret).await;
        assert_eq!(retry["request_id"], application["request_id"]);
        let decision_body = || {
            Json(Decision {
                decision: "approve".into(),
                user_code: application["user_code"].as_str().unwrap().to_owned(),
            })
        };
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                decision_body()
            )
            .await
            .status(),
            StatusCode::FORBIDDEN
        );
        crate::credentials::run(crate::credentials::Command::AllowNodeEnrollment {
            credentials: root.join("credentials.json"),
            name: "manager".into(),
        })
        .unwrap();
        crate::credentials::run(crate::credentials::Command::AllowNodeEnrollment {
            credentials: root.join("credentials.json"),
            name: "manager".into(),
        })
        .unwrap();
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                Json(Decision {
                    decision: "approve".into(),
                    user_code: "WRONG-CODE".into()
                })
            )
            .await
            .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret))
                .await
                .status(),
            StatusCode::OK
        );
        let original = std::fs::read(root.join("manager.token")).unwrap();
        crate::credentials::run(crate::credentials::Command::Issue {
            credentials: root.join("credentials.json"),
            token_file: root.join("manager.token"),
            name: "manager".into(),
            role: "client".into(),
            node_id: None,
            account_id: None,
        })
        .unwrap();
        assert_eq!(original, std::fs::read(root.join("manager.token")).unwrap());
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                decision_body()
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                decision_body()
            )
            .await
            .status(),
            StatusCode::OK
        );
        let public =
            body(metadata(State(hub.clone()), Path(id.clone()), headers(&manager)).await).await;
        for key in ["token_sha256", "claim_sha256", "node_id"] {
            assert!(public.get(key).is_none());
        }
        assert_eq!(
            poll(
                State(hub.clone()),
                Path(id.clone()),
                headers(&"x".repeat(64))
            )
            .await
            .status(),
            StatusCode::UNAUTHORIZED
        );
        let result =
            body(poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret)).await).await;
        assert_eq!(result["status"], "approved");
        assert_eq!(result["node_id"], application["node_id"]);
        assert_eq!(
            super::super::node_check(
                State(hub.clone()),
                headers("node-token-secret-of-at-least-32-characters"),
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert!(
            hub.nodes_value(crate::accounts::LEGACY_ACCOUNT)
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            complete(State(hub.clone()), Path(id.clone()), headers(&claim_secret))
                .await
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            complete(State(hub.clone()), Path(id.clone()), headers(&claim_secret))
                .await
                .status(),
            StatusCode::OK
        );
        let entries: Value =
            serde_json::from_slice(&std::fs::read(root.join("credentials.json")).unwrap()).unwrap();
        assert_eq!(entries["credentials"].as_array().unwrap().len(), 2);
        let db = hub.db.lock().unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM agents", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(db);
        drop(hub);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn expired_denied_cancelled_and_restarted_approvals_are_durable() {
        let (hub, root, manager, claim_secret) = fixture();
        crate::credentials::run(crate::credentials::Command::AllowNodeEnrollment {
            credentials: root.join("credentials.json"),
            name: "manager".into(),
        })
        .unwrap();
        let a = new_application(hub.clone(), &claim_secret).await;
        let id = a["request_id"].as_str().unwrap().to_owned();
        hub.db
            .lock()
            .unwrap()
            .execute(
                "UPDATE enrollments SET expires_at=0 WHERE request_id=?1",
                [&id],
            )
            .unwrap();
        assert_eq!(
            body(poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret)).await).await["status"],
            "expired"
        );
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                Json(Decision {
                    decision: "approve".into(),
                    user_code: a["user_code"].as_str().unwrap().into()
                })
            )
            .await
            .status(),
            StatusCode::CONFLICT
        );
        // Expired digest remains unique; next real request uses fresh secrets.
        hub.db
            .lock()
            .unwrap()
            .execute("DELETE FROM enrollments", [])
            .unwrap();
        let a = new_application(hub.clone(), &claim_secret).await;
        let id = a["request_id"].as_str().unwrap().to_owned();
        assert_eq!(
            cancel(State(hub.clone()), Path(id.clone()), headers(&claim_secret))
                .await
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            body(poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret)).await).await["status"],
            "cancelled"
        );
        hub.db
            .lock()
            .unwrap()
            .execute("DELETE FROM enrollments", [])
            .unwrap();
        let a = new_application(hub.clone(), &claim_secret).await;
        let id = a["request_id"].as_str().unwrap().to_owned();
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                Json(Decision {
                    decision: "deny".into(),
                    user_code: a["user_code"].as_str().unwrap().into()
                })
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            body(poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret)).await).await["status"],
            "denied"
        );
        hub.db
            .lock()
            .unwrap()
            .execute(
                "UPDATE enrollments SET status='approving' WHERE request_id=?1",
                [&id],
            )
            .unwrap();
        drop(hub);
        let grants =
            serde_json::from_slice(&std::fs::read(root.join("credentials.json")).unwrap()).unwrap();
        let mut hub = Hub::open(root.join("test.sqlite"), grants).unwrap();
        hub.credentials_file = Some(root.join("credentials.json"));
        recover(&hub).unwrap();
        recover(&hub).unwrap();
        assert_eq!(
            read(&hub.db.lock().unwrap(), &id).unwrap().status,
            "approved"
        );
        drop(hub);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn failed_approval_recovery_does_not_block_hub_startup() {
        let (hub, root, manager, claim_secret) = fixture();
        crate::credentials::run(crate::credentials::Command::AllowNodeEnrollment {
            credentials: root.join("credentials.json"),
            name: "manager".into(),
        })
        .unwrap();
        let application = new_application(hub.clone(), &claim_secret).await;
        let id = application["request_id"].as_str().unwrap().to_owned();
        let original = std::fs::read(root.join("credentials.json")).unwrap();
        let mut full: Value = serde_json::from_slice(&original).unwrap();
        for index in 1..256 {
            full["credentials"].as_array_mut().unwrap().push(json!({
                "name": format!("capacity-{index}"), "role":"client",
                "token_sha256":format!("{index:064x}")
            }));
        }
        std::fs::write(
            root.join("credentials.json"),
            serde_json::to_vec(&full).unwrap(),
        )
        .unwrap();
        assert_eq!(
            decision(
                State(hub.clone()),
                Path(id.clone()),
                headers(&manager),
                Json(Decision {
                    decision: "approve".into(),
                    user_code: application["user_code"].as_str().unwrap().into(),
                })
            )
            .await
            .status(),
            StatusCode::CONFLICT
        );
        assert!(recover(&hub).is_ok());
        assert_eq!(
            read(&hub.db.lock().unwrap(), &id).unwrap().status,
            "approving"
        );
        assert_eq!(
            poll(State(hub.clone()), Path(id.clone()), headers(&claim_secret))
                .await
                .status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        std::fs::write(root.join("credentials.json"), original).unwrap();
        assert!(recover(&hub).is_ok());
        assert_eq!(
            read(&hub.db.lock().unwrap(), &id).unwrap().status,
            "approved"
        );
        drop(hub);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn external_origin_validation_requires_secure_explicit_origin() {
        for invalid in [
            "http://mesh.example",
            "https://u:p@mesh.example",
            "https://mesh.example/path",
            "https://mesh.example/?token=x",
            "https://mesh.example/#x",
        ] {
            assert!(validate_public_url(invalid).is_err(), "{invalid}");
        }
        for valid in [
            "https://mesh.example",
            "http://127.0.0.1:1234",
            "http://[::1]:1234",
            "http://localhost:1234",
        ] {
            assert!(validate_public_url(valid).is_ok(), "{valid}");
        }
    }
}
