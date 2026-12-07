//! Authenticated, loopback-only Mesh infrastructure. Codex never runs in this module.
use anyhow::{Context, Result, anyhow, bail};
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::{SinkExt, StreamExt};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{RwLock, broadcast, mpsc, oneshot, watch};
use uuid::Uuid;

#[path = "account_web.rs"]
mod account_web;
#[path = "enrollment.rs"]
mod enrollment;
#[path = "invites.rs"]
mod invites;
#[path = "schema.rs"]
mod schema;

const MAX_FRAME: usize = 512 * 1024;
const MAX_CONTENT: usize = 64 * 1024;
const NODE_TIMEOUT: i64 = 35;
const RPC_TIMEOUT: Duration = Duration::from_secs(60);
const WEB_SESSION_LIFETIME: i64 = 7 * 86400;
const MAX_WEB_SESSIONS: usize = 1024;
const WEB_COOKIE: &str = "codex_mesh_session";

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn legacy_account() -> String {
    crate::accounts::LEGACY_ACCOUNT.to_owned()
}

#[derive(Clone, Deserialize)]
struct Credential {
    #[serde(default = "legacy_account")]
    account_id: String,
    token_sha256: String,
    role: String,
    #[serde(default)]
    node_id: Option<String>,
    name: String,
    /// Explicit operation grants. Omitted grants the MVP peer operations, never deletion/permission changes.
    #[serde(default)]
    operations: Option<Vec<String>>,
    #[serde(default)]
    can_enroll_nodes: bool,
}

#[derive(Deserialize)]
struct Credentials {
    credentials: Vec<Credential>,
}

#[derive(Clone)]
struct NodeConnection {
    generation: i64,
    tx: mpsc::Sender<Value>,
    revoke: watch::Sender<bool>,
}

struct Pending {
    account_id: String,
    node_id: String,
    generation: i64,
    tx: oneshot::Sender<Value>,
}

#[derive(Clone)]
struct WebSession {
    credential_sha256: Option<String>,
    account_id: String,
    auth_version: i64,
    expires_at: i64,
}

struct Hub {
    db: Mutex<Connection>,
    public_url: Option<String>,
    enrollment_limits: Mutex<HashMap<String, (i64, u32)>>,
    auth_limits: Mutex<HashMap<String, (i64, u32)>>,
    account_revocations: Mutex<HashMap<String, watch::Sender<bool>>>,
    credentials: Vec<Credential>,
    credentials_file: Option<PathBuf>,
    credential_mutation: Mutex<()>,
    web_sessions: Mutex<HashMap<String, WebSession>>,
    nodes: RwLock<HashMap<(String, String), NodeConnection>>,
    pending: Mutex<HashMap<String, Pending>>,
    events: broadcast::Sender<Value>,
    native_controllers: Mutex<HashMap<(String, String), String>>,
    http_slots: tokio::sync::Semaphore,
    ws_slots: Arc<tokio::sync::Semaphore>,
    account_ws_slots: Mutex<HashMap<String, Arc<tokio::sync::Semaphore>>>,
}

#[derive(Clone)]
struct Actor {
    credential: Credential,
    generation: Option<i64>,
    controller: Option<String>,
}

impl Actor {
    fn node_id(&self) -> Result<&str> {
        if self.credential.role != "node" {
            bail!("operation requires a node credential");
        }
        self.credential
            .node_id
            .as_deref()
            .context("node identity missing")
    }
    fn client(&self) -> Result<()> {
        if self.credential.role != "client" {
            bail!("operation requires an operator client credential");
        }
        Ok(())
    }
    fn audit_id(&self) -> &str {
        self.credential
            .node_id
            .as_deref()
            .unwrap_or(&self.credential.name)
    }
    fn allows(&self, method: &str) -> bool {
        self.credential
            .operations
            .as_ref()
            .is_none_or(|ops| ops.iter().any(|op| op == method))
    }
}

impl Hub {
    fn open(db_path: PathBuf, credentials: Credentials) -> Result<Self> {
        let mut db = Connection::open(db_path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL")?;
        schema::initialize(&mut db)?;
        if credentials.credentials.is_empty() || credentials.credentials.len() > 256 {
            bail!("credentials must contain 1..256 entries");
        }
        let mut digests = std::collections::HashSet::new();
        for c in &credentials.credentials {
            crate::accounts::account_id(&c.account_id)?;
            anyhow::ensure!(
                crate::accounts::get(&db, &c.account_id)?.is_some(),
                "credential account does not exist"
            );
            if c.token_sha256.len() != 64 || !c.token_sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                bail!("credential token_sha256 must be a SHA-256 hex digest");
            }
            if !matches!(c.role.as_str(), "node" | "client") {
                bail!("unknown credential role");
            }
            if !digests.insert(c.token_sha256.to_lowercase()) {
                bail!("duplicate credential digest");
            }
            if c.role == "node" {
                let id = c
                    .node_id
                    .as_deref()
                    .context("node credential needs node_id")?;
                Uuid::parse_str(id).context("node_id must be a persistent UUID")?;
                db.execute(
                    "INSERT INTO nodes(account_id,node_id,name) VALUES(?1,?2,?3) ON CONFLICT(account_id,node_id) DO NOTHING",
                    params![c.account_id, id, c.name],
                )?;
            }
        }
        let (events, _) = broadcast::channel(256);
        Ok(Self {
            db: Mutex::new(db),
            public_url: None,
            enrollment_limits: Mutex::new(HashMap::new()),
            auth_limits: Mutex::new(HashMap::new()),
            account_revocations: Mutex::new(HashMap::new()),
            credentials: credentials.credentials,
            credentials_file: None,
            credential_mutation: Mutex::new(()),
            web_sessions: Mutex::new(HashMap::new()),
            nodes: RwLock::new(HashMap::new()),
            pending: Mutex::new(HashMap::new()),
            events,
            native_controllers: Mutex::new(HashMap::new()),
            http_slots: tokio::sync::Semaphore::new(64),
            ws_slots: Arc::new(tokio::sync::Semaphore::new(128)),
            account_ws_slots: Mutex::new(HashMap::new()),
        })
    }

    fn authenticate(&self, headers: &HeaderMap) -> Option<Credential> {
        let token = headers
            .get("authorization")?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")?;
        if token.len() < 32 || token.len() > 256 {
            return None;
        }
        let digest = format!("{:x}", Sha256::digest(token.as_bytes()));
        self.credential_for_digest(&digest)
    }

    fn credential_for_digest(&self, digest: &str) -> Option<Credential> {
        // Compare all bytes and never log bearer values. File-backed grants are
        // reloaded so revoked credentials and browser sessions fail immediately.
        let reloaded;
        let credentials = if let Some(path) = &self.credentials_file {
            if path.is_symlink() || crate::node::validate_private_file(path).is_err() {
                return None;
            }
            reloaded = serde_json::from_slice::<Credentials>(&std::fs::read(path).ok()?).ok()?;
            &reloaded.credentials
        } else {
            &self.credentials
        };
        let credential = credentials
            .iter()
            .find(|c| {
                c.token_sha256.len() == digest.len()
                    && c.token_sha256
                        .bytes()
                        .zip(digest.bytes())
                        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
                        == 0
            })
            .cloned()?;
        let db = self.db.lock().ok()?;
        crate::accounts::enabled(&db, &credential.account_id)?;
        if credential.role == "node" {
            let id = credential.node_id.as_deref()?;
            Uuid::parse_str(id).ok()?;
            let exists: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM nodes WHERE account_id=?1 AND node_id=?2)",
                    params![credential.account_id, id],
                    |row| row.get(0),
                )
                .ok()?;
            if !exists {
                let count: i64 = db
                    .query_row(
                        "SELECT count(*) FROM nodes WHERE account_id=?1",
                        params![credential.account_id],
                        |row| row.get(0),
                    )
                    .ok()?;
                if count >= crate::accounts::MAX_ACCOUNT_NODES as i64 {
                    return None;
                }
            }
            db.execute(
                "INSERT INTO nodes(account_id,node_id,name) VALUES(?1,?2,?3) ON CONFLICT(account_id,node_id) DO NOTHING",
                params![credential.account_id, id, credential.name],
            ).ok()?;
        } else if credential.role != "client" {
            return None;
        }
        Some(credential)
    }

    fn authenticate_web(&self, headers: &HeaderMap) -> Option<Credential> {
        let id = web_session_id(headers)?;
        let session = {
            let mut sessions = self.web_sessions.lock().ok()?;
            let session = sessions.get(&id)?.clone();
            if session.expires_at <= now() {
                sessions.remove(&id);
                return None;
            }
            session
        };
        let account = {
            let db = self.db.lock().ok()?;
            crate::accounts::get(&db, &session.account_id)
                .ok()
                .flatten()
                .filter(|account| {
                    !account.disabled && account.auth_version == session.auth_version
                })?
        };
        if let Some(digest) = session.credential_sha256 {
            self.credential_for_digest(&digest).filter(|credential| {
                credential.role == "client" && credential.account_id == account.id
            })
        } else {
            Some(account_web::credential(account))
        }
    }

    fn create_web_session(&self, credential: &Credential) -> Result<(String, i64)> {
        let account = {
            let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
            crate::accounts::enabled(&db, &credential.account_id)
                .context("account disabled or missing")?
        };
        let mut sessions = self
            .web_sessions
            .lock()
            .map_err(|_| anyhow!("web session lock"))?;
        sessions.retain(|_, session| session.expires_at > now());
        if sessions.len() >= MAX_WEB_SESSIONS
            || sessions
                .values()
                .filter(|session| session.account_id == account.id)
                .count()
                >= crate::accounts::MAX_ACCOUNT_SESSIONS
        {
            bail!("too many active web sessions");
        }
        let id = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let expires_at = now() + WEB_SESSION_LIFETIME;
        sessions.insert(
            id.clone(),
            WebSession {
                credential_sha256: (!credential.token_sha256.is_empty())
                    .then(|| credential.token_sha256.clone()),
                account_id: account.id,
                auth_version: account.auth_version,
                expires_at,
            },
        );
        Ok((id, expires_at))
    }

    fn revoke_account_sessions(&self, account: &str) {
        if let Ok(mut sessions) = self.web_sessions.lock() {
            sessions.retain(|_, session| session.account_id != account);
        }
    }

    fn revoke_account_connections(&self, account: &str, disabled: bool) {
        let mut connections = self
            .account_revocations
            .lock()
            .expect("account revocation lock");
        connections
            .entry(account.to_owned())
            .or_insert_with(|| watch::channel(false).0)
            .send(disabled)
            .ok();
    }

    fn account_revocation(&self, account: &str) -> watch::Receiver<bool> {
        self.account_revocations
            .lock()
            .expect("account revocation lock")
            .entry(account.to_owned())
            .or_insert_with(|| watch::channel(false).0)
            .subscribe()
    }

    fn account_websocket_slots(&self, account: &str) -> Arc<tokio::sync::Semaphore> {
        self.account_ws_slots
            .lock()
            .expect("account websocket lock")
            .entry(account.to_owned())
            .or_insert_with(|| {
                Arc::new(tokio::sync::Semaphore::new(
                    crate::accounts::MAX_ACCOUNT_WEBSOCKETS,
                ))
            })
            .clone()
    }

    fn audit(&self, actor: &Actor, method: &str, success: bool) {
        if let Ok(db) = self.db.lock() {
            let method: String = method.chars().take(128).collect();
            let _ = db.execute(
                "INSERT INTO audit(account_id,created_at,actor,operation,outcome) VALUES(?1,?2,?3,?4,?5)",
                params![
                    actor.credential.account_id,
                    now(),
                    actor.audit_id(),
                    method,
                    if success { "ok" } else { "rejected" }
                ],
            );
        }
    }

    fn valid_account(&self, account: &str) -> Result<()> {
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        crate::accounts::enabled(&db, account).context("account is disabled or missing")?;
        Ok(())
    }

    async fn valid_generation(&self, actor: &Actor) -> Result<()> {
        self.valid_account(&actor.credential.account_id)?;
        if actor.credential.role == "node" {
            let nodes = self.nodes.read().await;
            let current = nodes
                .get(&(
                    actor.credential.account_id.clone(),
                    actor.node_id()?.to_owned(),
                ))
                .context("node connection is offline")?;
            if Some(current.generation) != actor.generation {
                bail!("stale node connection generation");
            }
        }
        Ok(())
    }

    fn owned_session(&self, actor: &Actor, session: &str) -> Result<()> {
        let node = actor.node_id()?;
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let owner: Option<(String, String)> = db
            .query_row(
                "SELECT node_id,membership FROM agents WHERE account_id=?1 AND session_id=?2",
                params![actor.credential.account_id, session],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match owner {
            Some((owner, membership)) if owner == node && membership == "joined" => Ok(()),
            _ => bail!("session is not a joined member owned by authenticated node"),
        }
    }

    fn caller(&self, actor: &Actor, p: &Value) -> Result<Option<String>> {
        if actor.credential.role == "node" {
            let id = required(p, "session_id")?;
            self.owned_session(actor, id)?;
            Ok(Some(id.to_owned()))
        } else {
            actor.client()?;
            Ok(None)
        }
    }

    fn nodes_value(&self, account: &str) -> Result<Value> {
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let mut stmt = db.prepare("SELECT node_id,name,hostname,home_dir,metadata,online,last_seen,generation FROM nodes n WHERE account_id=?1 AND (last_seen>0 OR EXISTS(SELECT 1 FROM agents a WHERE a.account_id=n.account_id AND a.node_id=n.node_id)) ORDER BY name,node_id")?;
        let rows = stmt.query_map([account],|r| {
            let metadata: String=r.get(4)?;
            Ok(json!({"node_id":r.get::<_,String>(0)?,"node_name":r.get::<_,String>(1)?,"hostname":r.get::<_,String>(2)?,"home_dir":r.get::<_,String>(3)?,"capabilities":serde_json::from_str::<Value>(&metadata).unwrap_or(Value::Null),"connection_status":if r.get::<_,bool>(5)? {"online"} else {"offline"},"last_seen_at":r.get::<_,i64>(6)?,"generation":r.get::<_,i64>(7)?}))
        })?;
        Ok(Value::Array(rows.collect::<rusqlite::Result<Vec<_>>>()?))
    }

    fn agents_value(&self, account: &str) -> Result<Vec<Value>> {
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let mut stmt = db.prepare("SELECT a.session_id,a.node_id,a.name,a.cwd,a.metadata,a.membership,a.task_status,a.version,a.created_at,a.updated_at,n.name,n.hostname,n.home_dir,n.online,n.last_seen FROM agents a JOIN nodes n ON n.account_id=a.account_id AND n.node_id=a.node_id WHERE a.account_id=?1 ORDER BY a.updated_at DESC,a.session_id")?;
        let rows = stmt.query_map([account], |r| {
            let metadata: String = r.get(4)?;
            let mut value = serde_json::from_str::<Value>(&metadata).unwrap_or(json!({}));
            let obj = value.as_object_mut().expect("agent metadata is an object");
            for (key, val) in [
                ("session_id", json!(r.get::<_, String>(0)?)),
                ("node_id", json!(r.get::<_, String>(1)?)),
                ("name", json!(r.get::<_, String>(2)?)),
                ("cwd", json!(r.get::<_, String>(3)?)),
                ("membership_status", json!(r.get::<_, String>(5)?)),
                ("task_status", json!(r.get::<_, String>(6)?)),
                ("version", json!(r.get::<_, i64>(7)?)),
                ("created_at", json!(r.get::<_, i64>(8)?)),
                ("updated_at", json!(r.get::<_, i64>(9)?)),
                ("node_name", json!(r.get::<_, String>(10)?)),
                ("hostname", json!(r.get::<_, String>(11)?)),
                ("home_dir", json!(r.get::<_, String>(12)?)),
                (
                    "connection_status",
                    json!(if r.get::<_, bool>(13)? {
                        "online"
                    } else {
                        "offline"
                    }),
                ),
                ("last_seen_at", json!(r.get::<_, i64>(14)?)),
            ] {
                obj.insert(key.into(), val);
            }
            Ok(value)
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn resolve_agent(&self, account: &str, query: &str) -> Result<Value> {
        let agents = self.agents_value(account)?;
        if let Some(found) = agents.iter().find(|a| a["session_id"] == query) {
            return Ok(found.clone());
        }
        let matches: Vec<_> = agents
            .into_iter()
            .filter(|a| {
                a["membership_status"] == "joined"
                    && (a["name"] == query
                        || a["session_id"]
                            .as_str()
                            .is_some_and(|id| query.len() >= 8 && id.starts_with(query)))
            })
            .collect();
        if matches.len() != 1 {
            bail!(
                "agent name/prefix must resolve uniquely ({} matches)",
                matches.len()
            );
        }
        Ok(matches[0].clone())
    }

    fn resolve_node(&self, account: &str, query: &str) -> Result<String> {
        let nodes = self.nodes_value(account)?;
        let all = nodes.as_array().context("nodes")?;
        if let Some(n) = all.iter().find(|n| n["node_id"] == query) {
            return Ok(required(n, "node_id")?.to_owned());
        }
        let found: Vec<_> = all.iter().filter(|n| n["node_name"] == query).collect();
        if found.len() != 1 {
            bail!("node name must resolve uniquely");
        }
        Ok(required(found[0], "node_id")?.to_owned())
    }

    async fn node_call(
        &self,
        account: &str,
        node_id: &str,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        let connection = self
            .nodes
            .read()
            .await
            .get(&(account.to_owned(), node_id.to_owned()))
            .cloned()
            .context("destination node is offline")?;
        let id = format!("hub:{}", Uuid::new_v4());
        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.pending.lock().map_err(|_| anyhow!("pending lock"))?;
            if pending.len() >= 256 {
                bail!("maximum concurrent routed requests reached");
            }
            pending.insert(
                id.clone(),
                Pending {
                    account_id: account.to_owned(),
                    node_id: node_id.to_owned(),
                    generation: connection.generation,
                    tx,
                },
            );
        }
        if connection
            .tx
            .send(json!({"id":id,"method":method,"params":params}))
            .await
            .is_err()
        {
            self.pending
                .lock()
                .map_err(|_| anyhow!("pending lock"))?
                .remove(&id);
            bail!("destination node disconnected");
        }
        let response = tokio::time::timeout(RPC_TIMEOUT, rx).await;
        self.pending
            .lock()
            .map_err(|_| anyhow!("pending lock"))?
            .remove(&id);
        let response = response
            .context("routed request timed out; outcome may require reconciliation")?
            .context("destination disconnected")?;
        if let Some(error) = response.get("error") {
            bail!("destination rejected request: {}", error);
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }

    fn upsert_agent(&self, actor: &Actor, p: &Value) -> Result<Value> {
        let node = actor.node_id()?;
        let agent = p.get("agent").context("agent required")?;
        let id = required(agent, "session_id")?;
        Uuid::parse_str(id).context("session_id must be native Codex UUID")?;
        let name = agent
            .get("name")
            .and_then(Value::as_str)
            .context("native name must be a string (unnamed threads may use an empty name)")?;
        let cwd = required(agent, "cwd")?;
        if name.len() > 256 || cwd.len() > 4096 || !cwd.starts_with('/') {
            bail!("invalid native agent metadata");
        }
        if !agent.is_object() {
            bail!("agent must be an object");
        }
        let mut db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let tx = db.transaction()?;
        let owner: Option<String> = tx
            .query_row(
                "SELECT node_id FROM agents WHERE account_id=?1 AND session_id=?2",
                params![actor.credential.account_id, id],
                |r| r.get(0),
            )
            .optional()?;
        if owner.as_deref().is_some_and(|owner| owner != node) {
            bail!("duplicate Session ID is already owned by a different node");
        }
        if owner.is_none() {
            let count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM agents WHERE account_id=?1 AND node_id=?2",
                params![actor.credential.account_id, node],
                |r| r.get(0),
            )?;
            if count >= 1000 {
                bail!("per-node registered session capacity reached");
            }
        }
        // Delayed native task events must never recreate membership after leave.
        // Inspect membership in this transaction so request scheduling/order cannot
        // turn a stale state snapshot into an implicit rejoin.
        let state_only = p["state_only"].as_bool().unwrap_or(false);
        if state_only {
            let membership: Option<String> = tx
                .query_row(
                    "SELECT membership FROM agents WHERE account_id=?1 AND session_id=?2",
                    params![actor.credential.account_id, id],
                    |r| r.get(0),
                )
                .optional()?;
            if membership.as_deref() != Some("joined") {
                return Ok(json!({"ignored":true,"reason":"task state cannot enroll a session"}));
            }
        }
        let status = agent["task_status"].as_str().unwrap_or("unknown");
        let membership = if state_only {
            "joined"
        } else {
            agent["membership_status"].as_str().unwrap_or("joined")
        };
        if !matches!(membership, "joined" | "left" | "archived" | "inactive") {
            bail!("invalid membership status");
        }
        tx.execute("INSERT INTO agents(account_id,session_id,node_id,name,cwd,metadata,membership,task_status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
            ON CONFLICT(account_id,session_id) DO UPDATE SET name=excluded.name,cwd=excluded.cwd,metadata=excluded.metadata,membership=excluded.membership,task_status=excluded.task_status,version=agents.version+1,updated_at=excluded.updated_at",params![actor.credential.account_id,id,node,name,cwd,agent.to_string(),membership,status,agent["created_at"].as_i64().unwrap_or_else(now),now()])?;
        tx.commit()?;
        drop(db);
        let agent = self.resolve_agent(&actor.credential.account_id, id)?;
        let _ = self
            .events
            .send(json!({"account_id":actor.credential.account_id,"method":"mesh.agent_updated","params":{"agent":agent}}));
        Ok(agent)
    }

    fn send_message(&self, actor: &Actor, p: &Value) -> Result<Value> {
        let sender = required(p, "session_id")?;
        self.owned_session(actor, sender)?;
        if p.get("sender_session_id").is_some_and(|v| v != sender) {
            bail!("sender_session_id cannot override authenticated caller");
        }
        let recipient = self.resolve_agent(
            &actor.credential.account_id,
            required(p, "recipient_session_id")?,
        )?;
        if recipient["membership_status"] != "joined" {
            bail!("recipient has left the cluster");
        }
        let stock_input = recipient["stock_message_input"] == true;
        let recipient = required(&recipient, "session_id")?;
        let content = p.get("content").context("content required")?;
        if content.to_string().len() > MAX_CONTENT {
            bail!("message content exceeds 64 KiB");
        }
        let message_type = p["message_type"].as_str().unwrap_or("message");
        if !matches!(
            message_type,
            "message" | "request" | "reply" | "result" | "progress" | "error"
        ) {
            bail!("invalid message_type");
        }
        let mode = p["delivery_mode"].as_str().unwrap_or("enqueue");
        if mode == "steer" && !stock_input {
            bail!("recipient has not opted into labelled native-input steering");
        }
        if !matches!(mode, "notify" | "enqueue" | "steer") {
            bail!("invalid delivery_mode");
        }
        let ttl = p["ttl_seconds"].as_u64().unwrap_or(3600);
        if ttl == 0 || ttl > 86400 {
            bail!("ttl_seconds must be 1..86400");
        }
        let id = p["message_id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        if id.len() > 128 || id.is_empty() {
            bail!("invalid message_id");
        }
        let depth = p["delegation_depth"].as_u64().unwrap_or(0);
        if depth > 4 {
            bail!("maximum delegation depth exceeded");
        }
        let mut db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let tx = db.transaction()?;
        let existing: Option<(String, String, String)> = tx
            .query_row(
                "SELECT sender,recipient,envelope FROM messages WHERE account_id=?1 AND message_id=?2",
                params![actor.credential.account_id, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((old_sender, old_recipient, envelope)) = existing {
            let envelope: Value = serde_json::from_str(&envelope)?;
            if old_sender != sender
                || old_recipient != recipient
                || envelope["content"] != *content
                || envelope["message_type"] != message_type
                || envelope["delivery_mode"] != mode
            {
                bail!("message_id reused with different request");
            }
            return Ok(json!({"message":envelope,"duplicate":true}));
        }
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM messages WHERE account_id=?1 AND sender=?2 AND created_at>?3",
            params![actor.credential.account_id, sender, now() - 60],
            |r| r.get(0),
        )?;
        if count >= 60 {
            bail!("per-session message rate limit exceeded");
        }
        let queued:i64=tx.query_row("SELECT COUNT(*) FROM messages WHERE account_id=?1 AND recipient=?2 AND stage!='processed' AND expires_at>?3",params![actor.credential.account_id,recipient,now()],|r|r.get(0))?;
        if queued >= 1000 {
            bail!("recipient inbox capacity reached");
        }
        let envelope = json!({"message_id":id,"correlation_id":p.get("correlation_id").cloned().unwrap_or(json!(id)),"sender_session_id":sender,"recipient_session_id":recipient,"message_type":message_type,"reply_to":p.get("reply_to").cloned().unwrap_or(Value::Null),"content":content,"delivery_mode":mode,"delegation_depth":depth,"created_at":now(),"expires_at":now()+ttl as i64});
        tx.execute("INSERT INTO messages(account_id,message_id,sender,recipient,envelope,created_at,expires_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![actor.credential.account_id,id,sender,recipient,envelope.to_string(),now(),now()+ttl as i64])?;
        tx.commit()?;
        Ok(json!({"message":envelope,"stage":"hub_received","duplicate":false}))
    }

    fn inbox(&self, actor: &Actor, p: &Value) -> Result<Value> {
        let session = required(p, "session_id")?;
        self.owned_session(actor, session)?;
        let include_processed = p["include_processed"].as_bool().unwrap_or(false);
        let after = p["after_sequence"].as_i64().unwrap_or(0);
        let limit = p["limit"].as_u64().unwrap_or(100).clamp(1, 100);
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let mut stmt=db.prepare("SELECT seq,envelope,stage FROM messages WHERE account_id=?1 AND recipient=?2 AND seq>?3 AND expires_at>?4 AND (?5 OR stage!='processed') ORDER BY seq LIMIT ?6")?;
        let rows=stmt.query_map(params![actor.credential.account_id,session,after,now(),include_processed,limit as i64],|r|{
            let envelope:String=r.get(1)?;
            Ok(json!({"sequence":r.get::<_,i64>(0)?,"message":serde_json::from_str::<Value>(&envelope).unwrap_or(Value::Null),"stage":r.get::<_,String>(2)?}))
        })?;
        Ok(Value::Array(rows.collect::<rusqlite::Result<Vec<_>>>()?))
    }

    fn ack(&self, actor: &Actor, p: &Value) -> Result<Value> {
        let session = required(p, "session_id")?;
        self.owned_session(actor, session)?;
        let id = required(p, "message_id")?;
        let stage = required(p, "stage")?;
        if !matches!(stage, "node_received" | "processed") {
            bail!("invalid delivery stage");
        }
        let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
        let changed=db.execute("UPDATE messages SET stage=CASE WHEN stage='processed' THEN 'processed' ELSE ?1 END WHERE account_id=?2 AND message_id=?3 AND recipient=?4",params![stage,actor.credential.account_id,id,session])?;
        if changed == 0 {
            bail!("message not in authenticated recipient inbox");
        }
        Ok(json!({"message_id":id,"stage":stage}))
    }

    async fn revoke_node_connection(&self, account: &str, node: &str) {
        let connection = self
            .nodes
            .write()
            .await
            .remove(&(account.to_owned(), node.to_owned()));
        if let Some(connection) = connection {
            let _ = connection.revoke.send(true);
            if let Ok(db) = self.db.lock() {
                let _ = db.execute(
                    "UPDATE nodes SET online=0 WHERE account_id=?1 AND node_id=?2",
                    params![account, node],
                );
            }
            let _ = self.events.send(json!({"account_id":account,"method":"mesh.node_offline","params":{"node_id":node}}));
        }
        self.pending
            .lock()
            .expect("pending lock")
            .retain(|_, pending| pending.account_id != account || pending.node_id != node);
    }

    async fn delete_agent(&self, actor: &Actor, p: &Value) -> Result<Value> {
        actor.client()?;
        let id = required(p, "session_id")?;
        Uuid::parse_str(id).context("session_id must be a native UUID")?;
        let agent = self.resolve_agent(&actor.credential.account_id, id)?;
        anyhow::ensure!(
            agent["membership_status"] == "joined",
            "Agent is not joined"
        );
        let node = required(&agent, "node_id")?.to_owned();
        self.node_call(
            &actor.credential.account_id,
            &node,
            "node.leave",
            json!({"session_id":id}),
        )
        .await
        .context("Node must be online to remove an Agent without allowing it to rejoin")?;
        self.db
            .lock()
            .map_err(|_| anyhow!("database lock"))?
            .execute(
                "UPDATE agents SET membership='left',version=version+1,updated_at=?1 WHERE account_id=?2 AND session_id=?3 AND membership='joined'",
                params![now(), actor.credential.account_id, id],
            )?;
        Ok(json!({"session_id":id,"membership_status":"left"}))
    }

    async fn delete_node(&self, actor: &Actor, p: &Value) -> Result<Value> {
        actor.client()?;
        let node = required(p, "node_id")?;
        Uuid::parse_str(node).context("node_id must be a persistent UUID")?;
        self.revoke_node_connection(&actor.credential.account_id, node)
            .await;
        let result = (|| -> Result<Value> {
            let _mutation = self
                .credential_mutation
                .lock()
                .map_err(|_| anyhow!("credential mutation lock"))?;
            let credentials = self
                .credentials_file
                .as_ref()
                .context("Hub credentials file is unavailable")?;
            let revoked =
                crate::credentials::revoke_node(credentials, &actor.credential.account_id, node)?;
            let mut db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
            let tx = db.transaction()?;
            let existed: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM nodes WHERE account_id=?1 AND node_id=?2)",
                params![actor.credential.account_id, node],
                |row| row.get(0),
            )?;
            anyhow::ensure!(revoked || existed, "Node is not registered");
            tx.execute(
                "DELETE FROM enrollments WHERE account_id=?1 AND node_id=?2",
                params![actor.credential.account_id, node],
            )?;
            tx.execute(
                "DELETE FROM messages WHERE account_id=?1 AND (sender IN (SELECT session_id FROM agents WHERE account_id=?2 AND node_id=?3) OR recipient IN (SELECT session_id FROM agents WHERE account_id=?4 AND node_id=?5))",
                params![actor.credential.account_id, actor.credential.account_id, node, actor.credential.account_id, node],
            )?;
            let removed_agents = tx.execute(
                "DELETE FROM agents WHERE account_id=?1 AND node_id=?2",
                params![actor.credential.account_id, node],
            )?;
            tx.execute(
                "DELETE FROM nodes WHERE account_id=?1 AND node_id=?2",
                params![actor.credential.account_id, node],
            )?;
            tx.commit()?;
            Ok(
                json!({"node_id":node,"credential_revoked":revoked,"removed_agents":removed_agents,"deleted":true}),
            )
        })();
        self.revoke_node_connection(&actor.credential.account_id, node)
            .await;
        result
    }

    async fn dispatch(&self, actor: &Actor, method: &str, p: Value) -> Result<Value> {
        self.valid_generation(actor).await?;
        if !actor.allows(method) {
            bail!("operation not granted by credential ACL");
        }
        match method {
            "mesh.hello" => {
                let node = actor.node_id()?;
                if p["protocol_version"].as_u64() != Some(1) {
                    bail!("unsupported Mesh protocol version");
                }
                let name = p["node_name"].as_str().unwrap_or("");
                let hostname = p["hostname"].as_str().unwrap_or("");
                let home = p["home_dir"].as_str().unwrap_or("");
                if name.is_empty()
                    || name.len() > 128
                    || name.chars().any(char::is_control)
                    || hostname.len() > 256
                    || home.len() > 4096
                {
                    bail!("invalid node name or oversized node metadata");
                }
                let capabilities = p.get("capabilities").cloned().unwrap_or(json!({}));
                let db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
                db.execute("UPDATE nodes SET name=?1,hostname=?2,home_dir=?3,metadata=?4,online=1,last_seen=?5 WHERE account_id=?6 AND node_id=?7",params![name,hostname,home,capabilities.to_string(),now(),actor.credential.account_id,node])?;
                Ok(
                    json!({"protocol_version":1,"node_id":node,"generation":actor.generation,"time":now(),"heartbeat_interval_seconds":10,"capabilities":["messages","native_rpc","fencing","durable_inbox"]}),
                )
            }
            "mesh.heartbeat" => {
                let node = actor.node_id()?;
                self.db
                    .lock()
                    .map_err(|_| anyhow!("database lock"))?
                    .execute(
                        "UPDATE nodes SET last_seen=?1,online=1 WHERE account_id=?2 AND node_id=?3",
                        params![now(), actor.credential.account_id, node],
                    )?;
                if p["memory"].is_object() {
                    self.db.lock().map_err(|_|anyhow!("database lock"))?.execute("UPDATE nodes SET metadata=json_set(metadata,'$.memory',json(?1)) WHERE account_id=?2 AND node_id=?3",params![p["memory"].to_string(),actor.credential.account_id,node])?;
                }
                Ok(json!({"time":now()}))
            }
            "mesh.upsert_agent" => self.upsert_agent(actor, &p),
            "mesh.leave" => {
                let id = required(&p, "session_id")?;
                self.owned_session(actor, id)?;
                self.db.lock().map_err(|_|anyhow!("database lock"))?.execute("UPDATE agents SET membership='left',version=version+1,updated_at=?1 WHERE account_id=?2 AND session_id=?3",params![now(),actor.credential.account_id,id])?;
                Ok(json!({"session_id":id,"membership_status":"left"}))
            }
            "mesh.list_nodes" => self.nodes_value(&actor.credential.account_id),
            "mesh.delete_agent" => self.delete_agent(actor, &p).await,
            "mesh.delete_node" => self.delete_node(actor, &p).await,
            "mesh.list_agents" => {
                let all = self.agents_value(&actor.credential.account_id)?;
                let query = p["search"].as_str().unwrap_or("").to_lowercase();
                let include_left = p["include_left"].as_bool().unwrap_or(false);
                let filtered: Vec<_> = all
                    .into_iter()
                    .filter(|a| {
                        (include_left || a["membership_status"] == "joined")
                            && (query.is_empty()
                                || a["name"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_lowercase()
                                    .contains(&query)
                                || a["session_id"].as_str().unwrap_or("").contains(&query))
                    })
                    .collect();
                let offset = p["offset"].as_u64().unwrap_or(0) as usize;
                let limit = p["limit"].as_u64().unwrap_or(100).clamp(1, 500) as usize;
                let total = filtered.len();
                Ok(
                    json!({"agents":filtered.into_iter().skip(offset).take(limit).collect::<Vec<_>>(),"total":total,"offset":offset}),
                )
            }
            "mesh.get_agent" => self.resolve_agent(
                &actor.credential.account_id,
                p["target_session_id"]
                    .as_str()
                    .or_else(|| p["session_id"].as_str())
                    .context("target_session_id required")?,
            ),
            "mesh.whoami" => {
                let id = required(&p, "session_id")?;
                self.owned_session(actor, id)?;
                self.resolve_agent(&actor.credential.account_id, id)
            }
            "mesh.get_status" => Ok(
                json!({"protocol_version":1,"nodes":self.nodes_value(&actor.credential.account_id)?,"agent_count":self.agents_value(&actor.credential.account_id)?.len()}),
            ),
            "mesh.artifact_get" => {
                actor.client()?;
                let destination =
                    self.resolve_node(&actor.credential.account_id, required(&p, "node_id")?)?;
                let name = required(&p, "name")?;
                self.node_call(
                    &actor.credential.account_id,
                    &destination,
                    "node.artifact_get",
                    json!({"name":name}),
                )
                .await
            }
            "mesh.send_message" => {
                let result = self.send_message(actor, &p)?;
                // Durable insertion precedes delivery. Retry worker reconciles any failed send.
                Ok(result)
            }
            "mesh.get_messages" | "mesh.wait" => self.inbox(actor, &p),
            "mesh.ack_message" => self.ack(actor, &p),
            "mesh.create_agent" => {
                let caller = self.caller(actor, &p)?;
                let mut ancestor = caller.clone();
                let mut seen = std::collections::HashSet::new();
                while let Some(id) = ancestor {
                    if !seen.insert(id.clone()) || seen.len() > 4 {
                        bail!("maximum Agent creation delegation depth exceeded");
                    }
                    ancestor = self
                        .resolve_agent(&actor.credential.account_id, &id)?
                        .get("created_by")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                }
                let node =
                    self.resolve_node(&actor.credential.account_id, required(&p, "node_id")?)?;
                let request_id = required(&p, "request_id")?;
                if request_id.len() > 128 || request_id.is_empty() {
                    bail!("invalid request_id");
                }
                let fingerprint = format!("{:x}", Sha256::digest(p.to_string()));
                let mut duplicate_pending = false;
                {
                    let mut db = self.db.lock().map_err(|_| anyhow!("database lock"))?;
                    let tx = db.transaction()?;
                    let existing:Option<(String,String,Option<String>)>=tx.query_row("SELECT fingerprint,state,response FROM create_requests WHERE account_id=?1 AND actor=?2 AND request_id=?3",params![actor.credential.account_id,actor.audit_id(),request_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
                    if let Some((old, state, response)) = existing {
                        if old != fingerprint {
                            bail!("idempotency request_id reused with different parameters");
                        }
                        if state == "complete" {
                            return Ok(serde_json::from_str(
                                &response.context("missing response")?,
                            )?);
                        }
                        // Route the SAME idempotency key again; destination must reconcile its durable create journal.
                        duplicate_pending = true;
                    } else {
                        let count: i64 = tx.query_row(
                            "SELECT COUNT(*) FROM create_requests WHERE account_id=?1 AND actor=?2 AND created_at>?3",
                            params![actor.credential.account_id, actor.audit_id(), now() - 3600],
                            |r| r.get(0),
                        )?;
                        if count >= 20 {
                            bail!("per-actor hourly create limit reached");
                        }
                        tx.execute("INSERT INTO create_requests(account_id,actor,request_id,fingerprint,state,created_at) VALUES(?1,?2,?3,?4,'pending',?5)",params![actor.credential.account_id,actor.audit_id(),request_id,fingerprint,now()])?;
                    }
                    tx.commit()?;
                }
                let mut forwarded = p.clone();
                forwarded["created_by"] = json!(caller);
                forwarded["request_id"] = json!(format!("{}:{}", actor.audit_id(), request_id));
                forwarded["reconcile"] = json!(duplicate_pending);
                let response = self
                    .node_call(
                        &actor.credential.account_id,
                        &node,
                        "node.create",
                        forwarded,
                    )
                    .await?;
                self.db.lock().map_err(|_|anyhow!("database lock"))?.execute("UPDATE create_requests SET state='complete',response=?1 WHERE account_id=?2 AND actor=?3 AND request_id=?4",params![response.to_string(),actor.credential.account_id,actor.audit_id(),request_id])?;
                Ok(response)
            }
            "mesh.join_agent" => {
                actor.client()?;
                let node =
                    self.resolve_node(&actor.credential.account_id, required(&p, "node_id")?)?;
                self.node_call(&actor.credential.account_id, &node, "node.join", p)
                    .await
            }
            "mesh.rename_agent" => {
                self.caller(actor, &p)?;
                let agent = self.resolve_agent(
                    &actor.credential.account_id,
                    required(&p, "target_session_id")?,
                )?;
                if let Some(expected) = p["expected_version"].as_i64()
                    && agent["version"].as_i64() != Some(expected)
                {
                    bail!("agent version conflict");
                }
                let mut forwarded = p;
                forwarded["target_session_id"] = agent["session_id"].clone();
                forwarded["expected_name"] = agent["name"].clone();
                self.node_call(
                    &actor.credential.account_id,
                    required(&agent, "node_id")?,
                    "node.rename",
                    forwarded,
                )
                .await
            }
            "mesh.native" => {
                actor.client()?;
                let node = if let Some(id) = p["target_session_id"].as_str() {
                    required(
                        &self.resolve_agent(&actor.credential.account_id, id)?,
                        "node_id",
                    )?
                    .to_owned()
                } else {
                    self.resolve_node(&actor.credential.account_id, required(&p, "node_id")?)?
                };
                let request = p.get("request").context("native request required")?;
                authorize_routed_native_request(actor, request)?;
                {
                    let mut controllers = self
                        .native_controllers
                        .lock()
                        .map_err(|_| anyhow!("controller lock"))?;
                    let key = (actor.credential.account_id.clone(), node.clone());
                    if let Some(owner) = controllers.get(&key) {
                        if actor.controller.as_ref() != Some(owner) {
                            bail!("native destination already has an attached controller");
                        }
                    } else if let Some(owner) = &actor.controller {
                        controllers.insert(key, owner.clone());
                    }
                }
                if request.get("method").is_none()
                    && request.get("id").is_some()
                    && (request.get("result").is_some() || request.get("error").is_some())
                {
                    return self
                        .node_call(
                            &actor.credential.account_id,
                            &node,
                            "node.native",
                            json!({"request":request}),
                        )
                        .await;
                }
                let method = required(request, "method")?;
                if method == "mesh/control" {
                    let params = request
                        .get("params")
                        .context("Mesh control params required")?;
                    return self
                        .node_call(
                            &actor.credential.account_id,
                            &node,
                            "node.mesh_control",
                            params.clone(),
                        )
                        .await;
                }
                // No arbitrary command runner, deletion, configuration/credential writes or permission mutations via Hub.
                if !(method.starts_with("thread/")
                    || method.starts_with("turn/")
                    || method.starts_with("model/")
                    || matches!(
                        method,
                        "initialize"
                            | "initialized"
                            | "config/read"
                            | "configRequirements/read"
                            | "account/read"
                            | "account/rateLimits/read"
                            | "collaborationMode/list"
                            | "experimentalFeature/list"
                            | "mcpServerStatus/list"
                            | "config/mcpServer/reload"
                            | "skills/list"
                            | "app/list"
                            | "app/read"
                            | "app/installed"
                            | "plugin/list"
                            | "plugin/installed"
                            | "plugin/read"
                            | "plugin/skill/read"
                            | "gitDiffToRemote"
                    )
                    || method.starts_with("fs/"))
                    || method.contains("delete")
                {
                    bail!("native method not allowed by router: {method}");
                }
                self.node_call(
                    &actor.credential.account_id,
                    &node,
                    "node.native",
                    json!({"request":request,"enroll_new":actor.controller.is_some()}),
                )
                .await
            }
            "mesh.node_event" => {
                let node = actor.node_id()?;
                let event = p.get("event").context("native event required")?;
                if let Some(thread) = crate::native_thread::event_thread(event) {
                    let agent = self.resolve_agent(&actor.credential.account_id, thread)?;
                    if agent["node_id"] != node
                        || !matches!(
                            agent["membership_status"].as_str(),
                            Some("joined" | "archived")
                        )
                    {
                        bail!(
                            "native event thread is not an explicitly enrolled member of this Node"
                        );
                    }
                } else if !crate::native_thread::public_node_event(event) {
                    bail!("unscoped native event cannot be broadcast to the cluster");
                }
                let _ = self.events.send(
                    json!({"account_id":actor.credential.account_id,"method":"mesh.node_event","params":{"node_id":node,"event":event}}),
                );
                Ok(Value::Null)
            }
            _ => bail!("unknown Mesh method"),
        }
    }

    async fn answer(&self, actor: &Actor, request: Value) -> Value {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request["method"].as_str().unwrap_or("");
        let result = self
            .dispatch(
                actor,
                method,
                request.get("params").cloned().unwrap_or(json!({})),
            )
            .await;
        self.audit(actor, method, result.is_ok());
        match result {
            Ok(result) => json!({"id":id,"result":result}),
            Err(error) => json!({"id":id,"error":{"code":-32000,"message":error.to_string()}}),
        }
    }

    async fn disconnect(&self, account: &str, node: &str, generation: i64) {
        let key = (account.to_owned(), node.to_owned());
        let mut nodes = self.nodes.write().await;
        if nodes.get(&key).is_some_and(|n| n.generation == generation) {
            nodes.remove(&key);
            if let Ok(db) = self.db.lock() {
                let _ = db.execute(
                    "UPDATE nodes SET online=0 WHERE account_id=?1 AND node_id=?2 AND generation=?3",
                    params![account, node, generation],
                );
            }
            let _ = self.events.send(json!({"account_id":account,"method":"mesh.node_offline","params":{"node_id":node}}));
        }
        self.pending.lock().expect("pending lock").retain(|_, p| {
            p.account_id != account || p.node_id != node || p.generation != generation
        });
    }

    async fn maintenance(self: Arc<Self>) {
        let mut timer = tokio::time::interval(Duration::from_secs(2));
        loop {
            timer.tick().await;
            let (stale, deliveries) = {
                let db = match self.db.lock() {
                    Ok(db) => db,
                    Err(_) => return,
                };
                let stale = (|| -> rusqlite::Result<Vec<(String, String, i64)>> {
                    let mut s = db.prepare(
                        "SELECT account_id,node_id,generation FROM nodes WHERE online=1 AND last_seen<?1",
                    )?;
                    s.query_map([now() - NODE_TIMEOUT], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })?
                    .collect()
                })();
                let deliveries = (|| -> rusqlite::Result<Vec<(String, String, String, Value)>> {
                    let mut s=db.prepare("SELECT m.account_id,a.node_id,m.message_id,m.envelope,m.seq FROM messages m JOIN agents a ON a.account_id=m.account_id AND a.session_id=m.recipient JOIN nodes n ON n.account_id=a.account_id AND n.node_id=a.node_id WHERE m.stage='hub_received' AND m.expires_at>?1 AND n.online=1 AND a.membership='joined' ORDER BY m.seq LIMIT 100")?;
                    s.query_map([now()], |r| {
                        let envelope: String = r.get(3)?;
                        let mut message =
                            serde_json::from_str::<Value>(&envelope).unwrap_or(Value::Null);
                        message["sequence"] = json!(r.get::<_, i64>(4)?);
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?, message))
                    })?
                    .collect()
                })();
                (stale.unwrap_or_default(), deliveries.unwrap_or_default())
            };
            for (account, node, generation) in stale {
                self.disconnect(&account, &node, generation).await;
            }
            for (account, node, _id, message) in deliveries {
                // Fire-and-forget notifications are retried until recipient explicitly ACKs durable receipt.
                if let Some(connection) = self.nodes.read().await.get(&(account, node)).cloned() {
                    let _ = connection
                        .tx
                        .try_send(json!({"method":"node.deliver","params":{"message":message}}));
                }
            }
        }
    }
}

fn required<'a>(p: &'a Value, key: &str) -> Result<&'a str> {
    p.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{key} must be a nonempty string"))
}

/// Map native Mesh slash/tool operations onto the top-level method grant that
/// protects the same capability for an operator credential.
fn authorize_mesh_control(actor: &Actor, operation: &str) -> Result<()> {
    let grant = match operation {
        "mesh_join" => "mesh.join_agent",
        "mesh_leave" => "mesh.leave",
        "mesh_whoami" => "mesh.whoami",
        "mesh_list_nodes" => "mesh.list_nodes",
        "mesh_list_agents" => "mesh.list_agents",
        "mesh_get_messages" => "mesh.get_messages",
        "mesh_send_message" => "mesh.send_message",
        "mesh_create_agent" => "mesh.create_agent",
        "mesh_get_status" => "mesh.get_status",
        "mesh_get_diff" => "mesh.native",
        _ => bail!("Mesh control operation unavailable to native command"),
    };
    if !actor.allows(grant) {
        bail!("operation not granted by credential ACL: {grant}");
    }
    Ok(())
}

fn authorize_routed_native_request(actor: &Actor, request: &Value) -> Result<()> {
    if request["method"] == "mesh/control" {
        let params = request
            .get("params")
            .context("Mesh control params required")?;
        authorize_mesh_control(actor, required(params, "operation")?)?;
    }
    Ok(())
}

fn web_session_id(headers: &HeaderMap) -> Option<String> {
    headers.get_all(header::COOKIE).iter().find_map(|value| {
        value.to_str().ok()?.split(';').find_map(|part| {
            let (name, value) = part.trim().split_once('=')?;
            if name == WEB_COOKIE
                && value.len() == 64
                && value.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                Some(value.to_owned())
            } else {
                None
            }
        })
    })
}

fn web_no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn web_cookie(hub: &Hub, value: &str, max_age: i64) -> HeaderValue {
    let secure = hub
        .public_url
        .as_deref()
        .is_some_and(|url| url.starts_with("https://"));
    HeaderValue::from_str(&format!(
        "{WEB_COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{}",
        if secure { "; Secure" } else { "" }
    ))
    .expect("generated web cookie is a valid header")
}

async fn web_login(
    State(hub): State<Arc<Hub>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !account_web::same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    if account_web::auth_limited(&hub, &headers, peer, "token") {
        return web_no_store(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    let Some(credential) = hub.authenticate(&headers) else {
        return web_no_store(StatusCode::UNAUTHORIZED.into_response());
    };
    if credential.role != "client" {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    account_web::session_response(&hub, &credential)
}

async fn web_session_status(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    if let Some(credential) = hub.authenticate_web(&headers) {
        let account = crate::accounts::get(
            &hub.db.lock().expect("database lock"),
            &credential.account_id,
        );
        web_no_store(
            Json(json!({"authenticated":true,"account":account.ok().flatten().map(|a| a.json())}))
                .into_response(),
        )
    } else {
        web_no_store(StatusCode::UNAUTHORIZED.into_response())
    }
}

async fn web_logout(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    if !account_web::same_origin(&hub, &headers) {
        return web_no_store(StatusCode::FORBIDDEN.into_response());
    }
    if let Some(id) = web_session_id(&headers)
        && let Ok(mut sessions) = hub.web_sessions.lock()
    {
        sessions.remove(&id);
    }
    let mut response = Json(json!({"authenticated":false})).into_response();
    response
        .headers_mut()
        .insert(header::SET_COOKIE, web_cookie(&hub, "", 0));
    web_no_store(response)
}

async fn rpc(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Response {
    let credential = if headers.contains_key(header::AUTHORIZATION) {
        hub.authenticate(&headers)
    } else {
        if !account_web::same_origin(&hub, &headers) {
            return StatusCode::FORBIDDEN.into_response();
        }
        hub.authenticate_web(&headers)
    };
    let Some(credential) = credential else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if credential.role != "client" {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(_permit) = hub.http_slots.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let actor = Actor {
        credential,
        generation: None,
        controller: None,
    };
    Json(hub.answer(&actor, request).await).into_response()
}

#[derive(Deserialize)]
struct AppQuery {
    node_id: String,
    #[serde(default)]
    global: bool,
    #[serde(default)]
    viewer_node_id: Option<String>,
}

#[derive(Default)]
struct ApprovalRoutes {
    frontend: HashMap<String, (String, Value, bool)>,
    backend: HashMap<(String, String), String>,
}

impl ApprovalRoutes {
    fn register(&mut self, node: &str, id: &Value) -> Option<String> {
        let key = (node.to_owned(), id.to_string());
        if let Some(existing) = self.backend.get(&key) {
            return self
                .frontend
                .get(existing)
                .filter(|r| !r.2)
                .map(|_| existing.clone());
        }
        if self.frontend.len() >= 128 {
            return None;
        }
        let mapped = format!("mesh-approval:{}", Uuid::new_v4());
        self.frontend
            .insert(mapped.clone(), (node.to_owned(), id.clone(), false));
        self.backend.insert(key, mapped.clone());
        Some(mapped)
    }
    fn respond(&mut self, id: &str) -> Result<(String, Value)> {
        let route = self
            .frontend
            .get_mut(id)
            .context("unknown native approval")?;
        if route.2 {
            bail!("native approval already answered");
        }
        route.2 = true;
        Ok((route.0.clone(), route.1.clone()))
    }
    fn resolve(&mut self, node: &str, id: &Value) -> Option<String> {
        let frontend = self.backend.remove(&(node.to_owned(), id.to_string()))?;
        self.frontend.remove(&frontend);
        Some(frontend)
    }
}

fn decorate_thread(thread: &mut Value, agent: &Value, local_node: &str) {
    if !thread.is_object() {
        return;
    }
    if !thread["extra"].is_object() {
        thread["extra"] = json!({});
    }
    thread["extra"]["mesh"] = json!({
        "nodeId":agent["node_id"],"nodeName":agent["node_name"],"homeDir":agent["home_dir"],
        "connectionStatus":agent["connection_status"],"isLocal":agent["node_id"]==local_node
    });
    for (native, metadata) in [("model", "model"), ("reasoningEffort", "reasoning_effort")] {
        if thread[native].is_null() && !agent[metadata].is_null() {
            thread[native] = agent[metadata].clone();
        }
    }
}

impl Hub {
    fn global_threads(&self, account: &str, p: &Value, local_node: &str) -> Result<Value> {
        let mut entries = self
            .agents_value(account)?
            .into_iter()
            .filter(|a| {
                if p["archived"].as_bool().unwrap_or(false) {
                    a["membership_status"] == "archived"
                } else {
                    a["membership_status"] == "joined"
                }
            })
            .filter_map(|agent| {
                let mut thread = agent.get("native_thread")?.clone();
                decorate_thread(&mut thread, &agent, local_node);
                Some(thread)
            })
            .filter(|thread| crate::native_thread::matches(thread, p))
            .collect::<Vec<_>>();
        if let Some(cwd) = p["cwd"].as_str() {
            entries.retain(|t| t["cwd"] == cwd);
        }
        if let Some(query) = p["searchTerm"].as_str().filter(|q| !q.is_empty()) {
            let query = query.to_lowercase();
            entries.retain(|t| {
                t["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query)
                    || t["id"].as_str().unwrap_or("").contains(&query)
            });
        }
        let sort_key = if p["sortKey"] == "created_at" {
            "createdAt"
        } else {
            "updatedAt"
        };
        entries.sort_by(|a, b| {
            b[sort_key]
                .as_i64()
                .cmp(&a[sort_key].as_i64())
                .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
        });
        if p["sortDirection"] == "asc" {
            entries.reverse();
        }
        let offset = match p["cursor"].as_str() {
            None => 0,
            Some(value) => value
                .strip_prefix("mesh-v1:")
                .context("cursor belongs to a different backend")?
                .parse::<usize>()
                .context("invalid Mesh pagination cursor")?,
        };
        let limit = p["limit"].as_u64().unwrap_or(100).clamp(1, 500) as usize;
        let total = entries.len();
        Ok(
            json!({"data":entries.into_iter().skip(offset).take(limit).collect::<Vec<_>>(),
            "nextCursor":if offset.saturating_add(limit)<total{Some(format!("mesh-v1:{}",offset+limit))}else{None},
            "backwardsCursor":null,"readStates":null}),
        )
    }
}

async fn ws_app(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    Query(query): Query<AppQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(credential) = hub.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if credential.role != "client"
        || credential
            .operations
            .as_ref()
            .is_some_and(|ops| !ops.iter().any(|op| op == "mesh.native"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let node = match hub.resolve_node(&credential.account_id, &query.node_id) {
        Ok(node) => node,
        Err(error) => return (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
    };
    let Ok(permit) = hub.ws_slots.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let Ok(account_permit) = hub
        .account_websocket_slots(&credential.account_id)
        .try_acquire_owned()
    else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let owner = Uuid::new_v4().to_string();
    let controlled_nodes = if query.global {
        match hub.nodes_value(&credential.account_id) {
            Ok(nodes) => nodes
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n["node_id"].as_str().map(str::to_owned))
                .collect::<Vec<_>>(),
            Err(error) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
            }
        }
    } else {
        vec![node.clone()]
    };
    {
        let mut controllers = hub.native_controllers.lock().expect("controllers lock");
        if controlled_nodes
            .iter()
            .any(|id| controllers.contains_key(&(credential.account_id.clone(), id.clone())))
        {
            return (
                StatusCode::CONFLICT,
                "a native controller is already attached to this node",
            )
                .into_response();
        }
        for id in &controlled_nodes {
            controllers.insert((credential.account_id.clone(), id.clone()), owner.clone());
        }
    }
    let fail_hub = hub.clone();
    let fail_nodes = controlled_nodes.clone();
    let fail_owner = owner.clone();
    let fail_account = credential.account_id.clone();
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_failed_upgrade(move |_error| {
            if let Ok(mut controllers) = fail_hub.native_controllers.lock() {
                for id in &fail_nodes {
                    let key = (fail_account.clone(), id.clone());
                    if controllers.get(&key) == Some(&fail_owner) {
                        controllers.remove(&key);
                    }
                }
            }
        })
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _account_permit = account_permit;
            native_connection(
                hub,
                credential,
                node,
                owner,
                controlled_nodes,
                query,
                socket,
            )
            .await
        })
        .into_response()
}

async fn native_connection(
    hub: Arc<Hub>,
    credential: Credential,
    node: String,
    owner: String,
    controlled_nodes: Vec<String>,
    query: AppQuery,
    socket: WebSocket,
) {
    let global = query.global;
    let viewer_node = query.viewer_node_id.unwrap_or_else(|| node.clone());
    let mut account_revoked = hub.account_revocation(&credential.account_id);
    if *account_revoked.borrow() {
        return;
    }
    let event_account = credential.account_id.clone();
    let actor = Actor {
        credential,
        generation: None,
        controller: Some(owner.clone()),
    };
    let (tx, mut rx) = mpsc::channel::<Value>(128);
    let (mut writer, mut reader) = socket.split();
    let writer_task = tokio::spawn(async move {
        while let Some(value) = rx.recv().await {
            if writer
                .send(Message::Text(value.to_string().into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });
    let mut events = hub.events.subscribe();
    let event_tx = tx.clone();
    let event_node = node.clone();
    let local_node = viewer_node.clone();
    let event_hub = hub.clone();
    let approvals: Arc<tokio::sync::Mutex<ApprovalRoutes>> = Default::default();
    let event_approvals = approvals.clone();
    let active_node = Arc::new(tokio::sync::Mutex::new(node.clone()));
    let event_task = tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event)
                    if event["account_id"] == event_account
                        && event["method"] == "mesh.node_event"
                        && (global || event["params"]["node_id"] == event_node) =>
                {
                    if let Some(native) = event.pointer("/params/event") {
                        let mut native = native.clone();
                        if native["method"] == "serverRequest/resolved" {
                            let original = &native["params"]["requestId"];
                            let node = event["params"]["node_id"].as_str().unwrap_or("");
                            let mapped = event_approvals.lock().await.resolve(node, original);
                            if let Some(mapped) = mapped {
                                native["params"]["requestId"] = json!(mapped);
                            }
                        }
                        if native.get("id").is_some() && native.get("method").is_some() {
                            let Some(mapped) = event_approvals.lock().await.register(
                                event["params"]["node_id"].as_str().unwrap_or(""),
                                &native["id"],
                            ) else {
                                continue;
                            };
                            native["id"] = json!(mapped);
                        }
                        if let Some(thread) = native.pointer_mut("/params/thread")
                            && let Some(id) = thread["id"].as_str()
                            && let Ok(agent) = event_hub.resolve_agent(&event_account, id)
                        {
                            decorate_thread(thread, &agent, &local_node);
                        }
                        if event_tx.send(native).await.is_err() {
                            break;
                        }
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let _ = event_tx
                        .send(json!({"method":"mesh/resyncRequired","params":{}}))
                        .await;
                }
                Err(_) => break,
            }
        }
    });
    let slots = Arc::new(tokio::sync::Semaphore::new(32));
    let mut window = tokio::time::Instant::now();
    let mut count = 0;
    loop {
        let message = tokio::select! {
            message = reader.next() => message,
            changed = account_revoked.changed() => {
                if changed.is_err() || *account_revoked.borrow() {
                    break;
                }
                continue;
            }
        };
        let Some(Ok(message)) = message else {
            break;
        };
        let text = match message {
            Message::Text(text) => text,
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => break,
        };
        if text.len() > MAX_FRAME {
            break;
        }
        if window.elapsed() >= Duration::from_secs(1) {
            window = tokio::time::Instant::now();
            count = 0;
        }
        count += 1;
        if count > 200 {
            break;
        }
        let request: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(_) => {
                let _ = tx
                    .send(json!({"id":null,"error":{"code":-32700,"message":"invalid JSON"}}))
                    .await;
                continue;
            }
        };
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            let _=tx.send(json!({"id":request.get("id"),"error":{"code":-32029,"message":"native concurrency limit reached"}})).await;
            continue;
        };
        let hub = hub.clone();
        let actor = actor.clone();
        let tx = tx.clone();
        let viewer_node = viewer_node.clone();
        let active_node = active_node.clone();
        let approvals = approvals.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let mut request = request;
            let frontend_id = request.get("id").cloned().unwrap_or(Value::Null);
            let response: Result<Value> = async {
                let method = request["method"].as_str().unwrap_or("").to_string();
                if global && method == "thread/start" {
                    bail!("global thread creation requires an explicit destination Node; use /spawn or the selected local view");
                }
                let mut destination = active_node.lock().await.clone();
                if global && method == "thread/list" {return hub.global_threads(&actor.credential.account_id,&request["params"],&viewer_node);}
                if method.is_empty() {
                    let id = request["id"].as_str().context("unknown native response ID")?;
                    let (target,native_id) = approvals.lock().await.respond(id)?;
                    destination = target;
                    request["id"] = native_id;
                } else if global {
                    if let Some(id) = request.pointer("/params/threadId").and_then(Value::as_str)
                        && let Ok(agent) = hub.resolve_agent(&actor.credential.account_id, id)
                    {destination = required(&agent,"node_id")?.to_owned();}
                    if matches!(method.as_str(),"thread/resume"|"thread/fork"|"turn/start") {*active_node.lock().await=destination.clone();}
                }
                let response = hub.answer(&actor,json!({"id":frontend_id,"method":"mesh.native","params":{"node_id":destination,"request":request}})).await;
                if let Some(error) = response.get("error") {bail!("{}",error["message"].as_str().unwrap_or("native request rejected"));}
                let mut result = response.get("result").cloned().unwrap_or(Value::Null);
                if method=="initialize" {
                    if !result["meshCapabilities"].is_array(){result["meshCapabilities"]=json!([]);}
                    let capabilities=result["meshCapabilities"].as_array_mut().expect("array set");
                    if !capabilities.iter().any(|cap|cap=="mesh_router"){capabilities.push(json!("mesh_router"));}
                }
                if let Some(thread) = result.get_mut("thread")
                    && let Some(id) = thread["id"].as_str()
                    && let Ok(agent) = hub.resolve_agent(&actor.credential.account_id, id)
                {decorate_thread(thread,&agent,&viewer_node);}
                Ok(result)
            }.await;
            let response = match response {
                Ok(result) => json!({"id":frontend_id,"result":result}),
                Err(error) => {
                    json!({"id":frontend_id,"error":{"code":-32000,"message":error.to_string()}})
                }
            };
            // App Server responses and notifications must not receive a JSON-RPC response.
            if request.get("method").is_some() && request.get("id").is_some() {
                let _ = tx.send(response).await;
            }
        });
    }
    writer_task.abort();
    event_task.abort();
    let mut controllers = hub.native_controllers.lock().expect("controllers lock");
    let _ = controlled_nodes;
    controllers.retain(|_, value| value != &owner);
}

async fn ws_node(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(credential) = hub.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if credential.role != "node" {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(permit) = hub.ws_slots.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let Ok(account_permit) = hub
        .account_websocket_slots(&credential.account_id)
        .try_acquire_owned()
    else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _account_permit = account_permit;
            socket_connection(hub, credential, socket).await
        })
        .into_response()
}

async fn ws_client(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(credential) = hub.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if credential.role != "client" {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(permit) = hub.ws_slots.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let Ok(account_permit) = hub
        .account_websocket_slots(&credential.account_id)
        .try_acquire_owned()
    else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _account_permit = account_permit;
            socket_connection(hub, credential, socket).await
        })
        .into_response()
}

async fn socket_connection(hub: Arc<Hub>, credential: Credential, socket: WebSocket) {
    let mut account_revoked = hub.account_revocation(&credential.account_id);
    if *account_revoked.borrow() {
        return;
    }
    let (tx, mut rx) = mpsc::channel::<Value>(128);
    let (revoke, mut revoked) = watch::channel(false);
    let _revoke_guard = revoke.clone();
    let generation = if credential.role == "node" {
        let node = credential
            .node_id
            .as_deref()
            .expect("validated node identity");
        let generation = {
            let db = match hub.db.lock() {
                Ok(db) => db,
                Err(_) => return,
            };
            if db.execute("UPDATE nodes SET generation=generation+1,online=0 WHERE account_id=?1 AND node_id=?2",params![credential.account_id,node]).is_err(){return;}
            match db.query_row(
                "SELECT generation FROM nodes WHERE account_id=?1 AND node_id=?2",
                params![credential.account_id, node],
                |r| r.get(0),
            ) {
                Ok(g) => g,
                Err(_) => return,
            }
        };
        let mut nodes = hub.nodes.write().await;
        let key = (credential.account_id.clone(), node.to_owned());
        if nodes
            .get(&key)
            .is_some_and(|current| current.generation > generation)
        {
            return;
        }
        nodes.insert(
            key,
            NodeConnection {
                generation,
                tx: tx.clone(),
                revoke: revoke.clone(),
            },
        );
        Some(generation)
    } else {
        None
    };
    let actor = Actor {
        credential,
        generation,
        controller: None,
    };
    let (mut writer, mut reader) = socket.split();
    let write_task = tokio::spawn(async move {
        while let Some(value) = rx.recv().await {
            if writer
                .send(Message::Text(value.to_string().into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });
    let mut subscription = hub.events.subscribe();
    let event_tx = tx.clone();
    let client = actor.credential.role == "client";
    let event_actor = actor.clone();
    let event_task = tokio::spawn(async move {
        if client {
            loop {
                match subscription.recv().await {
                    Ok(mut event) => {
                        if event["account_id"] != event_actor.credential.account_id {
                            continue;
                        }
                        if let Some(object) = event.as_object_mut() {
                            object.remove("account_id");
                        }
                        let permission = match event["method"].as_str() {
                            Some("mesh.node_event") => "mesh.native",
                            Some("mesh.agent_updated") => "mesh.list_agents",
                            _ => "mesh.list_nodes",
                        };
                        if !event_actor.allows(permission) {
                            continue;
                        }
                        if event_tx.send(event).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let _ = event_tx
                            .send(json!({"method":"mesh.resync_required","params":{}}))
                            .await;
                    }
                    Err(_) => break,
                }
            }
        }
    });
    let mut window = tokio::time::Instant::now();
    let mut count = 0u32;
    let per_connection = Arc::new(tokio::sync::Semaphore::new(32));
    loop {
        let message = tokio::select! {
            message = reader.next() => message,
            changed = revoked.changed() => {
                if changed.is_err() || *revoked.borrow() {
                    break;
                }
                continue;
            }
            changed = account_revoked.changed() => {
                if changed.is_err() || *account_revoked.borrow() {
                    break;
                }
                continue;
            }
        };
        let Some(Ok(message)) = message else {
            break;
        };
        if hub.valid_generation(&actor).await.is_err() {
            break;
        }
        let text = match message {
            Message::Text(text) => text,
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => break,
        };
        if text.len() > MAX_FRAME {
            break;
        }
        if window.elapsed() >= Duration::from_secs(1) {
            window = tokio::time::Instant::now();
            count = 0;
        }
        count += 1;
        if count > 200 {
            let _ = tx
                .send(json!({"error":{"code":-32029,"message":"connection rate limit exceeded"}}))
                .await;
            break;
        }
        let request: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(_) => {
                let _ = tx
                    .send(json!({"id":null,"error":{"code":-32700,"message":"invalid JSON"}}))
                    .await;
                continue;
            }
        };
        if request.get("method").is_none() {
            if let (Some(node), Some(id), Some(generation)) = (
                actor.credential.node_id.as_deref(),
                request["id"].as_str(),
                actor.generation,
            ) {
                let pending = {
                    let mut all = hub.pending.lock().expect("pending lock");
                    if all.get(id).is_some_and(|p| {
                        p.account_id == actor.credential.account_id
                            && p.node_id == node
                            && p.generation == generation
                    }) {
                        all.remove(id)
                    } else {
                        None
                    }
                };
                if let Some(pending) = pending {
                    let _ = pending.tx.send(request);
                }
            }
            continue;
        }
        // Native streaming notifications are local validation+broadcast only.
        // Process them with backpressure instead of spending request slots: a
        // burst of token events must not reject a genuine Mesh tool RPC.
        // Authentication, generation, frame and rate limits still apply.
        if request.get("id").is_none() && request["method"] == "mesh.node_event" {
            let _ = hub.answer(&actor, request).await;
            continue;
        }
        let Ok(permit) = per_connection.clone().try_acquire_owned() else {
            let _=tx.send(json!({"id":request.get("id"),"error":{"code":-32029,"message":"connection concurrency limit reached"}})).await;
            continue;
        };
        let hub = hub.clone();
        let actor = actor.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let response = hub.answer(&actor, request.clone()).await;
            if request.get("id").is_some() {
                let _ = tx.send(response).await;
            }
        });
    }
    write_task.abort();
    event_task.abort();
    if let (Ok(node), Some(generation)) = (actor.node_id(), actor.generation) {
        hub.disconnect(&actor.credential.account_id, node, generation)
            .await;
    }
}

async fn node_check(State(hub): State<Arc<Hub>>, headers: HeaderMap) -> Response {
    match hub.authenticate(&headers) {
        Some(grant) if grant.role == "node" => Json(json!({"node_id":grant.node_id,"role":"node","version":env!("CARGO_PKG_VERSION"),"protocol_version":1})).into_response(),
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

pub async fn run(
    bind: SocketAddr,
    db: PathBuf,
    credentials: PathBuf,
    public_url: Option<String>,
) -> Result<()> {
    if !bind.ip().is_loopback() {
        bail!(
            "Hub plaintext listener must bind loopback; use SSH tunnels or a verified TLS reverse proxy"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&credentials)?.permissions().mode();
        if mode & 0o077 != 0 {
            bail!("credentials file must not be accessible to group/others (use chmod 600)");
        }
    }
    let grants: Credentials = serde_json::from_slice(&std::fs::read(&credentials)?)?;
    let mut hub = Hub::open(db, grants)?;
    hub.credentials_file = Some(credentials);
    hub.public_url = public_url
        .map(|url| enrollment::validate_public_url(&url))
        .transpose()?;
    enrollment::recover(&hub)?;
    let hub = Arc::new(hub);
    tokio::spawn(hub.clone().maintenance());
    let app = Router::new()
        .merge(crate::web::router())
        .merge(account_web::router())
        .merge(enrollment::router())
        .route(
            "/health",
            get(|| async { Json(json!({"service":"codex-mesh","protocol_version":1,"version":env!("CARGO_PKG_VERSION")})) }),
        )
        .route("/v1/node/check", get(node_check))
        .route(
            "/v1/web/session",
            get(web_session_status)
                .post(web_login)
                .delete(web_logout),
        )
        .route("/v1/node", get(ws_node))
        .route("/v1/client", get(ws_client))
        .route("/v1/rpc", post(rpc))
        .route("/v1/app", get(ws_app))
        .layer(DefaultBodyLimit::max(MAX_FRAME))
        .with_state(hub);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind,"Mesh Hub listening on loopback");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Hub, Actor, Actor) {
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        let credentials = Credentials {
            credentials: vec![
                Credential {
                    account_id: legacy_account(),
                    token_sha256: "a".repeat(64),
                    role: "node".into(),
                    node_id: Some(first.clone()),
                    name: "one".into(),
                    operations: None,
                    can_enroll_nodes: false,
                },
                Credential {
                    account_id: legacy_account(),
                    token_sha256: "b".repeat(64),
                    role: "node".into(),
                    node_id: Some(second.clone()),
                    name: "two".into(),
                    operations: None,
                    can_enroll_nodes: false,
                },
            ],
        };
        let a = Actor {
            credential: credentials.credentials[0].clone(),
            generation: Some(1),
            controller: None,
        };
        let b = Actor {
            credential: credentials.credentials[1].clone(),
            generation: Some(1),
            controller: None,
        };
        (Hub::open(":memory:".into(), credentials).unwrap(), a, b)
    }
    #[tokio::test]
    async fn live_node_admission_reads_new_grants_without_sessions_or_restart() {
        let (mut hub, _, _) = fixture();
        let root = std::env::temp_dir().join(format!("mesh-admission-{}", Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let grants = root.join("credentials.json");
        std::fs::write(&grants, r#"{"credentials":[]}"#).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&grants, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        hub.credentials_file = Some(grants.clone());
        let id = Uuid::new_v4().to_string();
        let token = "live-admission-test-token-with-more-than-32-bytes";
        let mut headers = HeaderMap::new();
        headers.insert("authorization", format!("Bearer {token}").parse().unwrap());
        assert!(hub.authenticate(&headers).is_none());
        std::fs::write(&grants,json!({"credentials":[{"name":"new-node","role":"node","node_id":id,"token_sha256":format!("{:x}",Sha256::digest(token))}]}).to_string()).unwrap();
        let hub = Arc::new(hub);
        let response = node_check(State(hub.clone()), headers).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            hub.agents_value(crate::accounts::LEGACY_ACCOUNT)
                .unwrap()
                .is_empty()
        );
        assert!(
            hub.nodes_value(crate::accounts::LEGACY_ACCOUNT)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .all(|n| n["node_id"] != id)
        );
        assert!(
            hub.db
                .lock()
                .unwrap()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM nodes WHERE account_id=?1 AND node_id=?2)",
                    params![crate::accounts::LEGACY_ACCOUNT, id],
                    |row| row.get::<_, bool>(0),
                )
                .unwrap()
        );
        let original = std::fs::read(&grants).unwrap();
        std::fs::write(&grants, "invalid partial document").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("authorization", format!("Bearer {token}").parse().unwrap());
        assert!(hub.authenticate(&headers).is_none());
        std::fs::write(&grants, original).unwrap();
        let manager = Actor {
            credential: Credential {
                role: "client".into(),
                node_id: None,
                ..hub.credentials[0].clone()
            },
            generation: None,
            controller: None,
        };
        let removed = hub
            .delete_node(&manager, &json!({"node_id":id}))
            .await
            .unwrap();
        assert_eq!(removed["credential_revoked"], true);
        assert_eq!(removed["removed_agents"], 0);
        assert!(hub.authenticate(&headers).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    fn join(hub: &Hub, actor: &Actor) -> String {
        let id = Uuid::new_v4().to_string();
        hub.upsert_agent(actor,&json!({"agent":{"session_id":id,"name":"test","cwd":"/tmp/test","task_status":"idle"}})).unwrap();
        id
    }
    #[tokio::test]
    async fn delayed_task_state_cannot_rejoin_after_leave() {
        let (hub, actor, other) = fixture();
        let id = join(&hub, &actor);
        let (tx, _rx) = mpsc::channel(1);
        let (revoke, _revoked) = watch::channel(false);
        hub.nodes.write().await.insert(
            (
                actor.credential.account_id.clone(),
                actor.node_id().unwrap().to_owned(),
            ),
            NodeConnection {
                generation: 1,
                tx,
                revoke,
            },
        );
        let snapshot = hub
            .resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
            .unwrap();
        hub.dispatch(&actor, "mesh.leave", json!({"session_id":id}))
            .await
            .unwrap();
        let result = hub
            .upsert_agent(&actor, &json!({"agent":snapshot,"state_only":true}))
            .unwrap();
        assert_eq!(result["ignored"], true);
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["membership_status"],
            "left"
        );
        assert!(
            hub.upsert_agent(&other, &json!({"agent":snapshot,"state_only":true}))
                .is_err()
        );
        // Explicit enrollment remains possible, but state updates alone cannot
        // create a never-enrolled thread or unarchive one.
        hub.upsert_agent(&actor, &json!({"agent":snapshot}))
            .unwrap();
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["membership_status"],
            "joined"
        );
        let mut archived = snapshot.clone();
        archived["membership_status"] = json!("archived");
        hub.upsert_agent(&actor, &json!({"agent":archived}))
            .unwrap();
        assert_eq!(
            hub.upsert_agent(&actor, &json!({"agent":snapshot,"state_only":true}))
                .unwrap()["ignored"],
            true
        );
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["membership_status"],
            "archived"
        );
        let mut fresh = snapshot;
        fresh["session_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(
            hub.upsert_agent(&actor, &json!({"agent":fresh,"state_only":true}))
                .unwrap()["ignored"],
            true
        );
        assert!(
            hub.resolve_agent(
                crate::accounts::LEGACY_ACCOUNT,
                fresh["session_id"].as_str().unwrap()
            )
            .is_err()
        );
    }
    #[tokio::test]
    async fn native_event_burst_does_not_consume_rpc_slots() {
        use tokio_tungstenite::tungstenite::{Message as WsMessage, client::IntoClientRequest};
        let (mut hub, _, _) = fixture();
        let token = "unit-event-burst-private-node-token";
        hub.credentials[0].token_sha256 = format!("{:x}", Sha256::digest(token));
        let hub = Arc::new(hub);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new()
            .route("/v1/node/check", get(node_check))
            .route("/v1/node", get(ws_node))
            .with_state(hub);
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let mut request = format!("ws://{address}/v1/node")
            .into_client_request()
            .unwrap();
        request
            .headers_mut()
            .insert("Authorization", format!("Bearer {token}").parse().unwrap());
        let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
        // These unit-fixture events have no native history or inference. They use
        // the explicitly allowed unscoped deprecation notice event.
        for _ in 0..80 {
            socket.send(WsMessage::Text(json!({"method":"mesh.node_event","params":{"event":{"method":"deprecationNotice","params":{}}}}).to_string().into())).await.unwrap();
        }
        socket
            .send(WsMessage::Text(
                json!({"id":"read-after-burst","method":"mesh.list_nodes","params":{}})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let message = socket.next().await.unwrap().unwrap();
                if let WsMessage::Text(text) = message {
                    let response: Value = serde_json::from_str(&text).unwrap();
                    assert!(response.get("error").is_none(), "{response}");
                    if response["id"] == "read-after-burst" {
                        break;
                    }
                }
            }
        })
        .await
        .unwrap();
        socket.close(None).await.unwrap();
        server.abort();
    }

    #[test]
    fn steer_requires_recipient_opt_in_not_sender_claim() {
        let (hub, a, b) = fixture();
        let sender = join(&hub, &a);
        let recipient = join(&hub, &b);
        let request = json!({"session_id":sender,"recipient_session_id":recipient,"content":"hello","delivery_mode":"steer","stock_message_input":true});
        assert!(hub.send_message(&a, &request).is_err());
        hub.upsert_agent(&b,&json!({"agent":{"session_id":recipient,"name":"stock","cwd":"/tmp/test","stock_message_input":true}})).unwrap();
        assert!(hub.send_message(&a, &request).is_ok());
    }

    #[test]
    fn duplicate_native_identity_cannot_move_between_nodes() {
        let (hub, a, b) = fixture();
        let id = join(&hub, &a);
        assert!(
            hub.upsert_agent(
                &b,
                &json!({"agent":{"session_id":id,"name":"impostor","cwd":"/tmp"}})
            )
            .unwrap_err()
            .to_string()
            .contains("duplicate")
        );
    }
    #[test]
    fn caller_cannot_impersonate_other_node_session() {
        let (hub, a, b) = fixture();
        let first = join(&hub, &a);
        let second = join(&hub, &b);
        assert!(
            hub.send_message(
                &a,
                &json!({"session_id":second,"recipient_session_id":first,"content":"spoof"})
            )
            .is_err()
        );
        assert!(hub.send_message(&a,&json!({"session_id":first,"sender_session_id":second,"recipient_session_id":second,"content":"spoof"})).is_err());
    }
    #[test]
    fn native_mesh_control_enforces_the_underlying_operation_acl() {
        let limited = Actor {
            credential: Credential {
                account_id: legacy_account(),
                token_sha256: "c".repeat(64),
                role: "client".into(),
                node_id: None,
                name: "native-only".into(),
                operations: Some(vec!["mesh.native".into()]),
                can_enroll_nodes: false,
            },
            generation: None,
            controller: None,
        };

        assert!(limited.allows("mesh.native"));
        assert!(authorize_mesh_control(&limited, "mesh_get_diff").is_ok());
        for operation in [
            "mesh_list_nodes",
            "mesh_list_agents",
            "mesh_send_message",
            "mesh_create_agent",
            "mesh_get_messages",
        ] {
            assert!(
                authorize_mesh_control(&limited, operation).is_err(),
                "{operation} must require its own operation grant"
            );
        }

        let peer_ops = Actor {
            credential: Credential {
                account_id: legacy_account(),
                operations: Some(vec!["mesh.send_message".into(), "mesh.create_agent".into()]),
                ..limited.credential.clone()
            },
            ..limited.clone()
        };
        assert!(authorize_mesh_control(&peer_ops, "mesh_send_message").is_ok());
        assert!(authorize_mesh_control(&peer_ops, "mesh_create_agent").is_ok());
        assert!(authorize_mesh_control(&peer_ops, "mesh_list_nodes").is_err());
        assert!(authorize_mesh_control(&peer_ops, "mesh_rename_agent").is_err());
    }
    #[tokio::test]
    async fn native_only_client_cannot_forward_peer_control_operations() {
        let (hub, node, _) = fixture();
        join(&hub, &node);
        let actor = Actor {
            credential: Credential {
                account_id: legacy_account(),
                token_sha256: "c".repeat(64),
                role: "client".into(),
                node_id: None,
                name: "native-only".into(),
                operations: Some(vec!["mesh.native".into()]),
                can_enroll_nodes: false,
            },
            generation: None,
            controller: Some("restricted-controller".into()),
        };
        for operation in ["mesh_send_message", "mesh_create_agent", "mesh_list_nodes"] {
            let error = hub
                .dispatch(
                    &actor,
                    "mesh.native",
                    json!({"node_id":node.node_id().unwrap(),"request":{
                        "method":"mesh/control","params":{
                            "threadId":"test-thread","operation":operation,"arguments":{}
                        }
                    }}),
                )
                .await
                .unwrap_err();
            assert!(error.to_string().contains("credential ACL"), "{error}");
            assert!(hub.native_controllers.lock().unwrap().is_empty());
            assert!(hub.pending.lock().unwrap().is_empty());
        }
    }
    #[test]
    fn messages_are_idempotent_ordered_and_acknowledgments_are_monotonic() {
        let (hub, a, b) = fixture();
        let first = join(&hub, &a);
        let second = join(&hub, &b);
        let p = json!({"session_id":first,"recipient_session_id":second,"message_id":"test-id","content":"hello"});
        assert_eq!(hub.send_message(&a, &p).unwrap()["duplicate"], false);
        assert_eq!(hub.send_message(&a, &p).unwrap()["duplicate"], true);
        let mut changed = p.clone();
        changed["content"] = json!("different");
        assert!(hub.send_message(&a, &changed).is_err());
        let inbox = hub.inbox(&b, &json!({"session_id":second})).unwrap();
        assert_eq!(inbox.as_array().unwrap().len(), 1);
        hub.ack(
            &b,
            &json!({"session_id":second,"message_id":"test-id","stage":"processed"}),
        )
        .unwrap();
        hub.ack(
            &b,
            &json!({"session_id":second,"message_id":"test-id","stage":"node_received"}),
        )
        .unwrap();
        assert_eq!(
            hub.inbox(&b, &json!({"session_id":second})).unwrap(),
            json!([])
        );
        assert!(
            hub.ack(
                &a,
                &json!({"session_id":first,"message_id":"test-id","stage":"processed"})
            )
            .is_err()
        );
    }
    #[test]
    fn offline_does_not_rewrite_task_state() {
        let (hub, a, _) = fixture();
        let id = join(&hub, &a);
        let agent = hub
            .resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
            .unwrap();
        assert_eq!(agent["connection_status"], "offline");
        assert_eq!(agent["task_status"], "idle");
        assert_eq!(agent["membership_status"], "joined");
    }
    #[test]
    fn ambiguous_names_require_exact_identity() {
        let (hub, a, b) = fixture();
        let id = join(&hub, &a);
        join(&hub, &b);
        assert!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, "test")
                .is_err()
        );
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["session_id"],
            id
        );
    }
    #[test]
    fn message_size_ttl_and_depth_are_bounded() {
        let (hub, a, b) = fixture();
        let first = join(&hub, &a);
        let second = join(&hub, &b);
        for extra in [
            json!({"ttl_seconds":86401}),
            json!({"delegation_depth":5}),
            json!({"content":"x".repeat(MAX_CONTENT+1)}),
            json!({"delivery_mode":"steer"}),
        ] {
            let mut p = json!({"session_id":first,"recipient_session_id":second,"content":"hello"});
            p.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            assert!(hub.send_message(&a, &p).is_err());
        }
    }

    #[test]
    fn global_native_list_keeps_paths_and_excludes_left_members() {
        let (hub, a, b) = fixture();
        let first = join(&hub, &a);
        let second = join(&hub, &b);
        for (actor, id) in [(&a, &first), (&b, &second)] {
            hub.upsert_agent(actor,&json!({"agent":{"session_id":id,"name":"test","cwd":"/data/project",
                "native_thread":{"id":id,"cwd":"/data/project","name":"test","createdAt":1,"updatedAt":2,"turns":[]}}})).unwrap();
        }
        let local = a.node_id().unwrap();
        let page = hub
            .global_threads(crate::accounts::LEGACY_ACCOUNT, &json!({"limit":1}), local)
            .unwrap();
        assert_eq!(page["data"].as_array().unwrap().len(), 1);
        assert_eq!(page["data"][0]["cwd"], "/data/project");
        let cursor = page["nextCursor"].as_str().unwrap();
        let next = hub
            .global_threads(
                crate::accounts::LEGACY_ACCOUNT,
                &json!({"limit":1,"cursor":cursor}),
                local,
            )
            .unwrap();
        assert_ne!(page["data"][0]["id"], next["data"][0]["id"]);
        let all = hub
            .global_threads(crate::accounts::LEGACY_ACCOUNT, &json!({}), local)
            .unwrap();
        assert_eq!(
            all["data"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| t["extra"]["mesh"]["isLocal"] == true)
                .count(),
            1
        );
        hub.db
            .lock()
            .unwrap()
            .execute(
                "UPDATE agents SET membership='left' WHERE session_id=?1",
                [second],
            )
            .unwrap();
        let all = hub
            .global_threads(crate::accounts::LEGACY_ACCOUNT, &json!({}), local)
            .unwrap();
        assert_eq!(all["data"].as_array().unwrap().len(), 1);
        assert!(
            hub.global_threads(
                crate::accounts::LEGACY_ACCOUNT,
                &json!({"cursor":"other-backend"}),
                local
            )
            .is_err()
        );
    }

    #[test]
    fn native_display_metadata_does_not_rewrite_identity_or_execution_path() {
        let mut thread =
            json!({"id":"original-native-id","cwd":"/home/remote/projects/demo","extra":{}});
        let agent = json!({"node_id":"remote-node","node_name":"gpuplct","home_dir":"/home/remote","connection_status":"offline"});
        decorate_thread(&mut thread, &agent, "local-node");
        assert_eq!(thread["cwd"], "/home/remote/projects/demo");
        assert_eq!(thread["id"], "original-native-id");
        assert_eq!(thread["extra"]["mesh"]["homeDir"], "/home/remote");
        assert_eq!(thread["extra"]["mesh"]["connectionStatus"], "offline");
        assert_eq!(thread["extra"]["mesh"]["isLocal"], false);
    }

    #[tokio::test]
    async fn web_cookie_restores_management_session_without_persisting_token() {
        let token = "web-session-test-management-token-more-than-32-bytes";
        let credentials = Credentials {
            credentials: vec![Credential {
                account_id: legacy_account(),
                token_sha256: format!("{:x}", Sha256::digest(token)),
                role: "client".into(),
                node_id: None,
                name: "web-manager".into(),
                operations: None,
                can_enroll_nodes: false,
            }],
        };
        let root = std::env::temp_dir().join(format!("mesh-web-session-{}", Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let file = root.join("credentials.json");
        std::fs::write(&file, serde_json::to_vec(&json!({"credentials":[{"name":"web-manager","role":"client","token_sha256":format!("{:x}",Sha256::digest(token))}]})).unwrap()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let mut hub = Hub::open(":memory:".into(), credentials).unwrap();
        hub.credentials_file = Some(file.clone());
        hub.public_url = Some("https://mesh.example".into());
        let hub = Arc::new(hub);
        let mut bearer = HeaderMap::new();
        bearer.insert("authorization", format!("Bearer {token}").parse().unwrap());
        let login = web_login(
            State(hub.clone()),
            ConnectInfo("127.0.0.1:12345".parse().unwrap()),
            bearer,
        )
        .await;
        assert_eq!(login.status(), StatusCode::OK);
        assert_eq!(login.headers()[header::CACHE_CONTROL], "no-store");
        let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(
            cookie.contains("HttpOnly")
                && cookie.contains("SameSite=Strict")
                && cookie.contains("Secure")
        );
        assert!(!cookie.contains(token));
        let pair = cookie.split(';').next().unwrap();
        let mut browser = HeaderMap::new();
        browser.insert(header::COOKIE, pair.parse().unwrap());
        assert_eq!(
            web_session_status(State(hub.clone()), browser.clone())
                .await
                .status(),
            StatusCode::OK
        );
        let response = rpc(
            State(hub.clone()),
            browser.clone(),
            Json(json!({"id":1,"method":"mesh.list_nodes","params":{}})),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        std::fs::write(&file, r#"{"credentials":[]}"#).unwrap();
        assert_eq!(
            web_session_status(State(hub.clone()), browser.clone())
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let logout = web_logout(State(hub.clone()), browser.clone()).await;
        assert!(
            logout.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .contains("Max-Age=0")
        );
        assert_eq!(
            web_session_status(State(hub.clone()), browser)
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn hello_uses_setup_display_name_instead_of_credential_label() {
        let (hub, actor, _) = fixture();
        assert!(
            hub.nodes_value(crate::accounts::LEGACY_ACCOUNT)
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
        );
        hub.db
            .lock()
            .unwrap()
            .execute(
                "UPDATE nodes SET generation=1 WHERE account_id=?1 AND node_id=?2",
                params![actor.credential.account_id, actor.node_id().unwrap()],
            )
            .unwrap();
        let (tx, _rx) = mpsc::channel(1);
        let (revoke, _revoked) = watch::channel(false);
        hub.nodes.write().await.insert(
            (
                actor.credential.account_id.clone(),
                actor.node_id().unwrap().to_owned(),
            ),
            NodeConnection {
                generation: 1,
                tx,
                revoke,
            },
        );
        hub.dispatch(&actor, "mesh.hello", json!({"protocol_version":1,"node_name":"chosen-host","hostname":"machine","home_dir":"/home/test"})).await.unwrap();
        let nodes = hub.nodes_value(crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert_eq!(nodes[0]["node_name"], "chosen-host");
        assert!(
            hub.dispatch(
                &actor,
                "mesh.hello",
                json!({"protocol_version":1,"node_name":"bad\nname"})
            )
            .await
            .is_err()
        );
        assert_eq!(
            hub.nodes_value(crate::accounts::LEGACY_ACCOUNT).unwrap()[0]["node_name"],
            "chosen-host"
        );
        hub.disconnect(&actor.credential.account_id, actor.node_id().unwrap(), 1)
            .await;
        let nodes = hub.nodes_value(crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert_eq!(nodes.as_array().unwrap().len(), 1);
        assert_eq!(nodes[0]["node_name"], "chosen-host");
        assert_eq!(nodes[0]["connection_status"], "offline");
        assert!(nodes[0]["last_seen_at"].as_i64().unwrap() > 0);
    }

    #[test]
    fn legacy_nodes_with_agents_remain_visible_without_a_timestamp() {
        let (hub, actor, _) = fixture();
        join(&hub, &actor);
        let nodes = hub.nodes_value(crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert_eq!(nodes.as_array().unwrap().len(), 1);
        assert_eq!(nodes[0]["node_id"], actor.node_id().unwrap());
        assert_eq!(nodes[0]["last_seen_at"], 0);
    }

    #[tokio::test]
    async fn agent_removal_requires_online_node_and_updates_membership() {
        let (hub, node, _) = fixture();
        let id = join(&hub, &node);
        let manager = Actor {
            credential: Credential {
                account_id: legacy_account(),
                token_sha256: "c".repeat(64),
                role: "client".into(),
                node_id: None,
                name: "manager".into(),
                operations: None,
                can_enroll_nodes: false,
            },
            generation: None,
            controller: None,
        };
        assert!(
            hub.delete_agent(&node, &json!({"session_id":id}))
                .await
                .is_err()
        );
        assert!(
            hub.delete_agent(&manager, &json!({"session_id":id}))
                .await
                .is_err()
        );
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["membership_status"],
            "joined"
        );
        let (tx, mut rx) = mpsc::channel(1);
        let (revoke, _revoked) = watch::channel(false);
        hub.nodes.write().await.insert(
            (
                node.credential.account_id.clone(),
                node.node_id().unwrap().to_owned(),
            ),
            NodeConnection {
                generation: 1,
                tx,
                revoke,
            },
        );
        let hub = Arc::new(hub);
        let responder = {
            let hub = hub.clone();
            tokio::spawn(async move {
                let request = rx.recv().await.unwrap();
                assert_eq!(request["method"], "node.leave");
                let request_id = request["id"].as_str().unwrap().to_owned();
                let pending = hub.pending.lock().unwrap().remove(&request_id).unwrap();
                pending
                    .tx
                    .send(json!({"id":request_id,"result":{"membership_status":"left"}}))
                    .unwrap();
            })
        };
        let result = hub
            .delete_agent(&manager, &json!({"session_id":id}))
            .await
            .unwrap();
        assert_eq!(result["membership_status"], "left");
        responder.await.unwrap();
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &id)
                .unwrap()["membership_status"],
            "left"
        );
    }

    #[tokio::test]
    async fn node_removal_revokes_file_connection_and_hub_records() {
        let (mut hub, mut node, other) = fixture();
        let token = "deleted-node-token-with-more-than-32-characters";
        node.credential.token_sha256 = format!("{:x}", Sha256::digest(token));
        hub.credentials[0].token_sha256 = node.credential.token_sha256.clone();
        let manager = Actor {
            credential: Credential {
                account_id: legacy_account(),
                token_sha256: "c".repeat(64),
                role: "client".into(),
                node_id: None,
                name: "manager".into(),
                operations: None,
                can_enroll_nodes: false,
            },
            generation: None,
            controller: None,
        };
        let root = std::env::temp_dir().join(format!("mesh-node-delete-{}", Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let file = root.join("credentials.json");
        std::fs::write(&file, serde_json::to_vec(&json!({"credentials":[
            {"name":"one","role":"node","node_id":node.node_id().unwrap(),"token_sha256":node.credential.token_sha256},
            {"name":"two","role":"node","node_id":other.node_id().unwrap(),"token_sha256":other.credential.token_sha256},
            {"name":"manager","role":"client","token_sha256":"c".repeat(64)}
        ]})).unwrap()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        hub.credentials_file = Some(file.clone());
        let first = join(&hub, &node);
        let second = join(&hub, &other);
        hub.send_message(
            &node,
            &json!({"session_id":first,"recipient_session_id":second,"content":"test"}),
        )
        .unwrap();
        let (tx, _rx) = mpsc::channel(1);
        let (revoke, mut revoked) = watch::channel(false);
        hub.nodes.write().await.insert(
            (
                node.credential.account_id.clone(),
                node.node_id().unwrap().to_owned(),
            ),
            NodeConnection {
                generation: 1,
                tx,
                revoke,
            },
        );
        let result = hub
            .delete_node(&manager, &json!({"node_id":node.node_id().unwrap()}))
            .await
            .unwrap();
        assert_eq!(result["credential_revoked"], true);
        assert_eq!(result["removed_agents"], 1);
        assert!(*revoked.borrow_and_update());
        assert!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &first)
                .is_err()
        );
        assert_eq!(
            hub.resolve_agent(crate::accounts::LEGACY_ACCOUNT, &second)
                .unwrap()["session_id"],
            second
        );
        let grants: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(grants["credentials"].as_array().unwrap().len(), 2);
        assert!(
            !grants["credentials"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["node_id"] == node.node_id().unwrap())
        );
        let mut headers = HeaderMap::new();
        headers.insert("authorization", format!("Bearer {token}").parse().unwrap());
        assert!(hub.authenticate(&headers).is_none());
        assert_eq!(
            hub.db
                .lock()
                .unwrap()
                .query_row("SELECT count(*) FROM messages", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(
            hub.delete_node(&node, &json!({"node_id":other.node_id().unwrap()}))
                .await
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn approvals_correlate_backend_collisions_replay_and_resolution() {
        let mut routes = ApprovalRoutes::default();
        let first = routes.register("ascend", &json!(7)).unwrap();
        let second = routes.register("gpuplct", &json!(7)).unwrap();
        let string_id = routes.register("ascend", &json!("7")).unwrap();
        assert_ne!(first, second);
        assert_ne!(first, string_id);
        assert_eq!(routes.register("ascend", &json!(7)), Some(first.clone()));
        assert_eq!(routes.respond(&first).unwrap(), ("ascend".into(), json!(7)));
        assert!(routes.respond(&first).is_err());
        assert!(routes.register("ascend", &json!(7)).is_none());
        assert_eq!(routes.resolve("ascend", &json!(7)), Some(first));
        assert_eq!(
            routes.respond(&second).unwrap(),
            ("gpuplct".into(), json!(7))
        );
        assert_eq!(
            routes.respond(&string_id).unwrap(),
            ("ascend".into(), json!("7"))
        );
    }
}

#[cfg(test)]
mod multi_account_tests {
    use super::*;
    use crate::accounts::Account;

    #[tokio::test]
    async fn accounts_isolate_shared_ids_messages_and_revocation() {
        let root = std::env::temp_dir().join(format!("mesh-accounts-{}", Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let database = root.join("hub.sqlite");
        let mut db = Connection::open(&database).unwrap();
        schema::initialize(&mut db).unwrap();
        let hash = crate::accounts::hash_password("shared test password").unwrap();
        let alice = crate::accounts::create(&db, "alice", &hash, false).unwrap();
        let bob = crate::accounts::create(&db, "bob", &hash, false).unwrap();
        drop(db);
        let node = Uuid::new_v4().to_string();
        let session = Uuid::new_v4().to_string();
        let alice_only = Uuid::new_v4().to_string();
        let credential = |account: &Account, digest: String| Credential {
            account_id: account.id.clone(),
            token_sha256: digest,
            role: "node".into(),
            node_id: Some(node.clone()),
            name: "shared-node".into(),
            operations: None,
            can_enroll_nodes: false,
        };
        let hub = Hub::open(
            database,
            Credentials {
                credentials: vec![
                    credential(&alice, "a".repeat(64)),
                    credential(&bob, "b".repeat(64)),
                ],
            },
        )
        .unwrap();
        let a = Actor {
            credential: credential(&alice, "a".repeat(64)),
            generation: Some(1),
            controller: None,
        };
        let b = Actor {
            credential: credential(&bob, "b".repeat(64)),
            generation: Some(1),
            controller: None,
        };
        let mut receivers = Vec::new();
        for (actor, digest) in [(&a, "a"), (&b, "b")] {
            let (tx, rx) = mpsc::channel(8);
            let (revoke, _) = watch::channel(false);
            receivers.push(rx);
            hub.nodes.write().await.insert(
                (actor.credential.account_id.clone(), node.clone()),
                NodeConnection {
                    generation: 1,
                    tx,
                    revoke,
                },
            );
            hub.upsert_agent(actor, &json!({"agent":{"session_id":session,"name":format!("agent-{digest}"),"cwd":"/work","task_status":"idle"}})).unwrap();
        }
        hub.upsert_agent(&a, &json!({"agent":{"session_id":alice_only,"name":"alice-only","cwd":"/work","task_status":"idle"}})).unwrap();
        for (actor, content) in [(&a, "alice-private"), (&b, "bob-private")] {
            hub.send_message(actor, &json!({"session_id":session,"recipient_session_id":session,"message_id":"shared-message","content":content,"delivery_mode":"notify"})).unwrap();
            let inbox = hub.inbox(actor, &json!({"session_id":session})).unwrap();
            assert_eq!(inbox[0]["message"]["content"], content);
            hub.ack(
                actor,
                &json!({"session_id":session,"message_id":"shared-message","stage":"processed"}),
            )
            .unwrap();
        }
        assert_eq!(
            hub.resolve_agent(&alice.id, &session).unwrap()["name"],
            "agent-a"
        );
        assert_eq!(
            hub.resolve_agent(&bob.id, &session).unwrap()["name"],
            "agent-b"
        );
        assert!(hub.resolve_agent(&bob.id, &alice_only).is_err());
        assert!(hub.send_message(&b, &json!({"session_id":session,"recipient_session_id":alice_only,"content":"must-not-cross"})).is_err());
        assert_eq!(
            hub.nodes_value(&alice.id)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(hub.agents_value(&bob.id).unwrap().len(), 1);
        let alice_revoked = hub.account_revocation(&alice.id);
        let bob_revoked = hub.account_revocation(&bob.id);
        crate::accounts::set_disabled(&hub.db.lock().unwrap(), &alice.id, true).unwrap();
        hub.revoke_account_connections(&alice.id, true);
        assert!(*alice_revoked.borrow());
        assert!(!*bob_revoked.borrow());
        assert!(hub.valid_generation(&a).await.is_err());
        assert!(hub.valid_generation(&b).await.is_ok());
        crate::accounts::set_disabled(&hub.db.lock().unwrap(), &alice.id, false).unwrap();
        hub.revoke_account_connections(&alice.id, false);
        assert!(hub.valid_generation(&a).await.is_ok());
        drop(receivers);
        drop(hub);
        std::fs::remove_dir_all(root).unwrap();
    }
}
