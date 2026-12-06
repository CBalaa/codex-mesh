//! A single project-owned native Codex App Server with multiplexed JSON-RPC.
//!
//! The child inherits the machine's normal Codex configuration/authentication.
//! Explicit project-owned endpoints may be attached without starting another
//! runtime. Default daemons are never discovered or attached automatically.

use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{
    Message, client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig,
};

const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
type Pending = Arc<Mutex<HashMap<String, oneshot::Sender<std::result::Result<Value, Value>>>>>;

#[derive(Debug)]
pub struct RpcError {
    pub method: String,
    pub error: Value,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "App Server {}: {}", self.method, self.error)
    }
}

impl std::error::Error for RpcError {}

enum Input {
    Stdio(tokio::sync::Mutex<Option<ChildStdin>>),
    WebSocket(mpsc::Sender<SocketCommand>),
}

enum SocketCommand {
    Send(String, oneshot::Sender<std::result::Result<(), String>>),
    Close,
}

pub struct AppServer {
    input: Input,
    child: tokio::sync::Mutex<Option<Child>>,
    connection_task: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    pending: Pending,
    notifications: broadcast::Sender<Value>,
    closed: Arc<AtomicBool>,
    next_id: AtomicU64,
    id_prefix: String,
    initialization: OnceLock<Value>,
}

impl AppServer {
    /// Start one App Server for the Node, returning its server-request receiver.
    ///
    /// The receiver must be continuously drained: approval requests and dynamic
    /// tool calls require replies through `respond`/`respond_error`. Notification
    /// subscribers must reconcile native state after `RecvError::Lagged`.
    pub async fn spawn(codex: &str) -> Result<(Arc<Self>, mpsc::Receiver<Value>)> {
        Self::spawn_with_mesh_tools(codex, false).await
    }

    pub async fn spawn_with_mesh_tools(
        codex: &str,
        mesh_tools: bool,
    ) -> Result<(Arc<Self>, mpsc::Receiver<Value>)> {
        let mut command = Command::new(codex);
        command.args(["app-server", "--stdio"]);
        if mesh_tools {
            command.arg("--mesh-tools");
        }
        let mut child = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("start project-owned App Server: {codex}"))?;
        let stdin = child.stdin.take().context("App Server stdin missing")?;
        let stdout = child.stdout.take().context("App Server stdout missing")?;
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (notifications, _) = broadcast::channel(2048);
        let (requests_tx, requests_rx) = mpsc::channel(128);
        let closed = Arc::new(AtomicBool::new(false));
        let server = Arc::new(Self {
            input: Input::Stdio(tokio::sync::Mutex::new(Some(stdin))),
            child: tokio::sync::Mutex::new(Some(child)),
            connection_task: tokio::sync::Mutex::new(None),
            pending: pending.clone(),
            notifications: notifications.clone(),
            closed: closed.clone(),
            next_id: AtomicU64::new(1),
            id_prefix: format!("mesh-{}", uuid::Uuid::new_v4()),
            initialization: OnceLock::new(),
        });
        tokio::spawn(async move {
            let result = read_messages(
                BufReader::new(stdout),
                &pending,
                &notifications,
                requests_tx,
            )
            .await;
            closed.store(true, Ordering::Release);
            fail_pending(
                &pending,
                result
                    .err()
                    .map(|err| err.to_string())
                    .unwrap_or_else(|| "App Server closed its output".into()),
            );
        });
        if let Err(error) = server.initialize().await {
            server.shutdown().await?;
            return Err(error.context("initialize native App Server"));
        }
        Ok((server, requests_rx))
    }

    /// Attach to an explicitly configured, project-owned native server.
    ///
    /// `unix:///absolute/path` is WebSocket-over-Unix, authenticated through
    /// private directories/socket ownership and kernel peer credentials. Native
    /// rendezvous symlinks are resolved and both locations validated. Network
    /// endpoints require a private bearer-token file: ws is loopback-only and
    /// wss uses normal certificate/hostname verification. No server is spawned,
    /// resumed, stopped or killed by connection setup/drop.
    pub async fn connect(
        endpoint: &str,
        token_file: Option<&Path>,
    ) -> Result<(Arc<Self>, mpsc::Receiver<Value>)> {
        if let Some(path) = endpoint.strip_prefix("unix://") {
            anyhow::ensure!(
                token_file.is_none(),
                "Unix sockets use local peer authentication, not bearer files"
            );
            #[cfg(unix)]
            {
                let (path, uid) = private_unix_socket(Path::new(path))?;
                let stream = tokio::time::timeout(
                    Duration::from_secs(10),
                    tokio::net::UnixStream::connect(path),
                )
                .await
                .context("Unix App Server connection timed out")??;
                anyhow::ensure!(
                    stream.peer_cred()?.uid() == uid,
                    "Unix App Server peer UID mismatch"
                );
                let (socket, _) = tokio::time::timeout(
                    Duration::from_secs(10),
                    tokio_tungstenite::client_async_with_config(
                        "ws://localhost/",
                        stream,
                        Some(socket_config()),
                    ),
                )
                .await
                .context("Unix App Server WebSocket handshake timed out")??;
                return Self::from_socket(socket).await;
            }
            #[cfg(not(unix))]
            bail!("Unix App Server attachment is unavailable on this platform");
        }
        validate_network_endpoint(endpoint)?;
        let token = private_bearer(
            token_file
                .context("network App Server attachment requires a private bearer token file")?,
        )?;
        let mut request = endpoint
            .into_client_request()
            .context("invalid native WebSocket endpoint")?;
        let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))
            .context("invalid native bearer token encoding")?;
        authorization.set_sensitive(true);
        request.headers_mut().insert("Authorization", authorization);
        // tokio-tungstenite opens this explicit destination directly; ambient
        // HTTP proxy variables cannot receive the bearer credential.
        let (socket, _) = tokio::time::timeout(
            Duration::from_secs(10),
            tokio_tungstenite::connect_async_with_config(request, Some(socket_config()), false),
        )
        .await
        .context("native WebSocket connection timed out")??;
        Self::from_socket(socket).await
    }

    async fn from_socket<S>(
        socket: WebSocketStream<S>,
    ) -> Result<(Arc<Self>, mpsc::Receiver<Value>)>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (notifications, _) = broadcast::channel(2048);
        let (requests_tx, requests_rx) = mpsc::channel(128);
        let (outbound, commands) = mpsc::channel(128);
        let closed = Arc::new(AtomicBool::new(false));
        let server = Arc::new(Self {
            input: Input::WebSocket(outbound),
            child: tokio::sync::Mutex::new(None),
            connection_task: tokio::sync::Mutex::new(None),
            pending: pending.clone(),
            notifications: notifications.clone(),
            closed: closed.clone(),
            next_id: AtomicU64::new(1),
            id_prefix: format!("mesh-{}", uuid::Uuid::new_v4()),
            initialization: OnceLock::new(),
        });
        let task = tokio::spawn(async move {
            let result =
                socket_messages(socket, commands, &pending, &notifications, requests_tx).await;
            closed.store(true, Ordering::Release);
            fail_pending(
                &pending,
                result
                    .err()
                    .map(|error| error.to_string())
                    .unwrap_or_else(|| "native WebSocket disconnected".into()),
            );
        });
        *server.connection_task.lock().await = Some(task);
        if let Err(error) = server.initialize().await {
            server.shutdown().await?;
            return Err(error.context("initialize attached native App Server"));
        }
        Ok((server, requests_rx))
    }

    async fn initialize(&self) -> Result<()> {
        let initialized = self
            .call(
                "initialize",
                json!({
                    "clientInfo": {"name":"codex-mesh", "version":env!("CARGO_PKG_VERSION")},
                    "capabilities": {"experimentalApi":true}
                }),
            )
            .await;
        let _ = self.initialization.set(initialized?);
        self.notify("initialized", json!({})).await
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Value> {
        self.notifications.subscribe()
    }

    /// Return the actual native initialization result to each virtual client.
    /// Never issue initialize again against an already initialized child.
    pub fn initialization(&self) -> Value {
        self.initialization.get().cloned().unwrap_or(Value::Null)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value> {
        self.call_with_timeout(method, params, Duration::from_secs(60))
            .await
    }

    pub async fn call_with_timeout(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        let id = format!(
            "{}-{}",
            self.id_prefix,
            self.next_id.fetch_add(1, Ordering::Relaxed)
        );
        let key = Value::String(id.clone()).to_string();
        let (sender, receiver) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.clone(), sender);
        // Remove abandoned calls even when the caller cancels its future.
        let _registration = PendingCall {
            pending: self.pending.clone(),
            key,
        };
        self.send(json!({"id":id, "method":method, "params":params}))
            .await?;
        let response = tokio::time::timeout(timeout, receiver)
            .await
            .with_context(|| format!("App Server request timed out: {method}; outcome unknown"))?
            .with_context(|| format!("App Server request channel closed: {method}"))?;
        response.map_err(|error| {
            anyhow::Error::new(RpcError {
                method: method.into(),
                error,
            })
        })
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.send(json!({"method":method, "params":params})).await
    }

    pub async fn respond(&self, id: Value, result: Value) -> Result<()> {
        self.send(json!({"id":id, "result":result})).await
    }

    pub async fn respond_error(&self, id: Value, code: i64, message: &str) -> Result<()> {
        self.send(json!({"id":id, "error":{"code":code,"message":message}}))
            .await
    }

    async fn send(&self, message: Value) -> Result<()> {
        if self.is_closed() {
            bail!("App Server is disconnected");
        }
        let mut bytes = serde_json::to_vec(&message)?;
        if bytes.len() > MAX_FRAME_BYTES {
            bail!("App Server request exceeds frame size limit");
        }
        match &self.input {
            Input::Stdio(stdin) => {
                bytes.push(b'\n');
                let mut stdin = stdin.lock().await;
                let stream = stdin.as_mut().context("App Server stdin closed")?;
                if let Err(error) = stream.write_all(&bytes).await {
                    self.closed.store(true, Ordering::Release);
                    fail_pending(&self.pending, "App Server input write failed".into());
                    return Err(anyhow::Error::new(error).context("write App Server frame"));
                }
                stream.flush().await.context("flush App Server frame")
            }
            Input::WebSocket(output) => {
                let (sent, confirmation) = oneshot::channel();
                tokio::time::timeout(
                    Duration::from_secs(10),
                    output.send(SocketCommand::Send(String::from_utf8(bytes)?, sent)),
                )
                .await
                .context("App Server output queue blocked; outcome unknown")?
                .context("App Server transport closed")?;
                tokio::time::timeout(Duration::from_secs(15), confirmation)
                    .await
                    .context("App Server write not confirmed; outcome unknown")?
                    .context("App Server writer disconnected")?
                    .map_err(anyhow::Error::msg)
            }
        }
    }

    /// Disconnect this client, stopping only a child spawned by this instance.
    /// Attached external runtimes and other clients are never stopped or killed.
    pub async fn shutdown(&self) -> Result<()> {
        self.closed.store(true, Ordering::Release);
        match &self.input {
            Input::Stdio(stdin) => {
                stdin.lock().await.take();
            }
            Input::WebSocket(output) => {
                let _ =
                    tokio::time::timeout(Duration::from_secs(1), output.send(SocketCommand::Close))
                        .await;
                if let Some(mut task) = self.connection_task.lock().await.take()
                    && tokio::time::timeout(Duration::from_secs(3), &mut task)
                        .await
                        .is_err()
                {
                    task.abort();
                    let _ = task.await;
                }
            }
        }
        fail_pending(&self.pending, "App Server client disconnected".into());
        if let Some(mut child) = self.child.lock().await.take()
            && child.try_wait()?.is_none()
        {
            child.start_kill().context("stop owned App Server child")?;
            child.wait().await.context("reap owned App Server child")?;
        }
        Ok(())
    }
}

struct PendingCall {
    pending: Pending,
    key: String,
}

impl Drop for PendingCall {
    fn drop(&mut self) {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.key);
    }
}

fn fail_pending(pending: &Pending, reason: String) {
    let entries = std::mem::take(
        &mut *pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for (_, sender) in entries {
        let _ = sender.send(Err(json!({"message":reason})));
    }
}

fn socket_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES))
        .max_write_buffer_size(MAX_FRAME_BYTES * 2)
}

fn validate_network_endpoint(endpoint: &str) -> Result<()> {
    let url = reqwest::Url::parse(endpoint).context("invalid native App Server URL")?;
    anyhow::ensure!(
        matches!(url.scheme(), "ws" | "wss"),
        "native endpoint must use unix, ws or verified wss"
    );
    anyhow::ensure!(
        url.username().is_empty() && url.password().is_none(),
        "credentials in native endpoint URLs are forbidden"
    );
    anyhow::ensure!(
        url.fragment().is_none(),
        "native endpoint URL fragments are forbidden"
    );
    let host = url.host_str().context("native endpoint has no host")?;
    let loopback = host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    anyhow::ensure!(
        url.scheme() == "wss" || loopback,
        "plaintext native WebSockets are restricted to loopback"
    );
    Ok(())
}

fn private_bearer(path: &Path) -> Result<String> {
    let metadata =
        std::fs::symlink_metadata(path).context("inspect explicit native bearer token file")?;
    anyhow::ensure!(
        metadata.is_file() && metadata.len() <= 16 * 1024,
        "native bearer token must be a small regular file"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        anyhow::ensure!(
            metadata.permissions().mode() & 0o077 == 0 && metadata.uid() == local_uid()?,
            "native bearer token file must be private and owned by this user"
        );
    }
    let token = std::fs::read_to_string(path).context("read explicit native bearer token")?;
    let token = token.trim();
    anyhow::ensure!(
        token.len() >= 24 && !token.chars().any(char::is_whitespace),
        "native bearer token has invalid length/whitespace"
    );
    Ok(token.to_string())
}

#[cfg(unix)]
fn local_uid() -> Result<u32> {
    // A socket pair provides this process's authenticated kernel UID without an
    // environment variable, /proc dependency or a new platform library.
    Ok(tokio::net::UnixStream::pair()?.0.peer_cred()?.uid())
}

#[cfg(unix)]
fn private_unix_socket(path: &Path) -> Result<(std::path::PathBuf, u32)> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
    anyhow::ensure!(
        path.is_absolute(),
        "Unix App Server endpoint must be an explicit absolute path"
    );
    let uid = local_uid()?;
    let advertised =
        std::fs::symlink_metadata(path).context("inspect explicit native socket path")?;
    anyhow::ensure!(
        advertised.uid() == uid,
        "native socket rendezvous must be owned by this user"
    );
    let resolved = std::fs::canonicalize(path).context("resolve explicit native socket path")?;
    for parent in [path.parent(), resolved.parent()] {
        let parent = parent.context("native socket has no parent directory")?;
        let metadata = std::fs::metadata(parent)?;
        anyhow::ensure!(
            metadata.is_dir()
                && metadata.uid() == uid
                && metadata.permissions().mode() & 0o077 == 0,
            "native socket directories must be private and owned by this user"
        );
    }
    let metadata = std::fs::metadata(&resolved)?;
    anyhow::ensure!(
        metadata.file_type().is_socket()
            && metadata.uid() == uid
            && metadata.permissions().mode() & 0o077 == 0,
        "native endpoint must be a private Unix socket owned by this user"
    );
    Ok((resolved, uid))
}

async fn socket_messages<S>(
    mut socket: WebSocketStream<S>,
    mut commands: mpsc::Receiver<SocketCommand>,
    pending: &Pending,
    notifications: &broadcast::Sender<Value>,
    requests: mpsc::Sender<Value>,
) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut last_frame = tokio::time::Instant::now();
    let result = async {
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(SocketCommand::Send(text, confirmation)) => {
                        let result = tokio::time::timeout(Duration::from_secs(10), socket.send(Message::Text(text.into())))
                            .await.context("native WebSocket write timed out")?
                            .map_err(|error| error.to_string());
                        let failed = result.is_err();
                        let _ = confirmation.send(result);
                        if failed {bail!("native WebSocket write failed");}
                    }
                    Some(SocketCommand::Close) | None => break,
                },
                frame = socket.next() => {
                    let Some(frame) = frame else {break};
                    last_frame = tokio::time::Instant::now();
                    match frame.context("receive native WebSocket frame")? {
                        Message::Text(text) => {
                            anyhow::ensure!(text.len() <= MAX_FRAME_BYTES, "native WebSocket message exceeds frame limit");
                            dispatch_message(serde_json::from_str(&text).context("invalid native WebSocket JSON")?, pending, notifications, &requests)?;
                        }
                        Message::Ping(payload) => {
                            tokio::time::timeout(Duration::from_secs(10), socket.send(Message::Pong(payload))).await.context("native WebSocket pong timed out")??;
                        }
                        Message::Pong(_) => {}
                        Message::Close(_) => break,
                        Message::Binary(_) | Message::Frame(_) => bail!("native WebSocket requires JSON text frames"),
                    }
                }
                _ = heartbeat.tick() => {
                    anyhow::ensure!(last_frame.elapsed() < Duration::from_secs(60), "native WebSocket heartbeat expired");
                    tokio::time::timeout(Duration::from_secs(10), socket.send(Message::Ping(Vec::new().into()))).await.context("native WebSocket heartbeat write timed out")??;
                }
            }
        }
        Ok(())
    }.await;
    let _ = tokio::time::timeout(Duration::from_secs(2), socket.close(None)).await;
    result
}

fn dispatch_message(
    message: Value,
    pending: &Pending,
    notifications: &broadcast::Sender<Value>,
    requests: &mpsc::Sender<Value>,
) -> Result<()> {
    if message.get("method").is_some() {
        if message.get("id").is_some() {
            // Fail closed under excessive unhandled server requests rather than
            // block all RPC responses/heartbeat behind a full consumer queue.
            requests
                .try_send(message)
                .context("native server request backlog exceeded or handler disconnected")?;
        } else {
            let _ = notifications.send(message);
        }
    } else if let Some(id) = message.get("id") {
        let sender = pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id.to_string());
        if let Some(sender) = sender {
            let response = if let Some(error) = message.get("error") {
                Err(error.clone())
            } else if let Some(result) = message.get("result") {
                Ok(result.clone())
            } else {
                Err(json!({"message":"response contained neither result nor error"}))
            };
            let _ = sender.send(response);
        }
    }
    Ok(())
}

async fn read_messages<R: AsyncBufRead + Unpin>(
    mut output: R,
    pending: &Pending,
    notifications: &broadcast::Sender<Value>,
    requests: mpsc::Sender<Value>,
) -> Result<()> {
    while let Some(frame) = read_frame(&mut output).await? {
        if frame.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let message: Value = serde_json::from_slice(&frame).context("invalid App Server JSON")?;
        dispatch_message(message, pending, notifications, &requests)?;
    }
    Ok(())
}

async fn read_frame<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Option<Vec<u8>>> {
    let mut frame = Vec::new();
    loop {
        let available = reader.fill_buf().await.context("read App Server output")?;
        if available.is_empty() {
            if frame.is_empty() {
                return Ok(None);
            }
            bail!("App Server output ended mid-frame");
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let length = newline.map_or(available.len(), |position| position + 1);
        if frame.len() + length > MAX_FRAME_BYTES {
            bail!("App Server response exceeds frame size limit");
        }
        frame.extend_from_slice(&available[..length]);
        reader.consume(length);
        if newline.is_some() {
            return Ok(Some(frame));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // These fixtures exercise transport/security boundaries only. They are not
    // simulated Agents and are never cited as real Codex/model integration.
    async fn fixture_connection<S>(mut socket: WebSocketStream<S>)
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        while let Some(Ok(frame)) = socket.next().await {
            match frame {
                Message::Text(text) => {
                    let message: Value = serde_json::from_str(&text).unwrap();
                    if message["method"] == "close_test" {
                        let _ = socket.close(None).await;
                        return;
                    }
                    if message.get("method").is_some() && message.get("id").is_some() {
                        let result = if message["method"] == "initialize" {
                            json!({"platformFamily":"fixture","experimental":message["params"]["capabilities"]["experimentalApi"]})
                        } else {
                            message["params"].clone()
                        };
                        socket
                            .send(Message::Text(
                                json!({"id":message["id"],"result":result})
                                    .to_string()
                                    .into(),
                            ))
                            .await
                            .unwrap();
                    }
                }
                Message::Ping(payload) => {
                    let _ = socket.send(Message::Pong(payload)).await;
                }
                Message::Close(_) => {
                    let _ = socket.close(None).await;
                    return;
                }
                _ => {}
            }
        }
    }

    #[cfg(unix)]
    fn private_test_directory() -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("codex-mesh-transport-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    #[tokio::test]
    async fn rejects_unsafe_network_urls_and_missing_auth_before_connecting() {
        for endpoint in [
            "ws://192.0.2.1:9",
            "http://127.0.0.1:9",
            "wss://user:secret@example.invalid/",
            "wss://example.invalid/#fragment",
        ] {
            assert!(validate_network_endpoint(endpoint).is_err());
        }
        for endpoint in ["ws://127.0.0.1:9", "ws://[::1]:9", "wss://example.invalid/"] {
            assert!(validate_network_endpoint(endpoint).is_ok());
        }
        let error = match AppServer::connect("ws://127.0.0.1:9", None).await {
            Ok(_) => panic!("unauthenticated endpoint unexpectedly accepted"),
            Err(error) => error,
        };
        assert!(
            error
                .to_string()
                .contains("requires a private bearer token")
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_rendezvous_attachment_disconnect_does_not_stop_external_runtime() {
        use std::os::unix::fs::PermissionsExt;
        let directory = private_test_directory();
        let physical = directory.join("actual.sock");
        let advertised = directory.join("advertised.sock");
        let listener = tokio::net::UnixListener::bind(&physical).unwrap();
        std::fs::set_permissions(&physical, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&physical, &advertised).unwrap();
        let fixture = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    fixture_connection(tokio_tungstenite::accept_async(stream).await.unwrap())
                        .await;
                });
            }
        });
        let endpoint = format!("unix://{}", advertised.display());
        let (first, _requests) = AppServer::connect(&endpoint, None).await.unwrap();
        assert_eq!(first.initialization()["experimental"], true);
        assert_eq!(
            first
                .call("echo", json!({"threadId":"original-native-id"}))
                .await
                .unwrap()["threadId"],
            "original-native-id"
        );
        first.shutdown().await.unwrap();
        // Closing the Mesh frontend must leave the independently owned runtime
        // serving another initialized client with the same native protocol.
        let (second, _requests) = AppServer::connect(&endpoint, None).await.unwrap();
        assert_eq!(
            second.call("echo", json!({"alive":true})).await.unwrap()["alive"],
            true
        );
        assert!(
            tokio::time::timeout(Duration::from_secs(2), second.call("close_test", json!({})))
                .await
                .unwrap()
                .is_err()
        );
        assert!(second.is_closed());
        second.shutdown().await.unwrap();
        fixture.abort();
        let _ = fixture.await;
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_socket_auth_rejects_public_directories_and_socket_modes() {
        use std::os::unix::fs::PermissionsExt;
        let directory = private_test_directory();
        let path = directory.join("server.sock");
        let _listener = tokio::net::UnixListener::bind(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(private_unix_socket(&path).is_ok());
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(private_unix_socket(&path).is_err());
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert!(private_unix_socket(&path).is_err());
        assert!(private_unix_socket(Path::new("relative.sock")).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn loopback_websocket_uses_private_bearer_and_keeps_runtime_independent() {
        use std::os::unix::fs::PermissionsExt;
        let directory = private_test_directory();
        let token_file = directory.join("fixture.token");
        // Public test fixture value; unrelated to generated deployment tokens.
        let token = "fixture-token-not-a-production-credential";
        std::fs::write(&token_file, format!("{token}\n")).unwrap();
        std::fs::set_permissions(&token_file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(private_bearer(&token_file).is_err());
        std::fs::set_permissions(&token_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = directory.join("symlink.token");
        std::os::unix::fs::symlink(&token_file, &link).unwrap();
        assert!(private_bearer(&link).is_err());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let fixture = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let socket = tokio_tungstenite::accept_hdr_async(stream,
                        |request: &tokio_tungstenite::tungstenite::handshake::server::Request, response: tokio_tungstenite::tungstenite::handshake::server::Response| {
                            assert_eq!(request.headers()["Authorization"], format!("Bearer {token}"));
                            Ok(response)
                        }).await.unwrap();
                    fixture_connection(socket).await;
                });
            }
        });
        let (first, _requests) = AppServer::connect(&endpoint, Some(&token_file))
            .await
            .unwrap();
        assert_eq!(
            first.call("echo", json!({"native":true})).await.unwrap()["native"],
            true
        );
        first.shutdown().await.unwrap();
        let (second, _requests) = AppServer::connect(&endpoint, Some(&token_file))
            .await
            .unwrap();
        second.shutdown().await.unwrap();
        fixture.abort();
        let _ = fixture.await;
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Opt-in genuine native/model integration, not part of the fixture suite.
    /// This starts only a new private project server, never a default daemon.
    #[cfg(unix)]
    #[tokio::test]
    #[ignore = "requires CODEX_MESH_NATIVE_BIN and normal machine-local Codex authentication"]
    async fn real_native_shared_endpoint_preserves_original_loaded_thread() -> Result<()> {
        use sha2::{Digest, Sha256};
        let executable = std::env::var("CODEX_MESH_NATIVE_BIN")
            .context("set CODEX_MESH_NATIVE_BIN to an installed native Codex executable")?;
        let directory = private_test_directory();
        let socket_path = directory.join("native.sock");
        let workspace = directory.join("workspace");
        std::fs::create_dir(&workspace)?;
        let endpoint = format!("unix://{}", socket_path.display());
        let mut runtime = Command::new(&executable)
            .args(["app-server", "--listen", &endpoint])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("start separate project-owned native shared runtime")?;
        let runtime_pid = runtime.id().context("native runtime PID missing")?;
        for _ in 0..200 {
            anyhow::ensure!(
                runtime.try_wait()?.is_none(),
                "project-owned native runtime exited before endpoint readiness"
            );
            if private_unix_socket(&socket_path).is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let (original_client, mut original_requests) = AppServer::connect(&endpoint, None).await?;
        let mut events = original_client.subscribe();
        let nonce = format!("MESH_EXISTING_HISTORY_{}", uuid::Uuid::new_v4());
        let started = original_client
            .call(
                "thread/start",
                json!({
                    "cwd":workspace,"sandbox":"read-only","approvalPolicy":"on-request",
                    "approvalsReviewer":"user","config":{"model_reasoning_effort":"low"}
                }),
            )
            .await?;
        let id = started["thread"]["id"]
            .as_str()
            .context("native original thread ID missing")?
            .to_string();
        let name = format!("Mesh original shared endpoint {}", uuid::Uuid::new_v4());
        original_client
            .call("thread/name/set", json!({"threadId":id,"name":name}))
            .await?;
        let turn = original_client.call("turn/start", json!({"threadId":id,"input":[{"type":"text","text":format!("Reply exactly {nonce}. Do not call tools, inspect files, run shell commands or create subagents.")}]})).await?;
        let turn_id = turn["turn"]["id"].clone();
        let completed = tokio::time::timeout(Duration::from_secs(180), async {
            loop {
                tokio::select! {
                    event = events.recv() => {
                        let event = event.context("native integration event stream ended")?;
                        if event["method"] == "turn/completed" && event["params"]["threadId"] == id && event["params"]["turn"]["id"] == turn_id {
                            return Ok::<Value, anyhow::Error>(event["params"]["turn"].clone());
                        }
                    }
                    request = original_requests.recv() => {
                        let request = request.context("native request channel ended")?;
                        if matches!(request["method"].as_str(),Some("item/commandExecution/requestApproval"|"item/fileChange/requestApproval")) {
                            original_client.respond(request["id"].clone(),json!({"decision":"decline"})).await?;
                        } else {
                            original_client.respond_error(request["id"].clone(),-32601,"native integration probe does not authorize this request").await?;
                        }
                    }
                }
            }
        }).await.context("original native turn observation timed out; never retry the turn blindly")??;
        anyhow::ensure!(
            completed["status"] == "completed",
            "original native model turn did not complete"
        );
        let before = original_client
            .call("thread/read", json!({"threadId":id,"includeTurns":true}))
            .await?;
        let original_history = serde_json::to_vec(&before["thread"]["turns"])?;
        let original_hash = format!("{:x}", Sha256::digest(&original_history));
        // This second frontend attaches to the same already running backend. It
        // neither copies a history nor starts/resumes another runtime process.
        let (mesh_frontend, _requests) = AppServer::connect(&endpoint, None).await?;
        let loaded = mesh_frontend.call("thread/loaded/list", json!({})).await?;
        anyhow::ensure!(
            loaded["data"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|value| value == &id)),
            "original thread not loaded in attached backend"
        );
        let after = mesh_frontend
            .call("thread/read", json!({"threadId":id,"includeTurns":true}))
            .await?;
        anyhow::ensure!(
            after["thread"]["id"] == id
                && after["thread"]["name"] == name
                && after["thread"]["cwd"] == json!(workspace),
            "native identity/name/cwd changed during attachment"
        );
        anyhow::ensure!(
            serde_json::to_vec(&after["thread"]["turns"])? == original_history,
            "native history changed during attachment"
        );
        let resumed = mesh_frontend
            .call("thread/resume", json!({"threadId":id}))
            .await?;
        anyhow::ensure!(
            resumed["thread"]["id"] == id
                && serde_json::to_vec(&resumed["thread"]["turns"])? == original_history,
            "shared resume changed original ID/history"
        );
        anyhow::ensure!(
            resumed["approvalPolicy"] == started["approvalPolicy"]
                && resumed["sandbox"] == started["sandbox"],
            "shared resume changed native safety policy"
        );
        mesh_frontend.shutdown().await?;
        anyhow::ensure!(
            runtime.try_wait()?.is_none() && runtime.id() == Some(runtime_pid),
            "Mesh frontend shutdown stopped the external runtime"
        );
        let still_original = original_client
            .call("thread/read", json!({"threadId":id,"includeTurns":true}))
            .await?;
        anyhow::ensure!(
            serde_json::to_vec(&still_original["thread"]["turns"])? == original_history,
            "original client lost history after Mesh frontend closed"
        );
        original_client.shutdown().await?;
        let (third, _requests) = AppServer::connect(&endpoint, None).await?;
        let final_read = third
            .call("thread/read", json!({"threadId":id,"includeTurns":true}))
            .await?;
        anyhow::ensure!(
            serde_json::to_vec(&final_read["thread"]["turns"])? == original_history,
            "closing all clients stopped or changed external session history"
        );
        third.shutdown().await?;
        println!(
            "{}",
            json!({
                "kind":"genuine native existing shared endpoint","mock":false,"threadId":id,
                "nativeRuntimePid":runtime_pid,"completedOriginalModelTurn":true,
                "originalHistorySha256":original_hash,"loadedBeforeMeshFrontend":true,
                "idNameCwdHistoryPreserved":true,"safetyPolicyPreserved":true,
                "externalRuntimeSurvivesClientShutdown":true,"allClientsReconnectSameHistory":true,
                "meshToolsAttached":false
            })
        );
        // Only the test owns this runtime; all its harmless turns are terminal.
        runtime
            .kill()
            .await
            .context("clean up owned native integration runtime")?;
        std::fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[tokio::test]
    async fn demultiplexes_colliding_server_ids_and_reordered_responses() {
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (first_tx, first_rx) = oneshot::channel();
        let (second_tx, second_rx) = oneshot::channel();
        pending.lock().unwrap().insert("\"one\"".into(), first_tx);
        pending.lock().unwrap().insert("\"two\"".into(), second_tx);
        let (events, mut events_rx) = broadcast::channel(8);
        let (requests, mut requests_rx) = mpsc::channel(8);
        let input = concat!(
            "{\"id\":\"two\",\"result\":2}\n",
            "{\"id\":\"one\",\"method\":\"item/tool/call\",\"params\":{\"threadId\":\"native-thread\"}}\n",
            "{\"method\":\"turn/completed\",\"params\":{}}\n",
            "{\"id\":\"one\",\"result\":1}\n"
        );
        read_messages(input.as_bytes(), &pending, &events, requests)
            .await
            .unwrap();
        assert_eq!(first_rx.await.unwrap().unwrap(), json!(1));
        assert_eq!(second_rx.await.unwrap().unwrap(), json!(2));
        assert_eq!(
            requests_rx.recv().await.unwrap()["params"]["threadId"],
            "native-thread"
        );
        assert_eq!(events_rx.recv().await.unwrap()["method"], "turn/completed");
    }

    #[tokio::test]
    async fn rejects_truncated_or_oversized_frames() {
        assert!(read_frame(&mut b"{\"id\":1}".as_slice()).await.is_err());
        let bytes = vec![b'x'; MAX_FRAME_BYTES + 1];
        assert!(read_frame(&mut bytes.as_slice()).await.is_err());
    }

    #[test]
    fn cancellation_removes_pending_call() {
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (sender, _) = oneshot::channel();
        pending.lock().unwrap().insert("id".into(), sender);
        drop(PendingCall {
            pending: pending.clone(),
            key: "id".into(),
        });
        assert!(pending.lock().unwrap().is_empty());
    }
}
