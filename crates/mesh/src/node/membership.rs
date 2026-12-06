use super::*;

pub(super) fn snapshot(db: &Connection) -> Result<Value> {
    let mut query = db.prepare(
        "SELECT session_id,joined,json_extract(agent,'$.membership_status') FROM sessions",
    )?;
    let records = query
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let sessions: Vec<Value> = records
        .iter()
        .filter(|(_, joined, _)| *joined)
        .map(|(id, _, _)| json!({"session_id":id}))
        .collect();
    Ok(json!({
        "enrolled_count":sessions.len(),
        "archived_count":records.iter().filter(|(_, joined, status)| !joined && status.as_deref()==Some("archived")).count(),
        "left_count":records.iter().filter(|(_, joined, status)| !joined && status.as_deref()==Some("left")).count(),
        "sessions":sessions,
    }))
}

pub(super) fn leave(db: &Connection, id: &str) -> Result<Value> {
    let stored: Option<(String, bool)> = db
        .query_row(
            "SELECT agent,joined FROM sessions WHERE session_id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((stored, joined)) = stored else {
        return Ok(json!({"session_id":id,"membership_status":"left","already_left":true}));
    };
    let mut agent: Value = serde_json::from_str(&stored)?;
    if !joined && agent["membership_status"] != "archived" {
        return Ok(json!({"session_id":id,"membership_status":"left","already_left":true}));
    }
    agent["membership_status"] = json!("left");
    db.execute(
        "UPDATE sessions SET joined=0,agent=?2 WHERE session_id=?1",
        params![id, agent.to_string()],
    )?;
    Ok(json!({"session_id":id,"membership_status":"left"}))
}

fn owned_path(path: &Path, directory: bool) -> Result<()> {
    ensure!(path.is_absolute(), "Node state paths must be absolute");
    let metadata = std::fs::symlink_metadata(path)?;
    ensure!(
        if directory {
            metadata.is_dir()
        } else {
            metadata.is_file()
        },
        "Node state path has an unexpected type"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ensure!(
            metadata.uid() == unsafe { libc::geteuid() },
            "Node state must be owned by this user"
        );
        if directory {
            ensure!(
                metadata.permissions().mode() & 0o077 == 0,
                "Node state directory must be private"
            );
        }
    }
    Ok(())
}

pub async fn inspect(config_path: &Path, check_idle: bool) -> Result<Value> {
    owned_path(config_path, false)?;
    validate_private_file(config_path)?;
    let config: NodeConfig = serde_json::from_slice(&std::fs::read(config_path)?)?;
    owned_path(&config.state_dir, true)?;
    let database = config.state_dir.join("node.sqlite");
    owned_path(&database, false)?;
    let db = Connection::open_with_flags(database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut report = snapshot(&db)?;
    drop(db);
    report["node_id"] = json!(config.node_id);
    report["state_dir"] = json!(config.state_dir);
    if check_idle {
        let sessions = report["sessions"].as_array_mut().unwrap();
        if !sessions.is_empty() {
            let endpoint = config
                .app_server_endpoint
                .as_deref()
                .context("Idle verification requires the owning native daemon endpoint")?;
            let (app, _requests) = tokio::time::timeout(
                Duration::from_secs(5),
                AppServer::connect(endpoint, config.app_server_token_file.as_deref()),
            )
            .await
            .context("Owning daemon connection timed out")??;
            let statuses = futures_util::future::join_all(sessions.iter().map(|session| {
                let app = app.clone();
                let id = session["session_id"].clone();
                async move {
                    let response = app
                        .call_with_timeout(
                            "thread/read",
                            json!({"threadId":id,"includeTurns":false}),
                            Duration::from_secs(3),
                        )
                        .await;
                    match response {
                        Ok(response) if response["thread"]["id"] == id => {
                            match response["thread"]["status"]["type"].as_str() {
                                Some("idle" | "notLoaded") => "idle",
                                Some("active") => "active",
                                _ => "unverified",
                            }
                        }
                        _ => "unverified",
                    }
                }
            }))
            .await;
            app.shutdown().await?;
            for (session, status) in sessions.iter_mut().zip(statuses) {
                session["native_status"] = json!(status);
            }
        }
        report["idle"] = json!(
            report["sessions"]
                .as_array()
                .unwrap()
                .iter()
                .all(|session| session["native_status"] == "idle")
        );
    }
    Ok(report)
}

async fn reset_rpc<S>(socket: &mut S, method: &str, params: Value) -> Result<Value>
where
    S: futures_util::Sink<
            tokio_tungstenite::tungstenite::Message,
            Error = tokio_tungstenite::tungstenite::Error,
        > + futures_util::Stream<
            Item = std::result::Result<
                tokio_tungstenite::tungstenite::Message,
                tokio_tungstenite::tungstenite::Error,
            >,
        > + Unpin,
{
    let id = Uuid::new_v4().to_string();
    socket
        .send(Message::Text(
            json!({"id":id,"method":method,"params":params})
                .to_string()
                .into(),
        ))
        .await?;
    loop {
        let frame = socket
            .next()
            .await
            .context("Hub disconnected during Node reset")??;
        if let Message::Text(text) = frame {
            let response: Value = serde_json::from_str(&text)?;
            if response["id"] == id {
                ensure!(
                    response.get("error").is_none(),
                    "Hub rejected Node membership reset"
                );
                return Ok(response["result"].clone());
            }
        } else if let Message::Ping(payload) = frame {
            socket.send(Message::Pong(payload)).await?;
        }
    }
}

pub async fn reconcile_hub(
    config: &Path,
    hub: &str,
    token_file: &Path,
    node_id: &str,
) -> Result<()> {
    validate_url(hub)?;
    validate_private_file(token_file)?;
    Uuid::parse_str(node_id)?;
    let membership = inspect(config, true).await?;
    ensure!(
        membership["idle"] == true,
        "Native sessions must be idle before Node reset"
    );
    if membership["sessions"].as_array().unwrap().is_empty() {
        return Ok(());
    }
    let state_dir = membership["state_dir"]
        .as_str()
        .context("Missing local Node state directory")?;
    let lock_path = Path::new(state_dir).join("node.lock");
    owned_path(&lock_path, false)?;
    let state_lock = std::fs::OpenOptions::new().write(true).open(lock_path)?;
    state_lock
        .try_lock()
        .context("Managed Node must stop before Hub membership reset")?;
    let token = std::fs::read_to_string(token_file)?;
    let endpoint = format!(
        "{}/v1/node",
        hub.trim_end_matches('/')
            .replace("https://", "wss://")
            .replace("http://", "ws://")
    );
    let mut request = endpoint.into_client_request()?;
    request
        .headers_mut()
        .insert("Authorization", format!("Bearer {}", token.trim()).parse()?);
    tokio::time::timeout(Duration::from_secs(20), async {
        let (mut socket, _) = tokio_tungstenite::connect_async(request).await?;
        let result = async {
            for session in membership["sessions"].as_array().unwrap() {
                let id = session["session_id"]
                    .as_str()
                    .context("Invalid enrolled native ID")?;
                let mut offset = 0;
                loop {
                    let page = reset_rpc(
                        &mut socket,
                        "mesh.list_agents",
                        json!({"search":id,"limit":500,"offset":offset}),
                    )
                    .await?;
                    let agents = page["agents"]
                        .as_array()
                        .context("Invalid Hub member list")?;
                    if agents
                        .iter()
                        .any(|agent| agent["session_id"] == id && agent["node_id"] == node_id)
                    {
                        reset_rpc(&mut socket, "mesh.leave", json!({"session_id":id})).await?;
                        break;
                    }
                    offset += agents.len() as u64;
                    if offset >= page["total"].as_u64().context("Invalid Hub member count")? {
                        break;
                    }
                    ensure!(!agents.is_empty(), "Incomplete Hub member list");
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        let _ = socket.close(None).await;
        result
    })
    .await
    .context("Hub membership reset timed out; rerun setup --reset-node")??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_and_archived_records_do_not_block_upgrade_and_leave_is_idempotent() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE sessions(session_id TEXT PRIMARY KEY,agent TEXT NOT NULL,joined INTEGER NOT NULL);").unwrap();
        for (id, joined, status) in [
            ("joined", true, "joined"),
            ("archived", false, "archived"),
            ("left", false, "left"),
        ] {
            db.execute(
                "INSERT INTO sessions VALUES(?1,?2,?3)",
                params![
                    id,
                    json!({"session_id":id,"membership_status":status}).to_string(),
                    joined
                ],
            )
            .unwrap();
        }
        assert_eq!(snapshot(&db).unwrap()["enrolled_count"], 1);
        leave(&db, "joined").unwrap();
        leave(&db, "archived").unwrap();
        assert_eq!(leave(&db, "joined").unwrap()["already_left"], true);
        assert_eq!(leave(&db, "unknown").unwrap()["already_left"], true);
        let report = snapshot(&db).unwrap();
        assert_eq!(report["enrolled_count"], 0);
        assert_eq!(report["left_count"], 3);
        assert_eq!(report["archived_count"], 0);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn idle_verification_reads_only_explicit_membership_metadata_and_fails_closed() {
        use futures_util::{SinkExt, StreamExt};
        use std::os::unix::fs::PermissionsExt;
        use tokio_tungstenite::tungstenite::Message;

        for status in ["idle", "notLoaded", "active", "systemError", "mismatched"] {
            let root = std::env::temp_dir().join(format!("mesh-membership-{}", Uuid::new_v4()));
            std::fs::create_dir(&root).unwrap();
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
            let state_dir = root.join("state");
            std::fs::create_dir(&state_dir).unwrap();
            std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let database = state_dir.join("node.sqlite");
            let db = Connection::open(&database).unwrap();
            db.execute_batch("CREATE TABLE sessions(session_id TEXT PRIMARY KEY,agent TEXT NOT NULL,joined INTEGER NOT NULL);").unwrap();
            let joined_id = Uuid::new_v4().to_string();
            for (id, joined, membership) in [
                (&joined_id, true, "joined"),
                (&Uuid::new_v4().to_string(), false, "left"),
                (&Uuid::new_v4().to_string(), false, "archived"),
            ] {
                db.execute(
                    "INSERT INTO sessions VALUES(?1,?2,?3)",
                    params![
                        id,
                        json!({"membership_status":membership}).to_string(),
                        joined
                    ],
                )
                .unwrap();
            }
            drop(db);
            let socket = root.join("daemon.sock");
            let listener = tokio::net::UnixListener::bind(&socket).unwrap();
            std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600)).unwrap();
            let config_path = root.join("node.json");
            std::fs::write(&config_path, json!({"node_id":Uuid::new_v4(),"node_name":"fixture","hub_url":"ws://127.0.0.1:1","token_file":root.join("unused.token"),"state_dir":state_dir,"app_server_endpoint":format!("unix://{}",socket.display())}).to_string()).unwrap();
            std::fs::set_permissions(&config_path, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert_eq!(
                inspect(&config_path, false).await.unwrap()["enrolled_count"],
                1
            );
            let server = tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = tokio_tungstenite::accept_async(stream).await.unwrap();
                let mut reads = 0;
                while let Some(Ok(frame)) = stream.next().await {
                    match frame {
                        Message::Text(text) => {
                            let request: Value = serde_json::from_str(&text).unwrap();
                            let result = match request["method"].as_str().unwrap() {
                                "initialize" => json!({"userAgent":"membership-fixture"}),
                                "initialized" => continue,
                                "thread/read" => {
                                    assert_eq!(
                                        request["params"],
                                        json!({"threadId":joined_id,"includeTurns":false})
                                    );
                                    reads += 1;
                                    json!({"thread":{"id":if status=="mismatched" {"other"} else {&joined_id},"status":{"type":status}}})
                                }
                                method => panic!("Unexpected native method {method}"),
                            };
                            stream
                                .send(Message::Text(
                                    json!({"id":request["id"],"result":result})
                                        .to_string()
                                        .into(),
                                ))
                                .await
                                .unwrap();
                        }
                        Message::Close(_) => break,
                        _ => {}
                    }
                }
                assert_eq!(reads, 1);
            });
            let report = inspect(&config_path, true).await.unwrap();
            assert_eq!(report["idle"], matches!(status, "idle" | "notLoaded"));
            server.await.unwrap();
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
