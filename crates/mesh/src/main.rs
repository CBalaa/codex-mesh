mod appserver;
mod artifacts;
mod bridge;
mod capabilities;
mod credentials;
mod hub;
mod management;
mod mcp;
mod native_thread;
mod node;
mod web;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::Value;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Session-native Codex collaboration network")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Issue a private per-node or management credential (run on the Hub host).
    Credentials {
        #[command(subcommand)]
        command: credentials::Command,
    },
    /// Show all explicitly enrolled Agents across the cluster, without starting Codex.
    Agents {
        #[arg(long)]
        hub: String,
        #[arg(long)]
        token_file: PathBuf,
        /// Emit complete enrolled-Agent metadata as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Expose Mesh tools to ordinary Codex through a private local Node socket.
    Mcp {
        #[arg(long)]
        socket: PathBuf,
    },
    /// Authenticated metadata and session router (loopback only without TLS).
    Hub {
        #[arg(long, default_value = "127.0.0.1:9010")]
        bind: SocketAddr,
        #[arg(long)]
        database: PathBuf,
        #[arg(long)]
        credentials: PathBuf,
        /// External HTTPS origin used for browser node enrollment links.
        #[arg(long)]
        public_url: Option<String>,
    },
    /// Join this machine to a Hub, without exposing a local App Server port.
    Node {
        #[arg(long)]
        config: PathBuf,
    },
    /// Open the real Codex TUI through the authenticated Mesh App Server router.
    Tui {
        #[arg(long)]
        hub: String,
        #[arg(long)]
        token_file: PathBuf,
        #[arg(long)]
        node: String,
        /// Node identity of this terminal's machine, independent of the initial target.
        #[arg(long)]
        viewer_node: Option<String>,
        /// Restrict the native command center to the initial destination Node.
        #[arg(long)]
        node_only: bool,
        #[arg(long, default_value = "codex")]
        codex: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run native Codex locally; this path never contacts the Hub.
    Local {
        #[arg(long, default_value = "codex")]
        codex: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Operator RPC. Token is loaded from a private file, never a command argument.
    Rpc {
        #[arg(long)]
        hub: String,
        #[arg(long)]
        token_file: PathBuf,
        method: String,
        #[arg(default_value = "{}")]
        params: String,
    },
    /// Download one small file explicitly published by a Node operator.
    Artifact {
        #[arg(long)]
        hub: String,
        #[arg(long)]
        token_file: PathBuf,
        #[arg(long)]
        node: String,
        name: String,
        #[arg(long)]
        output: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Credentials { command } => credentials::run(command),
        Command::Agents {
            hub,
            token_file,
            json,
        } => management::agents(&hub, &token_file, json).await,
        Command::Mcp { socket } => mcp::run(socket).await,
        Command::Hub {
            bind,
            database,
            credentials,
            public_url,
        } => hub::run(bind, database, credentials, public_url).await,
        Command::Node { config } => node::run(config).await,
        Command::Tui {
            hub,
            token_file,
            node: target,
            viewer_node,
            node_only,
            codex,
            args,
        } => {
            node::validate_url(&hub)?;
            node::validate_private_file(&token_file)?;
            let token = std::fs::read_to_string(token_file)?;
            let viewer = viewer_node_id(&hub, token.trim(), viewer_node.as_deref()).await?;
            let mut endpoint = reqwest::Url::parse(&hub)?;
            let scheme = if matches!(endpoint.scheme(), "wss" | "https") {
                "wss"
            } else {
                "ws"
            };
            endpoint
                .set_scheme(scheme)
                .map_err(|()| anyhow::anyhow!("invalid endpoint scheme"))?;
            endpoint.set_path("/v1/app");
            endpoint
                .query_pairs_mut()
                .clear()
                .append_pair("node_id", &target);
            endpoint
                .query_pairs_mut()
                .append_pair("viewer_node_id", &viewer);
            if !node_only {
                endpoint.query_pairs_mut().append_pair("global", "true");
            }
            let (local_address, bridge) =
                bridge::listen(endpoint.to_string(), token.trim().to_owned()).await?;
            let local_endpoint = format!("ws://{local_address}");
            let existing_no_proxy = std::env::var("NO_PROXY")
                .or_else(|_| std::env::var("no_proxy"))
                .ok();
            let status = tokio::process::Command::new(codex)
                .args([
                    "--remote",
                    &local_endpoint,
                    "--remote-auth-token-env",
                    "CODEX_MESH_CLIENT_TOKEN",
                ])
                .args(args)
                .env("CODEX_MESH_CLIENT_TOKEN", token.trim())
                .env("CODEX_MESH_ROUTER", "1")
                .env(
                    "NO_PROXY",
                    bridge::loopback_no_proxy(existing_no_proxy.as_deref()),
                )
                .status()
                .await?;
            bridge.abort();
            anyhow::ensure!(status.success(), "native Codex exited with {status}");
            Ok(())
        }
        Command::Local { codex, args } => {
            let status = tokio::process::Command::new(codex)
                .args(args)
                .status()
                .await?;
            anyhow::ensure!(status.success(), "native Codex exited with {status}");
            Ok(())
        }
        Command::Rpc {
            hub,
            token_file,
            method,
            params,
        } => {
            node::validate_private_file(&token_file)?;
            node::validate_url(&hub)?;
            let token = std::fs::read_to_string(token_file)?;
            let params: Value = serde_json::from_str(&params).context("invalid JSON params")?;
            let response: Value = reqwest::Client::builder()
                .no_proxy()
                .build()?
                .post(format!("{}/v1/rpc", hub.trim_end_matches('/')))
                .bearer_auth(token.trim())
                .json(&serde_json::json!({"id":1,"method":method,"params":params}))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            println!("{}", serde_json::to_string_pretty(&response)?);
            anyhow::ensure!(response.get("error").is_none(), "Hub rejected RPC");
            Ok(())
        }
        Command::Artifact {
            hub,
            token_file,
            node: target,
            name,
            output,
        } => {
            use base64::Engine as _;
            use sha2::{Digest as _, Sha256};
            use std::io::Write as _;
            node::validate_url(&hub)?;
            node::validate_private_file(&token_file)?;
            let token = std::fs::read_to_string(token_file)?;
            let response:Value=reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(30)).build()?
                .post(format!("{}/v1/rpc",hub.trim_end_matches('/'))).bearer_auth(token.trim())
                .json(&serde_json::json!({"id":1,"method":"mesh.artifact_get","params":{"node_id":target,"name":name}}))
                .send().await?.error_for_status()?.json().await?;
            if let Some(error) = response.get("error") {
                anyhow::bail!(
                    "artifact request rejected: {}",
                    error["message"].as_str().unwrap_or("unknown error")
                );
            }
            let result = &response["result"];
            let encoded = result["data_base64"]
                .as_str()
                .context("artifact payload missing")?;
            anyhow::ensure!(
                encoded.len() <= 175_000 && result["name"] == name,
                "invalid artifact response"
            );
            let data = base64::engine::general_purpose::STANDARD.decode(encoded)?;
            anyhow::ensure!(
                data.len() <= 128 * 1024
                    && result["size_bytes"].as_u64() == Some(data.len() as u64)
                    && result["sha256"] == format!("{:x}", Sha256::digest(&data)),
                "artifact integrity verification failed"
            );
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.open(&output)?.write_all(&data)?;
            println!("Downloaded {} bytes to {}", data.len(), output.display());
            Ok(())
        }
    }
}

async fn viewer_node_id(hub: &str, token: &str, requested: Option<&str>) -> Result<String> {
    let mut endpoint = reqwest::Url::parse(hub)?;
    let scheme = if matches!(endpoint.scheme(), "wss" | "https") {
        "https"
    } else {
        "http"
    };
    endpoint
        .set_scheme(scheme)
        .map_err(|()| anyhow::anyhow!("invalid Hub scheme"))?;
    endpoint.set_path("/v1/rpc");
    endpoint.set_query(None);
    let response = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post(endpoint)
        .bearer_auth(token)
        .json(&serde_json::json!({"id":"viewer","method":"mesh.list_nodes","params":{}}))
        .send()
        .await;
    let nodes = match response {
        Ok(response) => response.json::<Value>().await.ok(),
        Err(_) => None,
    };
    let hostname = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    let viewer_home = std::env::var("HOME").unwrap_or_default();
    let matched = nodes
        .as_ref()
        .and_then(|v| v["result"].as_array())
        .into_iter()
        .flatten()
        .filter(|node| match requested {
            Some(query) => node["node_id"] == query || node["node_name"] == query,
            None => node["hostname"] == hostname.trim() && node["home_dir"] == viewer_home,
        })
        .collect::<Vec<_>>();
    if matched.len() == 1 {
        return Ok(matched[0]["node_id"].as_str().unwrap_or("").into());
    }
    if let Some(query) = requested {
        if uuid::Uuid::parse_str(query).is_ok() {
            return Ok(query.into());
        }
        anyhow::bail!("viewer Node name must resolve uniquely; use a persistent Node UUID");
    }
    // A terminal that is not a registered Node has no local cluster rows.
    Ok(String::new())
}
