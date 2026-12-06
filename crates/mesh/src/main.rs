mod accounts;
mod appserver;
mod artifacts;
#[allow(
    dead_code,
    reason = "App Server bridge retained for future native clients"
)]
mod bridge;
mod capabilities;
mod credentials;
mod daemon;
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
    DaemonCheck {
        #[arg(long)]
        socket: PathBuf,
    },
    /// Inspect explicit local Mesh membership without reading native history.
    NodeState {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        check_idle: bool,
    },
    /// Reconcile only known local memberships after stopping the managed Node.
    NodeResetHub {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        hub: String,
        #[arg(long)]
        token_file: PathBuf,
        #[arg(long)]
        node_id: String,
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
        Command::DaemonCheck { socket } => {
            let report = daemon::inspect(&socket).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            anyhow::ensure!(
                report["ok"] == true,
                "required Codex daemon interfaces failed verification"
            );
            Ok(())
        }
        Command::NodeState { config, check_idle } => {
            let report = node::membership::inspect(&config, check_idle).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Command::NodeResetHub {
            config,
            hub,
            token_file,
            node_id,
        } => node::membership::reconcile_hub(&config, &hub, &token_file, &node_id).await,
        Command::Hub {
            bind,
            database,
            credentials,
            public_url,
        } => hub::run(bind, database, credentials, public_url).await,
        Command::Node { config } => node::run(config).await,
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
