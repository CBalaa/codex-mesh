use crate::appserver::AppServer;
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{RwLock, mpsc, oneshot};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use uuid::Uuid;

#[derive(Clone, Deserialize)]
pub struct NodeConfig {
    pub node_id: String,
    pub node_name: String,
    pub hub_url: String,
    pub token_file: PathBuf,
    pub state_dir: PathBuf,
    #[serde(default = "default_codex")]
    pub codex: String,
    /// Attach to the same native runtime as existing clients; never duplicate it.
    #[serde(default)]
    pub app_server_endpoint: Option<String>,
    #[serde(default)]
    pub app_server_token_file: Option<PathBuf>,
    #[serde(default)]
    pub enable_existing_session_tools: bool,
    /// Explicit compatibility opt-in: labelled external text uses native user input.
    #[serde(default)]
    pub stock_message_input: bool,
    /// Private same-user MCP ingress, never an operator-token HTTP endpoint.
    #[serde(default)]
    pub local_mcp_socket: Option<PathBuf>,
    /// Explicit directory containing only operator-published small artifacts.
    #[serde(default)]
    pub artifact_export_dir: Option<PathBuf>,
    #[serde(default = "default_max_agents")]
    pub max_agents: usize,
    #[serde(default)]
    pub auto_wake: bool,
    #[serde(default = "default_max_wakes")]
    pub max_auto_wakes: usize,
    #[serde(default)]
    pub capability_tags: Vec<String>,
    #[serde(default = "default_max_turns")]
    pub max_concurrent_turns: usize,
}

fn default_codex() -> String {
    "codex".into()
}

const MESH_WAKE_POLICY: &str = include_str!("../../../docs/MESH_POLICY.md");

fn append_mesh_policy(params: &mut Value) {
    let prior = params["developerInstructions"].as_str().unwrap_or("");
    params["developerInstructions"] = json!(format!("{prior}\n\n{}", MESH_WAKE_POLICY.trim()));
}
fn default_max_agents() -> usize {
    16
}
fn default_max_wakes() -> usize {
    4
}
fn default_max_turns() -> usize {
    4
}

pub fn validate_private_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(path)?;
        ensure!(
            meta.is_file() && meta.permissions().mode() & 0o077 == 0,
            "credential file must be regular and private (0600): {}",
            path.display()
        );
    }
    Ok(())
}

pub fn validate_url(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url)?;
    ensure!(
        parsed.username().is_empty() && parsed.password().is_none(),
        "credentials in URLs are forbidden"
    );
    let host = parsed.host_str().context("URL lacks host")?;
    let loopback = host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1";
    ensure!(
        matches!(parsed.scheme(), "https" | "wss")
            || (loopback && matches!(parsed.scheme(), "http" | "ws")),
        "unencrypted connections are restricted to loopback SSH tunnels"
    );
    Ok(())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn task_status(status: &Value) -> &'static str {
    match status["type"].as_str() {
        Some("active")
            if status["activeFlags"]
                .as_array()
                .is_some_and(|flags| flags.iter().any(|flag| flag == "waitingOnApproval")) =>
        {
            "waiting_for_approval"
        }
        Some("active")
            if status["activeFlags"]
                .as_array()
                .is_some_and(|flags| flags.iter().any(|flag| flag == "waitingOnUserInput")) =>
        {
            "waiting_for_input"
        }
        Some("active") => "working",
        Some("idle") => "idle",
        Some("notLoaded") => "inactive",
        Some("systemError") => "error",
        _ => "unknown",
    }
}

fn allowed_path(roots: &[PathBuf], input: &str, directory: bool) -> Result<PathBuf> {
    let path = Path::new(input);
    ensure!(path.is_absolute(), "path must be absolute");
    let canonical = std::fs::canonicalize(path).context("path must exist")?;
    ensure!(
        !directory || canonical.is_dir(),
        "working directory is not a directory"
    );
    ensure!(
        roots.iter().any(
            |root| std::fs::canonicalize(root).is_ok_and(|current| current == *root)
                && canonical.starts_with(root)
        ),
        "path outside explicitly joined session projects; join a native session in that project first"
    );
    Ok(canonical)
}

/// Apply the same destination policy to starts, resumes, forks, settings and turns.
fn validate_native_params(project_roots: &[PathBuf], method: &str, p: &mut Value) -> Result<()> {
    if let Some(sandbox) = p.get("sandbox").filter(|v| !v.is_null()) {
        ensure!(
            matches!(sandbox.as_str(), Some("read-only" | "workspace-write")),
            "unrestricted sandbox is unavailable through Mesh"
        );
    }
    if let Some(policy) = p.get_mut("sandboxPolicy").filter(|v| !v.is_null()) {
        ensure!(
            matches!(policy["type"].as_str(), Some("readOnly" | "workspaceWrite")),
            "unrestricted sandbox policy is unavailable through Mesh"
        );
        ensure!(
            policy["networkAccess"].is_null() || policy["networkAccess"] == false,
            "network permission overrides are unavailable through Mesh"
        );
        if let Some(roots) = policy.get_mut("writableRoots").filter(|v| !v.is_null()) {
            for root in roots
                .as_array_mut()
                .context("writableRoots must be an array")?
            {
                *root = json!(allowed_path(
                    project_roots,
                    root.as_str().context("writable root must be a string")?,
                    true
                )?);
            }
        }
    }
    ensure!(
        p["permissions"].is_null(),
        "named permission overrides are unavailable through Mesh"
    );
    if let Some(reviewer) = p.get("approvalsReviewer").filter(|v| !v.is_null()) {
        ensure!(
            reviewer == "user",
            "approval reviewer overrides are unavailable through Mesh"
        );
    }
    if let Some(policy) = p.get("approvalPolicy").filter(|v| !v.is_null()) {
        ensure!(
            matches!(policy.as_str(), Some("on-request" | "untrusted" | "never")),
            "unsupported approval policy override"
        );
    }
    if let Some(overrides) = p.get("config").filter(|v| !v.is_null()) {
        for key in overrides
            .as_object()
            .context("config must be an object")?
            .keys()
        {
            ensure!(
                matches!(key.as_str(), "model_reasoning_effort" | "model_verbosity"),
                "configuration override is unavailable through Mesh: {key}"
            );
        }
    }
    if let Some(cwd) = p.get_mut("cwd").filter(|v| !v.is_null()) {
        *cwd = json!(allowed_path(
            project_roots,
            cwd.as_str().context("cwd must be a string")?,
            true
        )?);
    }
    if let Some(roots) = p.get_mut("runtimeWorkspaceRoots").filter(|v| !v.is_null()) {
        for root in roots
            .as_array_mut()
            .context("runtimeWorkspaceRoots must be an array")?
        {
            *root = json!(allowed_path(
                project_roots,
                root.as_str().context("workspace root must be a string")?,
                true
            )?);
        }
    }
    ensure!(
        p["environments"].is_null() || p["environments"] == json!([]),
        "alternate execution environments are unavailable through Mesh"
    );
    if method.starts_with("thread/") {
        ensure!(
            p["path"].is_null() && p["history"].is_null(),
            "resume by native ID only; history/path overrides are unavailable"
        );
    }
    if method.starts_with("fs/") {
        ensure!(
            matches!(
                method,
                "fs/readFile" | "fs/readDirectory" | "fs/getMetadata"
            ),
            "native filesystem mutations/watch are unavailable through Mesh"
        );
        let path = p["path"]
            .as_str()
            .context("filesystem request requires path")?;
        p["path"] = json!(allowed_path(project_roots, path, false)?);
    }
    Ok(())
}

#[derive(Clone)]
struct Peer {
    tx: mpsc::Sender<Value>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>,
}

struct PeerCallGuard {
    peer: Peer,
    id: String,
}
impl Drop for PeerCallGuard {
    fn drop(&mut self) {
        self.peer.pending.lock().unwrap().remove(&self.id);
    }
}
struct PeerConnectionGuard(Peer);
impl Drop for PeerConnectionGuard {
    fn drop(&mut self) {
        self.0.pending.lock().unwrap().clear();
    }
}

impl Peer {
    async fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.tx
            .send(json!({"method":method,"params":params}))
            .await
            .context("Hub connection closed")
    }
    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.pending.lock().unwrap();
            ensure!(pending.len() < 256, "too many pending Hub requests");
            pending.insert(id.clone(), tx);
        }
        let _registration = PeerCallGuard {
            peer: self.clone(),
            id: id.clone(),
        };
        if self
            .tx
            .send(json!({"id":id,"method":method,"params":params}))
            .await
            .is_err()
        {
            self.pending.lock().unwrap().remove(&id);
            bail!("Hub connection closed");
        }
        let result = tokio::time::timeout(Duration::from_secs(60), rx).await;
        self.pending.lock().unwrap().remove(&id);
        let reply = result
            .context("Hub request timed out")?
            .context("Hub disconnected")?;
        if let Some(err) = reply.get("error") {
            bail!("Hub rejected {method}: {err}");
        }
        Ok(reply.get("result").cloned().unwrap_or(Value::Null))
    }
}

struct Node {
    config: NodeConfig,
    app: Arc<AppServer>,
    db: Mutex<Connection>,
    peer: RwLock<Option<Peer>>,
    busy: tokio::sync::Mutex<HashSet<String>>,
    approvals: tokio::sync::Mutex<HashMap<String, Value>>,
    mutation: tokio::sync::Mutex<()>,
    thread_gates: tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    wake_signal: tokio::sync::Notify,
    hub_clock: Mutex<(i64, std::time::Instant)>,
    capabilities: Value,
    turn_admission: tokio::sync::Mutex<()>,
}

pub mod membership;
mod projects;
mod stock;

impl Node {
    async fn admit_turn(&self, id: &str) -> Result<()> {
        let busy = self.busy.lock().await;
        ensure!(
            busy.contains(id) || busy.len() < self.config.max_concurrent_turns,
            "Node concurrent model-turn capacity reached; request must wait"
        );
        Ok(())
    }
    fn mark_mesh_policy(&self, id: &str) -> Result<()> {
        let db = self.db.lock().unwrap();
        let stored: String = db.query_row(
            "SELECT agent FROM sessions WHERE session_id=?1",
            [id],
            |r| r.get(0),
        )?;
        let mut agent: Value = serde_json::from_str(&stored)?;
        agent["mesh_policy_version"] = json!(1);
        db.execute(
            "UPDATE sessions SET agent=?2 WHERE session_id=?1",
            params![id, agent.to_string()],
        )?;
        Ok(())
    }
    fn peer_output_supported(&self) -> bool {
        self.app.initialization()["meshCapabilities"]
            .as_array()
            .is_some_and(|caps| caps.iter().any(|cap| cap == "tool_output_call_id"))
    }

    fn hub_now(&self) -> i64 {
        let (epoch, instant) = *self.hub_clock.lock().unwrap();
        epoch.saturating_add(instant.elapsed().as_secs() as i64)
    }

    fn synchronize_hub_clock(&self, response: &Value) {
        if let Some(time) = response["time"].as_i64() {
            *self.hub_clock.lock().unwrap() = (time, std::time::Instant::now());
        }
    }

    async fn thread_gate(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.thread_gates
            .lock()
            .await
            .entry(id.to_owned())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    async fn pending_approval(&self, id: &str) -> bool {
        self.approvals
            .lock()
            .await
            .values()
            .any(|request| request["params"]["threadId"] == id)
    }

    async fn replay_approvals(&self, thread: Option<&str>) -> Result<()> {
        let pending: Vec<_> = self
            .approvals
            .lock()
            .await
            .values()
            .filter(|request| thread.is_none_or(|id| request["params"]["threadId"] == id))
            .cloned()
            .collect();
        for event in pending {
            self.notify("mesh.node_event", json!({"event":event}))
                .await?;
        }
        Ok(())
    }

    async fn update_task(&self, id: &str, status: &str, response: Option<&Value>) -> Result<()> {
        let agent = {
            let db = self.db.lock().unwrap();
            let stored: Option<(String, bool)> = db
                .query_row(
                    "SELECT agent,joined FROM sessions WHERE session_id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((stored, joined)) = stored else {
                return Ok(());
            };
            let mut agent: Value = serde_json::from_str(&stored)?;
            agent["task_status"] = json!(status);
            agent["updated_at"] = json!(now());
            if let Some(response) = response {
                for (native, mesh) in [
                    ("model", "model"),
                    ("effort", "reasoning_effort"),
                    ("reasoningEffort", "reasoning_effort"),
                ] {
                    if let Some(value) = response.get(native).filter(|v| !v.is_null()) {
                        agent[mesh] = value.clone();
                    }
                }
                if response["thread"].is_object() {
                    agent["native_thread"] = response["thread"].clone();
                    agent["native_thread"]["turns"] = json!([]);
                }
            }
            if agent["native_thread"].is_object() {
                agent["native_thread"]["status"] = match status {
                    "working" => json!({"type":"active","activeFlags":[]}),
                    "waiting_for_approval" => {
                        json!({"type":"active","activeFlags":["waitingOnApproval"]})
                    }
                    "waiting_for_input" => {
                        json!({"type":"active","activeFlags":["waitingOnUserInput"]})
                    }
                    "inactive" => json!({"type":"notLoaded"}),
                    "error" => json!({"type":"systemError"}),
                    _ => json!({"type":"idle"}),
                };
            }
            db.execute(
                "UPDATE sessions SET agent=?2 WHERE session_id=?1",
                params![id, agent.to_string()],
            )?;
            joined.then_some(agent)
        };
        if let Some(agent) = agent {
            self.notify(
                "mesh.upsert_agent",
                json!({"agent":agent,"state_only":true}),
            )
            .await?;
        }
        Ok(())
    }
    async fn notify(&self, method: &str, params: Value) -> Result<()> {
        let peer = self.peer.read().await.clone().context("Mesh Hub offline")?;
        peer.notify(method, params).await
    }
    async fn hub(&self, method: &str, params: Value) -> Result<Value> {
        let peer = self
            .peer
            .read()
            .await
            .clone()
            .context("Mesh Hub offline; local Codex remains available")?;
        peer.call(method, params).await
    }

    fn owned(&self, id: &str) -> Result<bool> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .query_row("SELECT 1 FROM sessions WHERE session_id=?1", [id], |_| {
                Ok(true)
            })
            .optional()?
            .unwrap_or(false))
    }

    async fn require_loaded_thread(&self, id: &str) -> Result<()> {
        ensure!(
            self.config.app_server_endpoint.is_some(),
            "foreign session ownership unknown; attach Node to the existing shared App Server first"
        );
        let loaded = self.app.call("thread/loaded/list", json!({})).await?;
        ensure!(
            loaded["data"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|value| value == id)),
            "session is not loaded by the attached App Server; foreign saved sessions require an explicit native restore in that server, never a blind second controller"
        );
        Ok(())
    }

    fn joined(&self, id: &str) -> Result<bool> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .query_row(
                "SELECT joined FROM sessions WHERE session_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    fn visible(&self, id: &str) -> bool {
        self.db
            .lock()
            .unwrap()
            .query_row(
                "SELECT agent FROM sessions WHERE session_id=?1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .is_some_and(|agent| {
                matches!(
                    agent["membership_status"].as_str(),
                    Some("joined" | "archived")
                )
            })
    }

    async fn archive_membership(&self, id: &str, archived: bool) -> Result<()> {
        let agent = {
            let db = self.db.lock().unwrap();
            let stored: Option<String> = db
                .query_row(
                    "SELECT agent FROM sessions WHERE session_id=?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(stored) = stored else {
                return Ok(());
            };
            let mut agent: Value = serde_json::from_str(&stored)?;
            if !matches!(
                agent["membership_status"].as_str(),
                Some("joined" | "archived")
            ) {
                return Ok(());
            }
            agent["membership_status"] = json!(if archived { "archived" } else { "joined" });
            agent["native_archived"] = json!(archived);
            agent["updated_at"] = json!(now());
            db.execute(
                "UPDATE sessions SET joined=?2,agent=?3 WHERE session_id=?1",
                params![id, !archived, agent.to_string()],
            )?;
            agent
        };
        if !archived {
            self.restore_projects().await?;
        }
        self.publish(agent).await?;
        Ok(())
    }

    fn remember(&self, thread: &Value, response: &Value, joined: bool) -> Result<Value> {
        let id = thread["id"]
            .as_str()
            .context("native thread response has no ID")?;
        let home = std::env::var("HOME").unwrap_or_default();
        let current = self
            .db
            .lock()
            .unwrap()
            .query_row(
                "SELECT agent FROM sessions WHERE session_id=?1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let mut agent = current
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or(json!({
                "session_id":id,"node_id":self.config.node_id,"node_name":self.config.node_name,
                "hostname":std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim(),
                "home_dir":home,"membership_status":"joined","connection_status":"online",
                "task_status":"idle","created_at":now(),"capability_tags":[],"version":0
            }));
        for (dst, src) in [("name", "name"), ("cwd", "cwd")] {
            if !thread[src].is_null() {
                agent[dst] = thread[src].clone();
            }
        }
        if agent["name"].is_null() {
            agent["name"] = json!("");
        }
        if let Some(model) = response.get("model").filter(|v| !v.is_null()) {
            agent["model"] = model.clone();
        } else if !thread["model"].is_null() {
            agent["model"] = thread["model"].clone();
        }
        if let Some(effort) = response.get("reasoningEffort").filter(|v| !v.is_null()) {
            agent["reasoning_effort"] = effort.clone();
        }
        if let Some(effort) = response.get("effort").filter(|v| !v.is_null()) {
            agent["reasoning_effort"] = effort.clone();
        } else if !thread["reasoningEffort"].is_null() {
            agent["reasoning_effort"] = thread["reasoningEffort"].clone();
        }
        if let Some(created) = thread["createdAt"].as_i64() {
            agent["created_at"] = json!(created);
        }
        agent["native_thread"] = thread.clone();
        // Cache native metadata for offline/global lists, never hydrated history.
        agent["native_thread"]["turns"] = json!([]);
        agent["task_status"] = json!(task_status(&thread["status"]));
        agent["updated_at"] = json!(now());
        agent["last_seen_at"] = json!(now());
        if joined {
            agent["membership_status"] = json!("joined");
        } else if !matches!(
            agent["membership_status"].as_str(),
            Some("left" | "archived")
        ) {
            agent["membership_status"] = json!("inactive");
        }
        self.db.lock().unwrap().execute("INSERT INTO sessions(session_id,agent,joined) VALUES(?1,?2,?3) ON CONFLICT(session_id) DO UPDATE SET agent=excluded.agent, joined=excluded.joined", params![id, agent.to_string(), joined])?;
        Ok(agent)
    }

    fn agents(&self) -> Result<Vec<Value>> {
        let db = self.db.lock().unwrap();
        let mut q = db.prepare("SELECT agent FROM sessions WHERE joined=1 OR json_extract(agent,'$.membership_status') IN ('archived','left')")?;
        let values = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        values
            .iter()
            .map(|v| Ok(serde_json::from_str(v)?))
            .collect()
    }

    async fn publish(&self, agent: Value) -> Result<Value> {
        self.hub("mesh.upsert_agent", json!({"agent":agent})).await
    }

    fn directory(&self, input: &str) -> Result<PathBuf> {
        allowed_path(&projects::roots(&self.db.lock().unwrap())?, input, true)
    }

    fn grant_project(&self, id: &str, cwd: &str) -> Result<()> {
        projects::grant(&self.db.lock().unwrap(), id, cwd)
    }

    async fn restore_projects(&self) -> Result<()> {
        let missing = projects::missing(&self.db.lock().unwrap())?;
        for id in missing {
            let result = async {
                let read = self
                    .app
                    .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                    .await?;
                ensure!(read["thread"]["id"] == id, "native thread identity changed");
                self.grant_project(
                    &id,
                    read["thread"]["cwd"]
                        .as_str()
                        .context("native session cwd missing")?,
                )
            }
            .await;
            if let Err(error) = result {
                tracing::warn!(session_id=%id,%error,"joined project scope unavailable; explicit rejoin required");
            }
        }
        Ok(())
    }

    async fn list_known_threads(&self, p: &Value) -> Result<Value> {
        let known: Vec<(String, Value)> = {
            let db = self.db.lock().unwrap();
            let mut q = db.prepare("SELECT session_id,agent FROM sessions")?;
            q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .into_iter()
                .map(|(id, agent)| (id, serde_json::from_str(&agent).unwrap_or(Value::Null)))
                .collect()
        };
        let mut threads = Vec::new();
        for (id, agent) in known {
            if let Some(ids) = p["includedThreadIds"].as_array()
                && !ids.iter().any(|v| v == &id)
            {
                continue;
            }
            if p["excludedThreadIds"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|v| v == &id))
            {
                continue;
            }
            let archived = agent["membership_status"] == "archived";
            if archived != p["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            let read = self
                .app
                .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                .await;
            let thread = read
                .map(|r| r["thread"].clone())
                .unwrap_or_else(|_| agent["native_thread"].clone());
            if !thread.is_object() {
                continue;
            }
            if !crate::native_thread::matches(&thread, p) {
                continue;
            }
            if let Some(query) = p["searchTerm"].as_str() {
                let haystack = format!(
                    "{} {}",
                    thread["name"].as_str().unwrap_or(""),
                    thread["preview"].as_str().unwrap_or("")
                )
                .to_lowercase();
                if !haystack.contains(&query.to_lowercase()) {
                    continue;
                }
            }
            if let Some(cwd) = p["cwd"].as_str()
                && thread["cwd"] != cwd
            {
                continue;
            }
            threads.push(thread);
        }
        let key = match p["sortKey"].as_str() {
            Some("updated_at" | "recency_at") => "updatedAt",
            _ => "createdAt",
        };
        threads.sort_by_key(|t| t[key].as_i64().unwrap_or(0));
        if p["sortDirection"] != "asc" {
            threads.reverse();
        }
        let offset = match p["cursor"].as_str() {
            Some(cursor) => cursor
                .strip_prefix("mesh-node:")
                .context("invalid Mesh Node cursor")?
                .parse::<usize>()?,
            None => 0,
        };
        let limit = p["limit"].as_u64().unwrap_or(100).clamp(1, 100) as usize;
        let next = (offset.saturating_add(limit) < threads.len())
            .then(|| format!("mesh-node:{}", offset + limit));
        Ok(
            json!({"data":threads.into_iter().skip(offset).take(limit).collect::<Vec<_>>(),"nextCursor":next}),
        )
    }

    async fn native(&self, req: Value, enroll_new: bool) -> Result<Value> {
        if req.get("method").is_none() {
            let id = req.get("id").context("native response missing ID")?.clone();
            let key = id.to_string();
            ensure!(
                self.approvals.lock().await.remove(&key).is_some(),
                "unknown or already answered native approval"
            );
            if let Some(error) = req.get("error") {
                self.app
                    .respond_error(
                        id,
                        error["code"].as_i64().unwrap_or(-32000),
                        error["message"].as_str().unwrap_or("client error"),
                    )
                    .await?;
            } else {
                self.app
                    .respond(id, req.get("result").cloned().unwrap_or(Value::Null))
                    .await?;
            }
            return Ok(Value::Null);
        }
        let method = req["method"]
            .as_str()
            .context("native request missing method")?;
        let mut p = req.get("params").cloned().unwrap_or(json!({}));
        if method == "initialize" {
            return Ok(self.app.initialization());
        }
        if method == "initialized" {
            self.replay_approvals(None).await?;
            return Ok(Value::Null);
        }
        let roots = projects::roots(&self.db.lock().unwrap())?;
        validate_native_params(&roots, method, &mut p)?;
        if method == "thread/list" {
            return self.list_known_threads(&p).await;
        }
        if let Some(id) = p.get("threadId").and_then(Value::as_str) {
            ensure!(
                self.owned(id)?,
                "thread not managed by this Node; explicitly join with verified ownership first"
            );
            if method == "thread/unsubscribe" && self.joined(id)? {
                // The virtual frontend detaches; Node keeps the joined runtime
                // subscribed so closing a TUI cannot tear down its active turn.
                return Ok(json!({"status":"unsubscribed"}));
            }
        }
        if matches!(method, "thread/start" | "thread/fork") {
            let _guard = self.mutation.lock().await;
            let fork_gate = if let Some(id) = p["threadId"].as_str() {
                Some(self.thread_gate(id).await)
            } else {
                None
            };
            let _fork_guard = match &fork_gate {
                Some(gate) => Some(gate.lock().await),
                None => None,
            };
            if let Some(cwd) = p.get("cwd").and_then(Value::as_str) {
                self.directory(cwd)?;
            } else if method == "thread/start" {
                p["cwd"] = json!(roots.first().context(
                    "join a native session on this Node before creating a remote session"
                )?);
            } else if method == "thread/fork" {
                let read = self
                    .app
                    .call(
                        "thread/read",
                        json!({"threadId":p["threadId"],"includeTurns":false}),
                    )
                    .await?;
                self.directory(
                    read["thread"]["cwd"]
                        .as_str()
                        .context("native session cwd missing")?,
                )?;
            }
            ensure!(
                self.db
                    .lock()
                    .unwrap()
                    .query_row("SELECT count(*) FROM sessions", [], |r| r
                        .get::<_, usize>(0))?
                    < self.config.max_agents,
                "Node agent capacity reached"
            );
            ensure!(
                p["sandbox"] != "danger-full-access",
                "unrestricted sandbox is not available through Mesh"
            );
            if method == "thread/start" {
                if p["sandbox"].is_null() {
                    p["sandbox"] = json!("read-only");
                }
                if p["approvalPolicy"].is_null() {
                    p["approvalPolicy"] = json!("on-request");
                }
                p["dynamicTools"] = tools();
                append_mesh_policy(&mut p);
            }
            let result = self.app.call(method, p).await?;
            let cwd = result["thread"]["cwd"]
                .as_str()
                .context("native session cwd missing")?;
            self.directory(cwd)?;
            let agent = self.remember(&result["thread"], &result, enroll_new)?;
            if method == "thread/start" {
                self.mark_mesh_policy(
                    result["thread"]["id"]
                        .as_str()
                        .context("native ID missing")?,
                )?;
            }
            if enroll_new {
                self.grant_project(
                    result["thread"]["id"]
                        .as_str()
                        .context("native ID missing")?,
                    cwd,
                )?;
                self.publish(agent).await?;
            }
            return Ok(result);
        }
        ensure!(
            !matches!(
                method,
                "thread/delete"
                    | "config/value/write"
                    | "config/batchWrite"
                    | "account/logout"
                    | "account/login/start"
            ),
            "high-risk native operation disabled by Mesh"
        );
        let thread_id = p["threadId"].as_str().map(str::to_owned);
        let gate = match thread_id.as_deref() {
            Some(id) => Some(self.thread_gate(id).await),
            None => None,
        };
        let _guard = match &gate {
            Some(gate) => Some(gate.lock().await),
            None => None,
        };
        let configuration = p.clone();
        let _admission = if method == "turn/start" {
            Some(self.turn_admission.lock().await)
        } else {
            None
        };
        if method == "turn/start"
            && let Some(id) = thread_id.as_deref()
        {
            self.admit_turn(id).await?;
        }
        let result = self.app.call(method, p).await?;
        if let Some(id) = thread_id.as_deref() {
            if matches!(method, "thread/archive" | "thread/unarchive") {
                self.archive_membership(id, method == "thread/archive")
                    .await?;
            }
            if matches!(method, "turn/start" | "turn/steer") {
                self.busy.lock().await.insert(id.into());
                let status = if self.pending_approval(id).await {
                    "waiting_for_approval"
                } else {
                    "working"
                };
                let _ = self.update_task(id, status, Some(&configuration)).await;
            }
            if method == "turn/interrupt" {
                let _ = self.update_task(id, "interrupted", None).await;
            }
            if matches!(method, "thread/resume" | "thread/read") {
                let status = task_status(&result["thread"]["status"]);
                let _ = self.update_task(id, status, Some(&result)).await;
                self.replay_approvals(Some(id)).await?;
            }
            if method == "thread/settings/update" {
                let _ = self
                    .update_task(
                        id,
                        if self.busy.lock().await.contains(id) {
                            "working"
                        } else {
                            "idle"
                        },
                        Some(&configuration),
                    )
                    .await;
            }
        }
        Ok(result)
    }

    fn leave_local(&self, id: &str) -> Result<Value> {
        membership::leave(&self.db.lock().unwrap(), id)
    }

    async fn dispatch(&self, method: &str, p: Value) -> Result<Value> {
        match method {
            "node.artifact_get" => {
                let root = self
                    .config
                    .artifact_export_dir
                    .as_ref()
                    .context("artifact exports are disabled on this Node")?;
                crate::artifacts::read(
                    root,
                    p["name"].as_str().context("artifact name is required")?,
                )
            }
            "node.mesh_control" => {
                let id = p["threadId"]
                    .as_str()
                    .context("native Mesh control requires threadId")?;
                ensure!(
                    self.owned(id)?,
                    "native Mesh control must use a Node-owned real thread"
                );
                let operation = p["operation"].as_str().context("Mesh operation missing")?;
                if operation == "mesh_get_diff" {
                    let thread = self
                        .app
                        .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                        .await?;
                    let cwd = self.directory(
                        thread["thread"]["cwd"]
                            .as_str()
                            .context("native cwd unavailable")?,
                    )?;
                    let result = self.app.call("gitDiffToRemote", json!({"cwd":cwd})).await?;
                    return Ok(json!({"result":result}));
                }
                let allowed = [
                    "mesh_join",
                    "mesh_leave",
                    "mesh_whoami",
                    "mesh_list_nodes",
                    "mesh_list_agents",
                    "mesh_get_messages",
                    "mesh_send_message",
                    "mesh_create_agent",
                    "mesh_get_status",
                ];
                ensure!(
                    allowed.contains(&operation),
                    "Mesh operation unavailable to native command"
                );
                let result=Box::pin(self.tool(json!({"threadId":id,"turnId":null,"tool":operation,"arguments":p.get("arguments").cloned().unwrap_or(json!({}))}))).await?;
                Ok(json!({"result":result}))
            }
            "node.native" => {
                self.native(
                    p["request"].clone(),
                    p["enroll_new"].as_bool().unwrap_or(false),
                )
                .await
            }
            "node.join" => {
                let id = p["session_id"].as_str().context("missing session_id")?;
                let _mutation = self.mutation.lock().await;
                if !self.joined(id)? {
                    ensure!(
                        self.agents()?.len() < self.config.max_agents,
                        "Node enrolled-agent capacity reached"
                    );
                }
                if !self.owned(id)? {
                    self.require_loaded_thread(id).await?;
                }
                let result = self
                    .app
                    .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                    .await?;
                projects::directory(
                    result["thread"]["cwd"]
                        .as_str()
                        .context("native session cwd missing")?,
                )?;
                // A loaded resume subscribes this connection to the SAME actor.
                // No overrides, replacement history, or second runtime are used.
                let subscribed = self
                    .app
                    .call("thread/resume", json!({"threadId":id,"excludeTurns":true}))
                    .await?;
                ensure!(
                    subscribed["thread"]["id"] == id,
                    "native thread identity changed"
                );
                self.remember(&subscribed["thread"], &subscribed, true)?;
                self.grant_project(
                    id,
                    subscribed["thread"]["cwd"]
                        .as_str()
                        .context("native session cwd missing")?,
                )?;
                if self.app.initialization()["meshCapabilities"]
                    .as_array()
                    .is_some_and(|caps| caps.iter().any(|cap| cap == "existing_session_mesh_tools"))
                {
                    self.app
                        .call("thread/mesh/join", json!({"threadId":id}))
                        .await?;
                    self.mark_mesh_policy(id)?;
                    let db = self.db.lock().unwrap();
                    let stored: String = db.query_row(
                        "SELECT agent FROM sessions WHERE session_id=?1",
                        [id],
                        |r| r.get(0),
                    )?;
                    let mut agent: Value = serde_json::from_str(&stored)?;
                    agent["mesh_tools_namespace"] = json!("mesh");
                    db.execute(
                        "UPDATE sessions SET agent=?2 WHERE session_id=?1",
                        params![id, agent.to_string()],
                    )?;
                }
                let mut agent: Value = serde_json::from_str(&self.db.lock().unwrap().query_row(
                    "SELECT agent FROM sessions WHERE session_id=?1",
                    [id],
                    |r| r.get::<_, String>(0),
                )?)?;
                if self.config.stock_message_input {
                    agent["stock_message_input"] = json!(true);
                    self.db.lock().unwrap().execute(
                        "UPDATE sessions SET agent=?2 WHERE session_id=?1",
                        params![id, agent.to_string()],
                    )?;
                }
                self.publish(agent.clone()).await?;
                Ok(json!({"session_id":id,"agent":agent}))
            }
            "node.leave" => {
                let id = p["session_id"].as_str().context("missing session_id")?;
                self.leave_local(id)
            }
            "node.create" => self.create(p).await,
            "node.rename" => {
                let _guard = self.mutation.lock().await;
                let id = p
                    .get("target_session_id")
                    .or_else(|| p.get("session_id"))
                    .and_then(Value::as_str)
                    .context("missing target_session_id")?;
                ensure!(self.owned(id)?, "unknown native thread");
                let gate = self.thread_gate(id).await;
                let _thread_guard = gate.lock().await;
                let name = p["name"].as_str().context("missing name")?;
                ensure!(!name.is_empty() && name.len() <= 256, "invalid name");
                let before = self
                    .app
                    .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                    .await?;
                if let Some(expected) = p["expected_name"].as_str() {
                    ensure!(
                        before["thread"]["name"].as_str().unwrap_or("") == expected,
                        "native name changed concurrently; rename rejected"
                    );
                }
                self.app
                    .call("thread/name/set", json!({"threadId":id,"name":name}))
                    .await?;
                let result = self
                    .app
                    .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                    .await?;
                let agent = self.remember(&result["thread"], &result, self.joined(id)?)?;
                self.publish(agent.clone()).await?;
                Ok(json!({"session_id":id,"agent":agent}))
            }
            "node.deliver" => {
                self.deliver(p["message"].clone(), p["sequence"].as_i64().unwrap_or(0))
                    .await
            }
            _ => bail!("unknown Node method {method}"),
        }
    }

    async fn create(&self, p: Value) -> Result<Value> {
        let _guard = self.mutation.lock().await;
        let key = p["request_id"]
            .as_str()
            .context("remote create requires request_id")?;
        let prior: Option<(String, Option<String>)> = self
            .db
            .lock()
            .unwrap()
            .query_row(
                "SELECT status,result FROM creates WHERE request_id=?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((status, result)) = prior {
            ensure!(
                status == "done",
                "create outcome is uncertain; inspect original request before retrying"
            );
            return Ok(serde_json::from_str(
                &result.context("missing create result")?,
            )?);
        }
        if p["initial_task"]
            .as_str()
            .is_some_and(|task| !task.is_empty())
        {
            ensure!(
                self.peer_output_supported(),
                "initial peer task requires a native backend advertising tool_output_call_id; no session created"
            );
        }
        let cwd = self.directory(p["cwd"].as_str().context("missing cwd")?)?;
        ensure!(
            self.db
                .lock()
                .unwrap()
                .query_row("SELECT count(*) FROM sessions", [], |r| r
                    .get::<_, usize>(0))?
                < self.config.max_agents,
            "Node session capacity reached"
        );
        self.db.lock().unwrap().execute(
            "INSERT INTO creates(request_id,status) VALUES(?1,'creating')",
            [key],
        )?;
        let mut args = json!({"cwd":cwd,"sandbox":"read-only","approvalPolicy":"on-request","dynamicTools":tools(),"developerInstructions":MESH_WAKE_POLICY.trim()});
        if let Some(model) = p.get("model").filter(|v| !v.is_null()) {
            args["model"] = model.clone();
        }
        if let Some(effort) = p.get("reasoning_effort").filter(|v| !v.is_null()) {
            args["config"] = json!({"model_reasoning_effort":effort});
        }
        let result = self.app.call("thread/start", args).await?;
        self.directory(
            result["thread"]["cwd"]
                .as_str()
                .context("native session cwd missing")?,
        )?;
        let id = result["thread"]["id"]
            .as_str()
            .context("missing native ID")?;
        let gate = self.thread_gate(id).await;
        let _thread_guard = gate.lock().await;
        self.remember(&result["thread"], &result, true)?;
        self.grant_project(
            id,
            result["thread"]["cwd"]
                .as_str()
                .context("native session cwd missing")?,
        )?;
        self.mark_mesh_policy(id)?;
        self.db.lock().unwrap().execute(
            "UPDATE creates SET session_id=?2 WHERE request_id=?1",
            params![key, id],
        )?;
        if let Some(name) = p["name"].as_str() {
            self.app
                .call("thread/name/set", json!({"threadId":id,"name":name}))
                .await?;
        }
        let read = self
            .app
            .call("thread/read", json!({"threadId":id,"includeTurns":false}))
            .await?;
        let mut agent = self.remember(&read["thread"], &result, true)?;
        agent["created_by"] = p.get("created_by").cloned().unwrap_or(Value::Null);
        self.db.lock().unwrap().execute(
            "UPDATE sessions SET agent=?2 WHERE session_id=?1",
            params![id, agent.to_string()],
        )?;
        self.publish(agent.clone()).await?;
        let out = json!({"session_id":id,"agent":agent});
        self.db.lock().unwrap().execute(
            "UPDATE creates SET status='done',result=?2 WHERE request_id=?1",
            params![key, out.to_string()],
        )?;
        if let Some(task) = p
            .get("initial_task")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            let sender = p
                .get("created_by")
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(json!("operator"));
            ensure!(
                self.prepare_idle(id).await?,
                "newly created Agent is unexpectedly busy; initial task not injected"
            );
            self.message_turn_locked(id, json!({"message_id":format!("create:{key}"),"sender_session_id":sender,"recipient_session_id":id,"content":task,"message_type":"request","source":"mesh_remote_create"})).await?;
        }
        Ok(out)
    }

    /// Caller holds the per-thread gate. A native read is authoritative; a busy
    /// App Server must never receive a peer turn/start, which would steer it.
    async fn prepare_idle(&self, id: &str) -> Result<bool> {
        if self.pending_approval(id).await {
            return Ok(false);
        }
        let read = self
            .app
            .call("thread/read", json!({"threadId":id,"includeTurns":false}))
            .await?;
        if !matches!(
            read["thread"]["status"]["type"].as_str(),
            Some("idle" | "notLoaded")
        ) {
            return Ok(false);
        }
        let resumed = self
            .app
            .call("thread/resume", json!({"threadId":id}))
            .await?;
        if resumed["thread"]["status"]["type"] != "idle" || self.pending_approval(id).await {
            return Ok(false);
        }
        self.busy.lock().await.remove(id);
        let _ = self.update_task(id, "idle", Some(&resumed)).await;
        Ok(true)
    }

    async fn message_turn_locked(&self, id: &str, message: Value) -> Result<Value> {
        use sha2::{Digest, Sha256};
        ensure!(
            self.peer_output_supported(),
            "native backend does not support correlated peer tool output; message stays queued"
        );
        let _admission = self.turn_admission.lock().await;
        self.admit_turn(id).await?;
        if let Some(message_id) = message["message_id"].as_str() {
            // A definite capacity rejection leaves the inbox queued. Once
            // injection starts, journal before either native mutation.
            self.db.lock().unwrap().execute("UPDATE deliveries SET status='dispatching',wake_counted=1 WHERE message_id=?1 AND status='received'",[message_id])?;
        }
        let call_id = format!(
            "mesh_{:x}",
            Sha256::digest(format!("{id}:{}", message["message_id"]))
        );
        self.app.call("thread/inject_items",json!({"threadId":id,"items":[{
            "type":"function_call","call_id":call_id,"name":"mesh_get_messages","arguments":"{}"
        }]})).await?;
        let output = json!({"source":"Mesh Node host inbox receipt","host_injected":true,"messages":[{"message":message,"stage":"node_received"}]});
        let result=self.app.call("turn/start",json!({"threadId":id,"input":[],"turnTrigger":"mesh_request",
            "toolOutput":{"callId":call_id,"name":"mesh_get_messages","output":output.to_string(),"retain":false}})).await?;
        self.busy.lock().await.insert(id.into());
        let _ = self.update_task(id, "working", None).await;
        Ok(result)
    }

    fn journal_delivery(&self, mut message: Value, sequence: i64) -> Result<(usize, bool)> {
        let sequence = message["sequence"].as_i64().unwrap_or(sequence);
        if let Some(object) = message.as_object_mut() {
            object.remove("sequence");
        }
        let id = message["message_id"]
            .as_str()
            .context("missing message_id")?;
        let recipient = message["recipient_session_id"]
            .as_str()
            .context("missing recipient")?;
        ensure!(
            self.joined(recipient)?,
            "recipient is not a joined local session"
        );
        let (inserted, processed) = {
            let db = self.db.lock().unwrap();
            let inserted=db.execute("INSERT OR IGNORE INTO deliveries(message_id,session_id,message,status,sequence) VALUES(?1,?2,?3,'received',?4)",params![id,recipient,message.to_string(),sequence])?;
            let (stored, state): (String, String) = db.query_row(
                "SELECT message,status FROM deliveries WHERE message_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            ensure!(
                serde_json::from_str::<Value>(&stored)? == message,
                "duplicate message ID changed content"
            );
            (inserted, state == "processed")
        };
        Ok((inserted, processed))
    }

    async fn deliver(&self, message: Value, sequence: i64) -> Result<Value> {
        let (inserted, processed) = self.journal_delivery(message.clone(), sequence)?;
        let id = message["message_id"]
            .as_str()
            .context("missing message_id")?;
        let recipient = message["recipient_session_id"]
            .as_str()
            .context("missing recipient")?;
        self.hub("mesh.ack_message",json!({"session_id":recipient,"message_id":id,"stage":if processed{"processed"}else{"node_received"}})).await?;
        self.wake_signal.notify_one();
        Ok(json!({"received":true,"duplicate":inserted==0}))
    }

    fn consumed_inbox(&self, session: &str, turn: &str, inbox: &Value) -> Result<()> {
        let Some(messages) = inbox.as_array().or_else(|| inbox["messages"].as_array()) else {
            return Ok(());
        };
        let mut db = self.db.lock().unwrap();
        let tx = db.transaction()?;
        for entry in messages {
            let message = entry.get("message").unwrap_or(entry);
            let Some(id) = message["message_id"].as_str() else {
                continue;
            };
            ensure!(
                message["recipient_session_id"] == session,
                "inbox recipient mismatch"
            );
            tx.execute("INSERT OR IGNORE INTO deliveries(message_id,session_id,message,status,sequence) VALUES(?1,?2,?3,'received',?4)",params![id,session,message.to_string(),entry["sequence"].as_i64().unwrap_or(0)])?;
            tx.execute("INSERT OR IGNORE INTO consumptions(session_id,turn_id,message_id) VALUES(?1,?2,?3)",params![session,turn,id])?;
        }
        tx.commit()?;
        Ok(())
    }

    async fn finish_turn(&self, session: &str, turn: &str, status: &str) -> Result<()> {
        let gate = self.thread_gate(session).await;
        let _guard = gate.lock().await;
        self.busy.lock().await.remove(session);
        self.approvals.lock().await.retain(|_, request| {
            request["params"]["threadId"] != session || request["params"]["turnId"] != turn
        });
        let state = match status {
            "completed" => "processed",
            "interrupted" => "interrupted",
            _ => "failed",
        };
        {
            let db = self.db.lock().unwrap();
            db.execute("UPDATE deliveries SET status=?3 WHERE session_id=?1 AND turn_id=?2 AND status IN ('dispatching','started')",params![session,turn,state])?;
            if status == "completed" {
                db.execute("UPDATE deliveries SET status='processed' WHERE session_id=?1 AND message_id IN (SELECT message_id FROM consumptions WHERE session_id=?1 AND turn_id=?2)",params![session,turn])?;
            }
            let stored: Option<String> = db
                .query_row(
                    "SELECT agent FROM sessions WHERE session_id=?1",
                    [session],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(stored) = stored {
                let mut agent: Value = serde_json::from_str(&stored)?;
                agent["last_turn_status"] = json!(status);
                db.execute(
                    "UPDATE sessions SET agent=?2 WHERE session_id=?1",
                    params![session, agent.to_string()],
                )?;
            }
        }
        let _ = self
            .update_task(
                session,
                match status {
                    "completed" => "idle",
                    "interrupted" => "interrupted",
                    _ => "error",
                },
                None,
            )
            .await;
        self.wake_signal.notify_one();
        Ok(())
    }

    async fn flush_processed(&self) -> Result<()> {
        let pending: Vec<(String, String)> = {
            let db = self.db.lock().unwrap();
            let mut q=db.prepare("SELECT message_id,session_id FROM deliveries WHERE status='processed' AND acked=0 ORDER BY rowid LIMIT 100")?;
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        for (id, session) in pending {
            self.hub(
                "mesh.ack_message",
                json!({"session_id":session,"message_id":id,"stage":"processed"}),
            )
            .await?;
            self.db
                .lock()
                .unwrap()
                .execute("UPDATE deliveries SET acked=1 WHERE message_id=?1", [id])?;
        }
        Ok(())
    }

    async fn wake_recipient(&self, session: &str) -> Result<()> {
        if self.config.stock_message_input {
            return self.wake_stock_recipient(session).await;
        }
        if !self.peer_output_supported() {
            return Ok(());
        }
        let policy: String = self.db.lock().unwrap().query_row(
            "SELECT agent FROM sessions WHERE session_id=?1",
            [session],
            |r| r.get(0),
        )?;
        if serde_json::from_str::<Value>(&policy)?["mesh_policy_version"] != 1 {
            return Ok(());
        }
        let gate = self.thread_gate(session).await;
        let _guard = gate.lock().await;
        if !self.joined(session)? {
            return Ok(());
        }
        let pending: Vec<(String, String, String)> = {
            let db = self.db.lock().unwrap();
            let mut q=db.prepare("SELECT message_id,message,status FROM deliveries WHERE session_id=?1 AND status IN ('received','dispatching','started') ORDER BY CASE WHEN sequence=0 THEN 9223372036854775807 ELSE sequence END,rowid")?;
            q.query_map([session], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        for (id, encoded, state) in pending {
            let message: Value = serde_json::from_str(&encoded)?;
            if message["delivery_mode"] != "enqueue" || message["message_type"] != "request" {
                continue;
            }
            if state != "received" {
                return Ok(());
            } // Never replay ambiguous or active native work.
            if message["expires_at"].as_i64().unwrap_or(0) <= self.hub_now() {
                self.db.lock().unwrap().execute(
                    "UPDATE deliveries SET status='expired' WHERE message_id=?1",
                    [&id],
                )?;
                continue;
            }
            let wakes: i64 = self.db.lock().unwrap().query_row(
                "SELECT COUNT(*) FROM deliveries WHERE session_id=?1 AND wake_counted=1",
                [session],
                |r| r.get(0),
            )?;
            if wakes >= self.config.max_auto_wakes as i64 {
                return Ok(());
            }
            if !self.prepare_idle(session).await? {
                return Ok(());
            }
            match self.message_turn_locked(session, message).await {
                Ok(result) => {
                    let turn = result["turn"]["id"].as_str().context(
                        "native turn start returned no turn ID; dispatch outcome ambiguous",
                    )?;
                    self.db.lock().unwrap().execute(
                        "UPDATE deliveries SET status='started',turn_id=?2 WHERE message_id=?1",
                        params![id, turn],
                    )?;
                }
                Err(error) => {
                    tracing::warn!(message_id=%id,error=%error,"native dispatch outcome requires reconciliation; automatic replay disabled");
                }
            }
            return Ok(());
        }
        Ok(())
    }

    async fn wake_worker(self: Arc<Self>) {
        loop {
            tokio::select! {_=tokio::time::sleep(Duration::from_secs(1))=>{},_=self.wake_signal.notified()=>{}}
            if self.peer.read().await.is_none() {
                continue;
            }
            if let Err(error) = self.flush_processed().await {
                tracing::debug!(%error,"processed acknowledgment deferred");
            }
            if !self.config.auto_wake {
                continue;
            }
            let recipients: Vec<String> = match self.agents() {
                Ok(agents) => agents
                    .iter()
                    .filter_map(|a| a["session_id"].as_str().map(str::to_owned))
                    .collect(),
                Err(_) => continue,
            };
            for session in recipients {
                if let Err(error) = self.wake_recipient(&session).await {
                    tracing::warn!(session_id=%session,%error,"queued wake deferred");
                }
            }
        }
    }

    async fn tool(&self, p: Value) -> Result<Value> {
        let id = p["threadId"]
            .as_str()
            .context("tool callback lacks native threadId")?;
        let name = p["tool"]
            .as_str()
            .context("tool callback lacks tool name")?;
        let mut args = p.get("arguments").cloned().unwrap_or(json!({}));
        ensure!(args.is_object(), "tool arguments must be object");
        for field in ["sender_session_id", "senderSessionId", "session_id"] {
            ensure!(
                args.get(field).is_none(),
                "sender identity must not be supplied by model"
            );
        }
        if name == "mesh_join" {
            return self.dispatch("node.join", json!({"session_id":id})).await;
        }
        if name == "mesh_leave" {
            let known = self.owned(id)?;
            let mut result = self.leave_local(id)?;
            result["hub_synced"] = json!(if known {
                self.hub("mesh.leave", json!({"session_id":id}))
                    .await
                    .is_ok()
            } else {
                false
            });
            return Ok(result);
        }
        if name == "mesh_get_status" && !self.joined(id)? {
            self.require_loaded_thread(id).await?;
            return Ok(json!({
                "session_id":id,
                "node_id":self.config.node_id,
                "node_name":self.config.node_name,
                "enrolled":false,
                "membership_status":"not_joined",
                "hub_connected":self.peer.read().await.is_some(),
                "next_action":"Call mesh_join with {} in this native thread when asked to use Mesh. Subagents and side conversations have independent native IDs and do not inherit enrollment."
            }));
        }
        ensure!(self.owned(id)?, "tool caller thread not owned by Node");
        if name == "mesh_whoami" {
            return Ok(
                json!({"session_id":id,"node_id":self.config.node_id,"node_name":self.config.node_name}),
            );
        }
        if name == "mesh_wait" {
            let seconds = args["timeout_seconds"].as_u64().unwrap_or(10).min(30);
            for _ in 0..seconds {
                let messages = self
                    .hub("mesh.get_messages", json!({"session_id":id}))
                    .await?;
                let nonempty = messages.as_array().is_some_and(|a| !a.is_empty())
                    || messages["messages"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty());
                if nonempty {
                    if let Some(turn) = p["turnId"].as_str() {
                        self.consumed_inbox(id, turn, &messages)?;
                    }
                    return Ok(messages);
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            return Ok(json!({"messages":[],"timed_out":true}));
        }
        let method = match name {
            "mesh_leave" => "mesh.leave",
            "mesh_list_nodes" => "mesh.list_nodes",
            "mesh_list_agents" => "mesh.list_agents",
            "mesh_get_agent" => "mesh.get_agent",
            "mesh_send_message" => "mesh.send_message",
            "mesh_get_messages" => "mesh.get_messages",
            "mesh_create_agent" => "mesh.create_agent",
            "mesh_rename_agent" => "mesh.rename_agent",
            "mesh_get_status" => "mesh.get_status",
            _ => bail!("unknown Mesh tool"),
        };
        args["session_id"] = json!(id);
        let mut result = self.hub(method, args).await?;
        if name == "mesh_get_status" {
            result["session_id"] = json!(id);
            result["node_id"] = json!(self.config.node_id);
            result["enrolled"] = json!(true);
            result["membership_status"] = json!("joined");
            result["hub_connected"] = json!(true);
        }
        if name == "mesh_get_messages"
            && let Some(turn) = p["turnId"].as_str()
        {
            self.consumed_inbox(id, turn, &result)?;
        }
        Ok(result)
    }
}

fn tools() -> Value {
    let definitions = [
        (
            "mesh_join",
            "Explicitly join this native session to Mesh.",
            json!({}),
        ),
        (
            "mesh_leave",
            "Leave the cluster without deleting this session.",
            json!({}),
        ),
        (
            "mesh_whoami",
            "Get your authentic native session and Node identity.",
            json!({}),
        ),
        (
            "mesh_list_nodes",
            "Discover peer machines and capabilities.",
            json!({}),
        ),
        (
            "mesh_list_agents",
            "Discover explicitly joined peer sessions.",
            json!({}),
        ),
        (
            "mesh_get_agent",
            "Look up a peer by exact native session ID.",
            json!({"target_session_id":{"type":"string"}}),
        ),
        (
            "mesh_send_message",
            "Send an attributed message to a peer. Only request messages may wake an opted-in idle agent. Result/notify messages do not wake agents.",
            json!({"recipient_session_id":{"type":"string"},"content":{"type":"string"},"message_type":{"type":"string","enum":["message","request","reply","result","progress","error"]},"delivery_mode":{"type":"string","enum":["notify","enqueue"]},"message_id":{"type":"string"},"reply_to":{"type":"string"},"correlation_id":{"type":"string"}}),
        ),
        ("mesh_get_messages", "Read your durable inbox.", json!({})),
        (
            "mesh_create_agent",
            "Create a bounded peer on an authorized Node directory. Include a stable request_id; retries use the same ID. New peers have equal collaboration rights.",
            json!({"node_id":{"type":"string"},"cwd":{"type":"string"},"name":{"type":"string"},"request_id":{"type":"string"},"initial_task":{"type":"string"},"model":{"type":"string"},"reasoning_effort":{"type":"string"}}),
        ),
        (
            "mesh_rename_agent",
            "Change a peer's actual native task name.",
            json!({"target_session_id":{"type":"string"},"name":{"type":"string"},"expected_version":{"type":"integer"}}),
        ),
        (
            "mesh_get_status",
            "Read this thread's membership and connectivity without enrolling it. Join explicitly before discovery or messaging, including in subagents and side conversations.",
            json!({}),
        ),
        (
            "mesh_wait",
            "Wait at most 30 seconds for durable inbox messages.",
            json!({"timeout_seconds":{"type":"integer"}}),
        ),
    ];
    Value::Array(definitions.into_iter().map(|(name,description,properties)|json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"additionalProperties":false}})).collect())
}

pub async fn run(config_path: PathBuf) -> Result<()> {
    let config: NodeConfig = serde_json::from_slice(&std::fs::read(config_path)?)?;
    Uuid::parse_str(&config.node_id).context("Node ID must be persistent UUID")?;
    ensure!(
        !config.node_name.is_empty() && config.node_name.len() <= 128,
        "invalid node name"
    );
    ensure!(
        (1..=1000).contains(&config.max_agents),
        "max_agents must be 1..1000"
    );
    ensure!(
        config.max_auto_wakes <= 100,
        "max_auto_wakes must be at most100"
    );
    ensure!(
        (1..=64).contains(&config.max_concurrent_turns),
        "max_concurrent_turns must be1..64"
    );
    ensure!(
        config.capability_tags.len() <= 32
            && config.capability_tags.iter().all(|tag| !tag.is_empty()
                && tag.len() <= 128
                && !tag.chars().any(char::is_control)),
        "capability tags exceed size bounds"
    );
    ensure!(
        !config.stock_message_input || config.app_server_endpoint.is_some(),
        "stock message input requires explicit attachment to the owning native App Server"
    );
    validate_url(&config.hub_url)?;
    validate_private_file(&config.token_file)?;
    std::fs::create_dir_all(&config.state_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&config.state_dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let state_lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.state_dir.join("node.lock"))?;
    state_lock
        .try_lock()
        .context("this Node state directory is already controlled by another process")?;
    let db = Connection::open(config.state_dir.join("node.sqlite"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;
        CREATE TABLE IF NOT EXISTS sessions(session_id TEXT PRIMARY KEY,agent TEXT NOT NULL,joined INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS creates(request_id TEXT PRIMARY KEY,status TEXT NOT NULL,session_id TEXT,result TEXT);
        CREATE TABLE IF NOT EXISTS deliveries(message_id TEXT PRIMARY KEY,session_id TEXT NOT NULL,message TEXT NOT NULL,status TEXT NOT NULL,sequence INTEGER NOT NULL DEFAULT 0,turn_id TEXT,acked INTEGER NOT NULL DEFAULT 0,wake_counted INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS consumptions(session_id TEXT NOT NULL,turn_id TEXT NOT NULL,message_id TEXT NOT NULL,PRIMARY KEY(session_id,turn_id,message_id));")?;
    let columns: Vec<String> = {
        let mut q = db.prepare("PRAGMA table_info(deliveries)")?;
        q.query_map([], |r| r.get(1))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (name, definition) in [
        ("sequence", "INTEGER NOT NULL DEFAULT 0"),
        ("turn_id", "TEXT"),
        ("acked", "INTEGER NOT NULL DEFAULT 0"),
        ("wake_counted", "INTEGER NOT NULL DEFAULT 0"),
        ("native_queue_id", "TEXT"),
    ] {
        if !columns.iter().any(|column| column == name) {
            db.execute(
                &format!("ALTER TABLE deliveries ADD COLUMN {name} {definition}"),
                [],
            )?;
        }
    }
    projects::initialize(&db)?;
    let (app, mut requests) = match &config.app_server_endpoint {
        Some(endpoint) => {
            AppServer::connect(endpoint, config.app_server_token_file.as_deref()).await?
        }
        None if config.enable_existing_session_tools => {
            AppServer::spawn_with_mesh_tools(&config.codex, config.enable_existing_session_tools)
                .await?
        }
        None => AppServer::spawn(&config.codex).await?,
    };
    let capabilities = crate::capabilities::discover(
        &app,
        &config.codex,
        &config.capability_tags,
        config.max_agents,
        config.max_concurrent_turns,
    )
    .await;
    let node = Arc::new(Node {
        config,
        app,
        db: Mutex::new(db),
        peer: RwLock::new(None),
        busy: Default::default(),
        approvals: Default::default(),
        mutation: Default::default(),
        thread_gates: Default::default(),
        wake_signal: Default::default(),
        hub_clock: Mutex::new((now(), std::time::Instant::now())),
        capabilities,
        turn_admission: Default::default(),
    });
    node.restore_projects().await?;
    if let Some(path) = &node.config.local_mcp_socket {
        #[cfg(unix)]
        node.clone().start_local_mcp(path).await?;
        #[cfg(not(unix))]
        bail!(
            "local MCP sockets currently require Unix: {}",
            path.display()
        );
    }
    tokio::spawn(node.clone().wake_worker());
    let requests_node = node.clone();
    tokio::spawn(async move {
        while let Some(request) = requests.recv().await {
            let node = requests_node.clone();
            tokio::spawn(async move {
                let id = request["id"].clone();
                if request["method"] == "item/tool/call" {
                    let tool = request["params"]["tool"].as_str().unwrap_or("");
                    let namespace = &request["params"]["namespace"];
                    if (!namespace.is_null() && namespace != "mesh")
                        || !matches!(
                            tool,
                            "mesh_join"
                                | "mesh_leave"
                                | "mesh_whoami"
                                | "mesh_list_nodes"
                                | "mesh_list_agents"
                                | "mesh_get_agent"
                                | "mesh_send_message"
                                | "mesh_get_messages"
                                | "mesh_create_agent"
                                | "mesh_rename_agent"
                                | "mesh_get_status"
                                | "mesh_wait"
                        )
                    {
                        // Shared App Servers broadcast tool requests. Their original
                        // host owns other tools; racing a failure would break them.
                        return;
                    }
                    let out = match node.tool(request["params"].clone()).await {
                        Ok(value) => {
                            json!({"success":true,"contentItems":[{"type":"inputText","text":value.to_string()}]})
                        }
                        Err(err) => {
                            json!({"success":false,"contentItems":[{"type":"inputText","text":err.to_string()}]})
                        }
                    };
                    let _ = node.app.respond(id, out).await;
                } else {
                    let thread = request["params"]["threadId"]
                        .as_str()
                        .unwrap_or("")
                        .to_string();
                    if !node.joined(&thread).unwrap_or(false) {
                        // Other frontends own approvals for unjoined sessions on
                        // shared runtimes. Never publish or race their responses.
                        return;
                    }
                    if request["method"]
                        .as_str()
                        .is_some_and(|method| method.starts_with("account/"))
                    {
                        let _ = node
                            .app
                            .respond_error(
                                id,
                                -32000,
                                "authentication must be handled locally at the destination Node",
                            )
                            .await;
                        return;
                    }
                    node.approvals
                        .lock()
                        .await
                        .insert(id.to_string(), request.clone());
                    let _ = node
                        .update_task(&thread, "waiting_for_approval", None)
                        .await;
                    let _ = node
                        .notify("mesh.node_event", json!({"event":request}))
                        .await;
                }
            });
        }
    });
    let event_node = node.clone();
    let mut events = node.app.subscribe();
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(v) => v,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            };
            let method = event["method"].as_str().unwrap_or("");
            let id = event["params"]["threadId"]
                .as_str()
                .or_else(|| event["params"]["thread"]["id"].as_str())
                .unwrap_or("");
            if method == "turn/started" {
                event_node.busy.lock().await.insert(id.into());
            }
            if method == "item/started" || method == "item/completed" {
                let item = &event["params"]["item"];
                if item["type"] == "userMessage"
                    && let Some(message_id) = item["clientId"]
                        .as_str()
                        .and_then(|s| s.strip_prefix("mesh:"))
                    && let Some(turn) = event["params"]["turnId"].as_str()
                {
                    let _=event_node.db.lock().unwrap().execute("UPDATE deliveries SET status='started',turn_id=?3 WHERE message_id=?1 AND session_id=?2 AND status IN ('dispatching','native_queued')",params![message_id,id,turn]);
                }
            }
            if method == "turn/completed"
                && let Some(turn) = event["params"]["turn"]["id"].as_str()
            {
                let status = event["params"]["turn"]["status"]
                    .as_str()
                    .unwrap_or("failed");
                let _ = event_node.finish_turn(id, turn, status).await;
            }
            if method == "turn/started" {
                let _ = event_node.update_task(id, "working", None).await;
            }
            if method == "serverRequest/resolved" {
                event_node
                    .approvals
                    .lock()
                    .await
                    .remove(&event["params"]["requestId"].to_string());
            }
            if method == "thread/status/changed" {
                let _ = event_node
                    .update_task(id, task_status(&event["params"]["status"]), None)
                    .await;
            }
            if matches!(method, "thread/archived" | "thread/unarchived") {
                let _ = event_node
                    .archive_membership(id, method == "thread/archived")
                    .await;
            }
            if method == "thread/name/updated"
                && event_node.owned(id).unwrap_or(false)
                && let Ok(read) = event_node
                    .app
                    .call("thread/read", json!({"threadId":id,"includeTurns":false}))
                    .await
            {
                let joined = event_node.joined(id).unwrap_or(false);
                if let Ok(agent) = event_node.remember(&read["thread"], &read, joined)
                    && joined
                {
                    let _ = event_node.publish(agent).await;
                }
            }
            if (crate::native_thread::event_thread(&event).is_some_and(|id| event_node.visible(id)))
                || crate::native_thread::public_node_event(&event)
            {
                let _ = event_node
                    .notify("mesh.node_event", json!({"event":event}))
                    .await;
            }
        }
    });
    let mut delay = 1;
    loop {
        ensure!(
            !node.app.is_closed(),
            "project-owned App Server exited; Node must be restarted"
        );
        let started = tokio::time::Instant::now();
        match connection(node.clone()).await {
            Ok(()) => tracing::warn!("Hub disconnected"),
            Err(err) => tracing::warn!(error=%err,"Hub connection unavailable"),
        }
        *node.peer.write().await = None;
        ensure!(
            !node.app.is_closed(),
            "project-owned App Server exited; Node must be restarted"
        );
        if started.elapsed() > Duration::from_secs(20) {
            delay = 1;
        }
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(15);
    }
}

async fn connection(node: Arc<Node>) -> Result<()> {
    let base = node
        .config
        .hub_url
        .trim_end_matches('/')
        .replace("https://", "wss://")
        .replace("http://", "ws://");
    let mut request = format!("{base}/v1/node").into_client_request()?;
    let token = std::fs::read_to_string(&node.config.token_file)?;
    request
        .headers_mut()
        .insert("Authorization", format!("Bearer {}", token.trim()).parse()?);
    let ws_config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(512 * 1024))
        .max_frame_size(Some(512 * 1024));
    let (socket, _) = tokio::time::timeout(
        Duration::from_secs(15),
        tokio_tungstenite::connect_async_with_config(request, Some(ws_config), false),
    )
    .await
    .context("Hub connection attempt timed out")??;
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::channel::<Value>(256);
    let peer = Peer {
        tx,
        pending: Default::default(),
    };
    *node.peer.write().await = Some(peer.clone());
    let mut writer = tokio::spawn(async move {
        while let Some(value) = rx.recv().await {
            sink.send(Message::Text(value.to_string().into())).await?;
        }
        Ok::<_, anyhow::Error>(())
    });
    let reader_node = node.clone();
    let reader_peer = peer.clone();
    let mut reader = tokio::spawn(async move {
        let _cleanup = PeerConnectionGuard(reader_peer.clone());
        let mut tasks = tokio::task::JoinSet::new();
        loop {
            let message = tokio::select! {
                message=stream.next()=>match message{Some(message)=>message,None=>break},
                _=tasks.join_next(),if !tasks.is_empty()=>continue,
            };
            let message = message?;
            if let Message::Text(text) = message {
                let frame: Value = serde_json::from_str(&text)?;
                if frame.get("method").is_none() {
                    if let Some(id) = frame["id"].as_str()
                        && let Some(tx) = reader_peer.pending.lock().unwrap().remove(id)
                    {
                        let _ = tx.send(frame);
                    }
                } else {
                    // Journal delivery synchronously in WebSocket order before
                    // concurrent control tasks or the wake worker can observe it.
                    if frame["method"] == "node.deliver" {
                        let (_, processed) = reader_node.journal_delivery(
                            frame["params"]["message"].clone(),
                            frame["params"]["sequence"].as_i64().unwrap_or(0),
                        )?;
                        if frame.get("id").is_none() {
                            // A backlog must not consume the RPC concurrency budget.
                            // Durable receipt precedes this one-way monotonic ACK.
                            let message = &frame["params"]["message"];
                            reader_peer.notify("mesh.ack_message",json!({"session_id":message["recipient_session_id"],
                                "message_id":message["message_id"],"stage":if processed{"processed"}else{"node_received"}})).await?;
                            reader_node.wake_signal.notify_one();
                            continue;
                        }
                    }
                    let node = reader_node.clone();
                    let tx = reader_peer.tx.clone();
                    if tasks.len() >= 32 {
                        if frame.get("id").is_some() {
                            tx.send(json!({"id":frame["id"],"error":{"code":-32029,"message":"Node routed request concurrency limit reached"}})).await?;
                        }
                        continue;
                    }
                    tasks.spawn(async move {
                        let result = node
                            .dispatch(
                                frame["method"].as_str().unwrap_or(""),
                                frame.get("params").cloned().unwrap_or(json!({})),
                            )
                            .await;
                        let response = match result {
                            Ok(result) => json!({"id":frame["id"],"result":result}),
                            Err(err) => {
                                json!({"id":frame["id"],"error":{"code":-32000,"message":err.to_string()}})
                            }
                        };
                        if frame.get("id").is_some(){let _ = tx.send(response).await;}
                    });
                }
            } else if message.is_close() {
                break;
            }
        }
        reader_peer.pending.lock().unwrap().clear();
        Ok::<_, anyhow::Error>(())
    });
    let mut capabilities = node.capabilities.clone();
    capabilities["memory"] = crate::capabilities::memory();
    capabilities["automatic_peer_wake"] = json!(
        node.config.auto_wake && (node.peer_output_supported() || node.config.stock_message_input)
    );
    capabilities["external_shared_backend"] = json!(node.config.app_server_endpoint.is_some());
    capabilities["artifact_exports"] = json!(node.config.artifact_export_dir.is_some());
    let hello=peer.call("mesh.hello",json!({"protocol_version":1,"node_name":node.config.node_name,
        "hostname":std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim(),"home_dir":std::env::var("HOME").unwrap_or_default(),
        "capabilities":capabilities})).await;
    if let Err(err) = &hello {
        reader.abort();
        writer.abort();
        peer.pending.lock().unwrap().clear();
        *node.peer.write().await = None;
        bail!("Hub hello failed: {err}");
    }
    node.synchronize_hub_clock(&hello?);
    let setup = async {
        for agent in node.agents()? {
            if agent["membership_status"] == "joined"
                && agent["mesh_tools_namespace"] == "mesh"
                && node.app.initialization()["meshCapabilities"]
                    .as_array()
                    .is_some_and(|caps| caps.iter().any(|cap| cap == "existing_session_mesh_tools"))
            {
                let id = agent["session_id"]
                    .as_str()
                    .context("native session ID missing")?;
                // Reclaim the reserved tool route on the same actor after an
                // external client reconnect; native writer locks fence restores.
                node.app
                    .call("thread/resume", json!({"threadId":id,"excludeTurns":true}))
                    .await?;
                node.app
                    .call("thread/mesh/join", json!({"threadId":id}))
                    .await?;
            }
            node.publish(agent).await?;
        }
        node.replay_approvals(None).await?;
        node.wake_signal.notify_one();
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if let Err(error) = setup {
        reader.abort();
        writer.abort();
        peer.pending.lock().unwrap().clear();
        *node.peer.write().await = None;
        return Err(error);
    }
    tracing::info!(node=%node.config.node_name,"Node registered with Hub");
    let heartbeat_peer = peer.clone();
    let heartbeat_node = node.clone();
    let mut heartbeat = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            ensure!(
                !heartbeat_node.app.is_closed(),
                "project-owned App Server exited"
            );
            let response = heartbeat_peer
                .call(
                    "mesh.heartbeat",
                    json!({"memory":crate::capabilities::memory()}),
                )
                .await?;
            heartbeat_node.synchronize_hub_clock(&response);
        }
        #[allow(unreachable_code)]
        Ok::<_, anyhow::Error>(())
    });
    let result = tokio::select! {result=&mut reader=>result,result=&mut writer=>result,result=&mut heartbeat=>result};
    reader.abort();
    writer.abort();
    heartbeat.abort();
    peer.pending.lock().unwrap().clear();
    *node.peer.write().await = None;
    result?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disallow_public_plaintext_and_embedded_credentials() {
        for url in [
            "ws://39.105.114.227:9010",
            "http://example.com",
            "https://user:secret@example.com",
        ] {
            assert!(validate_url(url).is_err());
        }
        for url in [
            "ws://127.0.0.1:9010",
            "http://localhost:9010",
            "wss://example.com",
        ] {
            assert!(validate_url(url).is_ok());
        }
    }
    #[test]
    fn dynamic_tools_have_no_sender_override() {
        let defs = tools();
        assert_eq!(defs.as_array().unwrap().len(), 12);
        for tool in defs.as_array().unwrap() {
            assert!(
                tool["inputSchema"]["properties"]
                    .get("sender_session_id")
                    .is_none()
            );
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        }
    }

    fn policy_fixture() -> (PathBuf, Vec<PathBuf>) {
        let root = std::env::temp_dir().join(format!("codex-mesh-policy-{}", Uuid::new_v4()));
        std::fs::create_dir_all(root.join("allowed")).unwrap();
        std::fs::create_dir_all(root.join("outside")).unwrap();
        let roots = vec![root.join("allowed")];
        (root, roots)
    }

    #[test]
    fn native_permission_overrides_are_checked_for_every_operation() {
        let (root, roots) = policy_fixture();
        for method in [
            "thread/start",
            "thread/resume",
            "thread/fork",
            "turn/start",
            "thread/settings/update",
        ] {
            for mut params in [
                json!({"sandbox":"danger-full-access"}),
                json!({"sandboxPolicy":{"type":"dangerFullAccess"}}),
                json!({"sandboxPolicy":{"type":"externalSandbox"}}),
                json!({"permissions":"unrestricted"}),
                json!({"config":{"approval_policy":"never","sandbox_mode":"danger-full-access"}}),
                json!({"approvalsReviewer":"auto_review"}),
                json!({"cwd":root.join("outside")}),
            ] {
                assert!(
                    validate_native_params(&roots, method, &mut params).is_err(),
                    "{method}: {params}"
                );
            }
            let mut params = json!({"cwd":root.join("allowed"),"sandboxPolicy":{"type":"workspaceWrite","networkAccess":false,"writableRoots":[root.join("allowed")]},"approvalPolicy":"on-request","config":{"model_reasoning_effort":"low"}});
            validate_native_params(&roots, method, &mut params).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn native_filesystem_mutations_and_outside_reads_are_rejected() {
        let (root, roots) = policy_fixture();
        std::fs::write(root.join("allowed/test.txt"), "allowed").unwrap();
        std::fs::write(root.join("outside/private.txt"), "outside").unwrap();
        for method in [
            "fs/writeFile",
            "fs/remove",
            "fs/copy",
            "fs/createDirectory",
            "fs/watch",
        ] {
            assert!(
                validate_native_params(
                    &roots,
                    method,
                    &mut json!({"path":root.join("allowed/test.txt")})
                )
                .is_err()
            );
        }
        assert!(
            validate_native_params(
                &roots,
                "fs/readFile",
                &mut json!({"path":root.join("outside/private.txt")})
            )
            .is_err()
        );
        validate_native_params(
            &roots,
            "fs/readFile",
            &mut json!({"path":root.join("allowed/test.txt")}),
        )
        .unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("outside"), root.join("allowed/escape")).unwrap();
            assert!(
                validate_native_params(
                    &roots,
                    "fs/readFile",
                    &mut json!({"path":root.join("allowed/escape/private.txt")})
                )
                .is_err()
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_project_scope_never_defaults_to_home_or_current_directory() {
        let (root, _) = policy_fixture();
        assert!(allowed_path(&[], root.to_str().unwrap(), true).is_err());
        assert!(
            allowed_path(
                &[],
                std::env::current_dir().unwrap().to_str().unwrap(),
                true
            )
            .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_manual_directories_are_ignored_without_filesystem_checks() {
        let config: NodeConfig = serde_json::from_value(json!({
            "node_id":Uuid::new_v4().to_string(),"node_name":"legacy",
            "hub_url":"ws://127.0.0.1:9010","token_file":"/unused.token",
            "state_dir":"/unused-state","allowed_directories":["/absent/old-project"]
        }))
        .unwrap();
        assert_eq!(config.node_name, "legacy");
    }
}
