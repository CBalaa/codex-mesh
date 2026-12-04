//! A single project-owned native Codex App Server with multiplexed JSON-RPC.
//!
//! The child inherits the machine's normal Codex configuration/authentication.
//! This module never opens credential files or attaches to an existing daemon.

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{broadcast, mpsc, oneshot};

const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
type Pending = Arc<Mutex<HashMap<String, oneshot::Sender<std::result::Result<Value, String>>>>>;

pub struct AppServer {
    stdin: tokio::sync::Mutex<Option<ChildStdin>>,
    child: tokio::sync::Mutex<Option<Child>>,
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
        let mut child = Command::new(codex)
            .args(["app-server", "--stdio"])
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
            stdin: tokio::sync::Mutex::new(Some(stdin)),
            child: tokio::sync::Mutex::new(Some(child)),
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
        let initialized = server
            .call(
                "initialize",
                json!({
                    "clientInfo": {"name":"codex-mesh", "version":env!("CARGO_PKG_VERSION")},
                    "capabilities": {"experimentalApi":true}
                }),
            )
            .await;
        match initialized {
            Ok(result) => {
                let _ = server.initialization.set(result);
            }
            Err(error) => {
                server.shutdown().await?;
                return Err(error.context("initialize native App Server"));
            }
        };
        server.notify("initialized", json!({})).await?;
        Ok((server, requests_rx))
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
        response.map_err(|error| anyhow!("App Server {method}: {error}"))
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
        bytes.push(b'\n');
        let mut stdin = self.stdin.lock().await;
        let stream = stdin.as_mut().context("App Server stdin closed")?;
        if let Err(error) = stream.write_all(&bytes).await {
            self.closed.store(true, Ordering::Release);
            fail_pending(&self.pending, "App Server input write failed".into());
            return Err(anyhow::Error::new(error).context("write App Server frame"));
        }
        stream.flush().await.context("flush App Server frame")
    }

    /// Stop only the child owned by this instance. Never affects installed daemons.
    pub async fn shutdown(&self) -> Result<()> {
        self.closed.store(true, Ordering::Release);
        self.stdin.lock().await.take();
        fail_pending(&self.pending, "App Server stopped by owning Node".into());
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
        let _ = sender.send(Err(reason.clone()));
    }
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
        if message.get("method").is_some() {
            if message.get("id").is_some() {
                requests
                    .send(message)
                    .await
                    .context("App Server request handler disconnected")?;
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
                    Err(error.to_string())
                } else if let Some(result) = message.get("result") {
                    Ok(result.clone())
                } else {
                    Err("response contained neither result nor error".into())
                };
                let _ = sender.send(response);
            }
        }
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
