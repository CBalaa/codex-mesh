//! Read-only cluster overview independent of any patched/native TUI launcher.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, time::Duration};

pub async fn agents(hub: &str, token_file: &Path, as_json: bool) -> Result<()> {
    crate::node::validate_url(hub)?;
    crate::node::validate_private_file(token_file)?;
    let token = std::fs::read_to_string(token_file)?;
    let values = list_agents(hub, token.trim()).await?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&values)?);
    } else {
        print!("{}", render(&values));
    }
    Ok(())
}

async fn list_agents(hub: &str, token: &str) -> Result<Vec<Value>> {
    let mut endpoint = reqwest::Url::parse(hub)?;
    let scheme = if matches!(endpoint.scheme(), "https" | "wss") {
        "https"
    } else {
        "http"
    };
    endpoint
        .set_scheme(scheme)
        .map_err(|()| anyhow::anyhow!("invalid Hub scheme"))?;
    endpoint.set_path("/v1/rpc");
    endpoint.set_query(None);
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(15))
        .build()?;
    let mut result = BTreeMap::new();
    let mut offset = 0;
    loop {
        let response: Value = client.post(endpoint.clone()).bearer_auth(token)
            .json(&json!({"id":"overview","method":"mesh.list_agents","params":{"offset":offset,"limit":500}}))
            .send().await?.error_for_status()?.json().await?;
        if let Some(error) = response.get("error") {
            anyhow::bail!(
                "Hub rejected agent query: {}",
                error["message"].as_str().unwrap_or("unknown error")
            );
        }
        let page = response["result"]["agents"]
            .as_array()
            .context("invalid Hub agent list")?;
        let total = response["result"]["total"]
            .as_u64()
            .context("missing Hub agent count")?;
        for agent in page {
            let id = agent["session_id"]
                .as_str()
                .context("missing native session ID")?;
            result.insert(id.to_owned(), agent.clone());
        }
        offset += page.len() as u64;
        if offset >= total || page.is_empty() {
            break;
        }
        ensure!(
            offset < 100_000,
            "agent list changed or exceeded overview capacity; query again"
        );
    }
    Ok(result.into_values().collect())
}

fn cell(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or("-")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

fn render(agents: &[Value]) -> String {
    let mut output = String::from("NODE\tAGENT\tTHREAD ID\tSTATE\tCONNECTION\tWORKDIR\n");
    for agent in agents {
        let row = [
            "node_name",
            "name",
            "session_id",
            "task_status",
            "connection_status",
            "cwd",
        ]
        .map(|key| cell(&agent[key]));
        output.push_str(&row.join("\t"));
        output.push('\n');
    }
    output.push_str(&format!("{} enrolled agent(s)\n", agents.len()));
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http::HeaderMap, routing::post};

    #[tokio::test]
    async fn overview_follows_pages_and_preserves_native_paths() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/v1/rpc", post(|headers: HeaderMap, Json(request): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer overview-test");
            assert_eq!(request["method"], "mesh.list_agents");
            let offset = request["params"]["offset"].as_u64().unwrap();
            let agents = if offset == 0 {
                (0..500).map(|i| json!({"session_id":format!("thread-{i:04}"),"cwd":"/native/path"})).collect::<Vec<_>>()
            } else {
                assert_eq!(offset, 500);
                vec![json!({"session_id":"thread-0500","cwd":"/native/path"})]
            };
            Json(json!({"result":{"agents":agents,"total":501}}))
        }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let agents = list_agents(&format!("ws://{address}"), "overview-test")
            .await
            .unwrap();
        assert_eq!(agents.len(), 501);
        assert!(agents.iter().all(|a| a["cwd"] == "/native/path"));
        server.abort();
    }

    #[test]
    fn peer_text_cannot_inject_terminal_controls_or_columns() {
        let row = json!({"node_name":"host","name":"hello\u{001b}[2J\n\tworld","session_id":"native-id","cwd":"/native/path"});
        let output = render(&[row]);
        assert!(!output.contains('\u{001b}'));
        assert_eq!(output.lines().count(), 3);
        assert_eq!(output.lines().nth(1).unwrap().split('\t').count(), 6);
        assert!(output.contains("/native/path"));
    }
}
