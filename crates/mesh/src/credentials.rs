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
        #[arg(long)]
        account_id: Option<String>,
    },
    /// Allow an existing management credential to approve browser node enrollment.
    AllowNodeEnrollment {
        #[arg(long)]
        credentials: PathBuf,
        #[arg(long)]
        name: String,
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
            account_id,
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
            private_parent(&token_file)?;
            let _lock = credential_lock(&credentials)?;
            let mut data = read_document(&credentials)?;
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
            let account = account_id
                .or_else(|| {
                    existing
                        .as_ref()
                        .and_then(|entry| entry.get("account_id")?.as_str().map(str::to_owned))
                })
                .unwrap_or_else(|| crate::accounts::LEGACY_ACCOUNT.to_owned());
            crate::accounts::account_id(&account)?;
            let mut grant = json!({"account_id":account,"name":name,"role":role,"node_id":id,"token_sha256":format!("{:x}",Sha256::digest(token.as_bytes()))});
            if let Some(value) = existing
                .as_ref()
                .and_then(|entry| entry.get("can_enroll_nodes"))
            {
                grant["can_enroll_nodes"] = value.clone();
            }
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
                entries.push(grant.clone());
                write_document(&credentials, &data)?;
            }
            println!(
                "{}",
                json!({"version":env!("CARGO_PKG_VERSION"),"account_id":grant["account_id"],"role":role,"node_id":id,"token_file":token_file,"credentials":credentials,"hub_restart_required":false})
            );
            Ok(())
        }
        Command::AllowNodeEnrollment { credentials, name } => {
            let credentials = std::path::absolute(credentials)?;
            let _lock = credential_lock(&credentials)?;
            let mut data = read_document(&credentials)?;
            let entry = data["credentials"]
                .as_array_mut()
                .context("invalid credentials document")?
                .iter_mut()
                .find(|entry| entry["name"] == name)
                .context("credential name not found")?;
            ensure!(
                entry["role"] == "client",
                "only management client credentials may approve nodes"
            );
            entry["can_enroll_nodes"] = json!(true);
            write_document(&credentials, &data)?;
            println!(
                "{}",
                json!({"name":name,"can_enroll_nodes":true,"hub_restart_required":false})
            );
            Ok(())
        }
    }
}

fn credential_lock(credentials: &Path) -> Result<std::fs::File> {
    private_parent(credentials)?;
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
    crate::node::validate_private_file(&credentials.with_extension("lock"))?;
    lock.try_lock()
        .context("credential provisioning already running; retry")?;
    Ok(lock)
}

fn read_document(credentials: &Path) -> Result<Value> {
    if credentials.exists() {
        ensure!(
            !credentials.is_symlink(),
            "credential file cannot be a symlink"
        );
        crate::node::validate_private_file(credentials)?;
        Ok(serde_json::from_slice(&std::fs::read(credentials)?)?)
    } else {
        Ok(json!({"credentials":[]}))
    }
}

fn write_document(credentials: &Path, data: &Value) -> Result<()> {
    ensure!(
        data["credentials"]
            .as_array()
            .context("invalid credentials document")?
            .len()
            <= 256,
        "credential capacity reached (256); remove unused grants before enrollment"
    );
    let temp = credentials.with_extension(format!("new-{}", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(data)?)?;
        file.sync_all()?;
        std::fs::rename(&temp, credentials)?;
        if let Some(parent) = credentials.parent() {
            std::fs::File::open(parent)?.sync_all()?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}

pub(crate) fn revoke_node(credentials: &Path, account_id: &str, node_id: &str) -> Result<bool> {
    let _lock = credential_lock(credentials)?;
    let mut data = read_document(credentials)?;
    let entries = data["credentials"]
        .as_array_mut()
        .context("invalid credentials document")?;
    let before = entries.len();
    entries.retain(|entry| {
        let account = entry["account_id"]
            .as_str()
            .unwrap_or(crate::accounts::LEGACY_ACCOUNT);
        !(entry["role"] == "node" && entry["node_id"] == node_id && account == account_id)
    });
    if entries.len() == before {
        return Ok(false);
    }
    write_document(credentials, &data)?;
    Ok(true)
}

pub(crate) fn provision_node_hash(
    credentials: &Path,
    account_id: &str,
    name: &str,
    node_id: &str,
    digest: &str,
) -> Result<()> {
    let _lock = credential_lock(credentials)?;
    let mut data = read_document(credentials)?;
    let entries = data["credentials"]
        .as_array_mut()
        .context("invalid credentials document")?;
    let grant = json!({"account_id":account_id,"name":name,"role":"node","node_id":node_id,"token_sha256":digest});
    if let Some(existing) = entries.iter().find(|entry| {
        let account = entry["account_id"]
            .as_str()
            .unwrap_or(crate::accounts::LEGACY_ACCOUNT);
        (account == account_id && (entry["name"] == name || entry["node_id"] == node_id))
            || entry["token_sha256"] == digest
    }) {
        ensure!(
            existing == &grant,
            "credential identity already exists with different grants"
        );
        return Ok(());
    }
    entries.push(grant);
    write_document(credentials, &data)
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
            account_id: None,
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
                node_id: Some(id),
                account_id: None,
            })
            .is_err()
        );
        assert_eq!(before, std::fs::read(&file).unwrap());
        assert!(
            run(Command::AllowNodeEnrollment {
                credentials: file.clone(),
                name: "node-one".into()
            })
            .is_err()
        );
        assert_eq!(before, std::fs::read(&file).unwrap());
        // An in-progress issuer and a browser approval share the same file lock.
        let lock = credential_lock(&file).unwrap();
        assert!(
            provision_node_hash(
                &file,
                crate::accounts::LEGACY_ACCOUNT,
                "new-node",
                &Uuid::new_v4().to_string(),
                &"b".repeat(64)
            )
            .is_err()
        );
        drop(lock);
        provision_node_hash(
            &file,
            crate::accounts::LEGACY_ACCOUNT,
            "new-node",
            &Uuid::nil().to_string(),
            &"b".repeat(64),
        )
        .unwrap();
        provision_node_hash(
            &file,
            crate::accounts::LEGACY_ACCOUNT,
            "new-node",
            &Uuid::nil().to_string(),
            &"b".repeat(64),
        )
        .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
