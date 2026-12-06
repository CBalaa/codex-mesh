use crate::appserver::{AppServer, RpcError};
use anyhow::{Context, Result};
use futures_util::future::join_all;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

const REQUIRED_METHODS: &[&str] = &[
    "thread/loaded/list",
    "thread/read",
    "thread/resume",
    "thread/start",
    "thread/name/set",
    "thread/queue/add",
    "thread/queue/start",
    "turn/start",
    "turn/steer",
    "turn/interrupt",
];

fn probe_status(error: &Value) -> &'static str {
    let code = error["code"].as_i64();
    let message = error["message"].as_str().unwrap_or("");
    if code == Some(-32601) || (code == Some(-32600) && message.contains("unknown variant")) {
        "unsupported"
    } else if matches!(code, Some(-32600 | -32602))
        && message.contains("invalid type: boolean")
        && (message.contains("expected struct") || message.contains("expected map"))
    {
        "supported"
    } else {
        "unverified"
    }
}

async fn probe(app: &AppServer) -> Value {
    let checks = join_all(REQUIRED_METHODS.iter().map(|method| async move {
        let response = app
            .call_with_timeout(method, json!(false), Duration::from_secs(3))
            .await;
        let status = match response {
            Err(error) => error
                .downcast_ref::<RpcError>()
                .map(|error| probe_status(&error.error))
                .unwrap_or("unverified"),
            Ok(_) => "unverified",
        };
        json!({"method":method,"ok":status=="supported","status":status})
    }))
    .await;
    json!({
        "ok":checks.iter().all(|check|check["ok"]==true),
        "user_agent":app.initialization()["userAgent"],
        "checks":checks,
    })
}

pub async fn inspect(socket: &Path) -> Result<Value> {
    anyhow::ensure!(socket.is_absolute(), "daemon socket must be absolute");
    let endpoint = format!("unix://{}", socket.display());
    let (app, _requests) =
        tokio::time::timeout(Duration::from_secs(10), AppServer::connect(&endpoint, None))
            .await
            .context("daemon capability connection timed out")??;
    let report = probe(&app).await;
    app.shutdown().await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn only_recognized_parameter_rejections_confirm_support() {
        for code in [-32600, -32602] {
            assert_eq!(
                probe_status(
                    &json!({"code":code,"message":"Invalid request: invalid type: boolean `false`, expected struct ThreadQueueAddParams"})
                ),
                "supported"
            );
        }
        for error in [
            json!({"code":-32601,"message":"Method not found"}),
            json!({"code":-32600,"message":"Invalid request: unknown variant `thread/queue/add`, expected `initialize`"}),
        ] {
            assert_eq!(probe_status(&error), "unsupported");
        }
        for error in [
            json!({"code":-32600,"message":"Server is draining; retry after reconnecting"}),
            json!({"code":-32600,"message":"experimental API disabled"}),
            json!({"code":-32602,"message":"Invalid params"}),
            json!({"code":-32603,"message":"internal error"}),
            json!({"message":"App Server disconnected"}),
        ] {
            assert_eq!(probe_status(&error), "unverified");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_probe_never_submits_valid_session_requests() {
        use std::os::unix::fs::PermissionsExt;
        for missing in [None, Some(-32601), Some(-32600)] {
            let root = std::env::temp_dir().join(format!("mesh-probe-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&root).unwrap();
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
            let socket = root.join("daemon.sock");
            let listener = tokio::net::UnixListener::bind(&socket).unwrap();
            std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600)).unwrap();
            let server = tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = tokio_tungstenite::accept_async(stream).await.unwrap();
                let mut methods = Vec::new();
                while let Some(Ok(frame)) = stream.next().await {
                    match frame {
                        Message::Text(text) => {
                            let request: Value = serde_json::from_str(&text).unwrap();
                            let method = request["method"].as_str().unwrap();
                            let response = if method == "initialize" {
                                assert_eq!(
                                    request["params"]["capabilities"]["experimentalApi"],
                                    true
                                );
                                json!({"id":request["id"],"result":{"userAgent":"codex-fixture/99.0.0"}})
                            } else if method == "initialized" {
                                continue;
                            } else {
                                assert_eq!(request["params"], false);
                                methods.push(method.to_owned());
                                let error = match (method, missing) {
                                    ("thread/queue/add", Some(code)) => {
                                        json!({"code":code,"message":"Invalid request: unknown variant `thread/queue/add`"})
                                    }
                                    _ => {
                                        json!({"code":-32600,"message":"Invalid request: invalid type: boolean `false`, expected struct Params"})
                                    }
                                };
                                json!({"id":request["id"],"error":error})
                            };
                            stream
                                .send(Message::Text(response.to_string().into()))
                                .await
                                .unwrap();
                        }
                        Message::Close(_) => break,
                        Message::Ping(payload) => {
                            stream.send(Message::Pong(payload)).await.unwrap()
                        }
                        _ => {}
                    }
                }
                methods.sort();
                let mut expected = REQUIRED_METHODS.to_vec();
                expected.sort();
                assert_eq!(methods, expected);
            });
            let report = inspect(&socket).await.unwrap();
            assert_eq!(report["ok"], missing.is_none());
            assert_eq!(report["user_agent"], "codex-fixture/99.0.0");
            let failures: Vec<_> = report["checks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|check| check["ok"] == false)
                .collect();
            if missing.is_some() {
                assert_eq!(failures.len(), 1);
                assert_eq!(failures[0]["method"], "thread/queue/add");
                assert_eq!(failures[0]["status"], "unsupported");
            }
            server.await.unwrap();
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
