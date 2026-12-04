mod appserver;
mod bridge;
mod hub;
mod node;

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
    /// Authenticated metadata and session router (loopback only without TLS).
    Hub {
        #[arg(long, default_value = "127.0.0.1:9010")]
        bind: SocketAddr,
        #[arg(long)]
        database: PathBuf,
        #[arg(long)]
        credentials: PathBuf,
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
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Hub {
            bind,
            database,
            credentials,
        } => hub::run(bind, database, credentials).await,
        Command::Node { config } => node::run(config).await,
        Command::Tui {
            hub,
            token_file,
            node: target,
            node_only,
            codex,
            args,
        } => {
            node::validate_url(&hub)?;
            node::validate_private_file(&token_file)?;
            let token = std::fs::read_to_string(token_file)?;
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
            if !node_only {
                endpoint.query_pairs_mut().append_pair("global", "true");
            }
            let (local_address, bridge) =
                bridge::listen(endpoint.to_string(), token.trim().to_owned()).await?;
            let local_endpoint = format!("ws://{local_address}");
            let status = tokio::process::Command::new(codex)
                .args([
                    "--remote",
                    &local_endpoint,
                    "--remote-auth-token-env",
                    "CODEX_MESH_CLIENT_TOKEN",
                ])
                .args(args)
                .env("CODEX_MESH_CLIENT_TOKEN", token.trim())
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
    }
}
