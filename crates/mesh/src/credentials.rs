//! Local operator provisioning; secrets go only to private files, never arguments/output.
use anyhow::{Context, Result, bail, ensure};
use clap::Subcommand;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Subcommand)]
pub enum Command {
    /// Create/recover a credential. A running Hub reads new grants at authentication.
    Issue {
        #[arg(long)]
        credentials: PathBuf,
        #[arg(long)]
        token_file: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long, value_parser=["node", "client"])]
        role: String,
        #[arg(long)]
        node_id: Option<String>,
    },
}

fn private_parent(path: &Path) -> Result<()> {
    let parent = path.parent().context("file requires a parent directory")?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(parent)?;
    let metadata = std::fs::symlink_metadata(parent)?;
    ensure!(
        metadata.is_dir() && !metadata.file_type().is_symlink(),
        "private parent must be a real directory"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ensure!(
            metadata.uid() == unsafe { libc::geteuid() }
                && metadata.permissions().mode() & 0o077 == 0,
            "parent directory must be owned by this user and mode 0700"
        );
    }
    Ok(())
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Issue {
            credentials,
            token_file,
            name,
            role,
            node_id,
        } => {
            ensure!(
                !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
                "invalid credential name"
            );
            let credentials = std::path::absolute(credentials)?;
            let token_file = std::path::absolute(token_file)?;
            ensure!(
                credentials != token_file,
                "credentials and token file must differ"
            );
            private_parent(&credentials)?;
            private_parent(&token_file)?;
            let lock_path = credentials.with_extension("lock");
            ensure!(
                !lock_path.is_symlink(),
                "credential lock cannot be a symlink"
            );
            let mut options = OpenOptions::new();
            options.create(true).read(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let lock = options.open(lock_path)?;
            lock.try_lock()
                .context("credential provisioning already running")?;
            let mut data: Value = if credentials.exists() {
                ensure!(
                    !credentials.is_symlink(),
                    "credential file cannot be a symlink"
                );
                crate::node::validate_private_file(&credentials)?;
                serde_json::from_slice(&std::fs::read(&credentials)?)?
            } else {
                json!({"credentials":[]})
            };
            let entries = data["credentials"]
                .as_array_mut()
                .context("invalid credentials document")?;
            let existing = entries.iter().find(|e| e["name"] == name).cloned();
            let id = if role == "node" {
                let id = node_id
                    .or_else(|| {
                        existing
                            .as_ref()?
                            .get("node_id")?
                            .as_str()
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                Uuid::parse_str(&id).context("node-id must be UUID")?;
                Some(id)
            } else {
                ensure!(node_id.is_none(), "management client has no node ID");
                None
            };
            let token = if token_file.exists() {
                ensure!(!token_file.is_symlink(), "token file cannot be a symlink");
                crate::node::validate_private_file(&token_file)?;
                let token = std::fs::read_to_string(&token_file)?.trim().to_owned();
                ensure!(
                    (32..=256).contains(&token.len()),
                    "existing token length invalid"
                );
                token
            } else {
                let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
                let mut options = OpenOptions::new();
                options.create_new(true).write(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(&token_file)?;
                file.write_all(format!("{token}\n").as_bytes())?;
                file.sync_all()?;
                token
            };
            let grant = json!({"name":name,"role":role,"node_id":id,"token_sha256":format!("{:x}",Sha256::digest(token.as_bytes()))});
            if let Some(existing) = existing {
                ensure!(
                    existing == grant,
                    "credential name already exists with different identity/token/grants; use another name"
                );
            } else {
                if entries
                    .iter()
                    .any(|e| e["token_sha256"] == grant["token_sha256"])
                {
                    bail!("token already belongs to another credential");
                }
                entries.push(grant);
                let temp = credentials.with_extension(format!("new-{}", Uuid::new_v4()));
                let mut options = OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(&temp)?;
                file.write_all(&serde_json::to_vec_pretty(&data)?)?;
                file.sync_all()?;
                std::fs::rename(temp, &credentials)?;
            }
            println!(
                "{}",
                json!({"version":env!("CARGO_PKG_VERSION"),"role":role,"node_id":id,"token_file":token_file,"credentials":credentials,"hub_restart_required":false})
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provision_is_private_idempotent_and_does_not_replace_grants() {
        let root = std::env::temp_dir().join(format!("mesh-credentials-{}", Uuid::new_v4()));
        let file = root.join("grants.json");
        let token = root.join("node.token");
        let id = Uuid::new_v4().to_string();
        let issue = || Command::Issue {
            credentials: file.clone(),
            token_file: token.clone(),
            name: "node-one".into(),
            role: "node".into(),
            node_id: Some(id.clone()),
        };
        run(issue()).unwrap();
        let before = std::fs::read(&file).unwrap();
        let secret = std::fs::read(&token).unwrap();
        run(issue()).unwrap();
        assert_eq!(before, std::fs::read(&file).unwrap());
        assert_eq!(secret, std::fs::read(&token).unwrap());
        crate::node::validate_private_file(&file).unwrap();
        crate::node::validate_private_file(&token).unwrap();
        assert!(
            run(Command::Issue {
                credentials: file.clone(),
                token_file: root.join("different.token"),
                name: "node-one".into(),
                role: "node".into(),
                node_id: Some(id)
            })
            .is_err()
        );
        assert_eq!(before, std::fs::read(&file).unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
}
