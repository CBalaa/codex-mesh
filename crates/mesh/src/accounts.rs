use anyhow::{Context, Result, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};
use std::{
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub const LEGACY_ACCOUNT: &str = "legacy";
pub const MAX_ACCOUNTS: usize = 64;
pub const MAX_ACCOUNT_SESSIONS: usize = 16;
pub const MAX_ACCOUNT_NODES: usize = 32;
pub const MAX_ACCOUNT_ENROLLMENTS: usize = 32;
pub const MAX_ACCOUNT_WEBSOCKETS: usize = 32;

static PASSWORD_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    hash_password("codex-mesh-dummy-password").expect("dummy password hash must be valid")
});

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub is_admin: bool,
    pub disabled: bool,
    pub auth_version: i64,
}

impl Account {
    pub fn json(&self) -> Value {
        json!({"account_id":self.id,"username":self.username,"is_admin":self.is_admin,"disabled":self.disabled})
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn account_id(value: &str) -> Result<String> {
    if value == LEGACY_ACCOUNT {
        return Ok(value.to_owned());
    }
    Uuid::parse_str(value).context("account_id must be a UUID")?;
    Ok(value.to_owned())
}

pub fn username(value: &str) -> Result<String> {
    let value = value.trim().to_lowercase();
    ensure!(
        (3..=64).contains(&value.len()),
        "username must contain 3-64 characters"
    );
    ensure!(
        value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-_".contains(&b)),
        "username contains unsupported characters"
    );
    Ok(value)
}

fn password(value: &str) -> Result<()> {
    ensure!(
        (12..=256).contains(&value.len()),
        "password must contain 12-256 bytes"
    );
    ensure!(!value.contains('\0'), "password contains NUL");
    Ok(())
}

pub fn hash_password(value: &str) -> Result<String> {
    password(value)?;
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    Ok(Argon2::default()
        .hash_password(value.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!(e.to_string()))?
        .to_string())
}

fn verify(value: &str, encoded: &str) -> bool {
    if password(value).is_err() {
        return false;
    }
    PasswordHash::new(encoded).ok().is_some_and(|hash| {
        Argon2::default()
            .verify_password(value.as_bytes(), &hash)
            .is_ok()
    })
}

pub async fn hash_password_async(value: String) -> Result<String> {
    let _permit = PASSWORD_SLOTS
        .acquire()
        .await
        .context("password hash queue unavailable")?;
    tokio::task::spawn_blocking(move || hash_password(&value))
        .await
        .context("password hash task failed")?
}

pub async fn verify_password_async(value: String, encoded: Option<String>) -> bool {
    let encoded = encoded.unwrap_or_else(|| DUMMY_HASH.clone());
    let Ok(_permit) = PASSWORD_SLOTS.acquire().await else {
        return false;
    };
    tokio::task::spawn_blocking(move || verify(&value, &encoded))
        .await
        .unwrap_or(false)
}

pub fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (
          account_id TEXT PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
          password_hash TEXT, is_admin INTEGER NOT NULL DEFAULT 0,
          disabled INTEGER NOT NULL DEFAULT 0, auth_version INTEGER NOT NULL DEFAULT 1,
          created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);",
    )?;
    db.execute(
        "INSERT INTO users(account_id,username,password_hash,is_admin,created_at,updated_at) VALUES(?1,'owner',NULL,1,?2,?2) ON CONFLICT(account_id) DO NOTHING",
        params![LEGACY_ACCOUNT, now()],
    )?;
    Ok(())
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        username: row.get(1)?,
        is_admin: row.get(2)?,
        disabled: row.get(3)?,
        auth_version: row.get(4)?,
    })
}

const FIELDS: &str = "account_id,username,is_admin,disabled,auth_version";

pub fn get(db: &Connection, id: &str) -> Result<Option<Account>> {
    let query = format!("SELECT {FIELDS} FROM users WHERE account_id=?1");
    Ok(db.query_row(&query, [id], from_row).optional()?)
}

pub fn enabled(db: &Connection, id: &str) -> Option<Account> {
    get(db, id)
        .ok()
        .flatten()
        .filter(|account| !account.disabled)
}

pub fn login_record(db: &Connection, name: &str) -> Result<Option<(Account, Option<String>)>> {
    let name = username(name)?;
    let query = format!("SELECT {FIELDS},password_hash FROM users WHERE username=?1");
    Ok(db
        .query_row(&query, [name], |row| {
            let account = from_row(row)?;
            Ok((account, row.get(5)?))
        })
        .optional()?)
}

pub fn list(db: &Connection) -> Result<Vec<Account>> {
    let query = format!("SELECT {FIELDS} FROM users ORDER BY username,account_id");
    let mut statement = db.prepare(&query)?;
    Ok(statement
        .query_map([], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn create(db: &Connection, name: &str, encoded: &str, is_admin: bool) -> Result<Account> {
    let name = username(name)?;
    ensure!(name != "owner", "owner is reserved");
    PasswordHash::new(encoded).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let count: i64 = db.query_row("SELECT count(*) FROM users", [], |row| row.get(0))?;
    ensure!((count as usize) < MAX_ACCOUNTS, "account capacity reached");
    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    db.execute(
        "INSERT INTO users(account_id,username,password_hash,is_admin,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",
        params![id, name, encoded, is_admin, timestamp],
    )?;
    get(db, &id)?.context("created account missing")
}

pub fn set_password(db: &Connection, id: &str, encoded: &str) -> Result<Account> {
    PasswordHash::new(encoded).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let changed = db.execute(
        "UPDATE users SET password_hash=?1,auth_version=auth_version+1,updated_at=?2 WHERE account_id=?3",
        params![encoded, now(), id],
    )?;
    ensure!(changed == 1, "account not found");
    get(db, id)?.context("updated account missing")
}

pub fn set_disabled(db: &Connection, id: &str, disabled: bool) -> Result<Account> {
    let target = get(db, id)?.context("account not found")?;
    if disabled && target.is_admin {
        let administrators: i64 = db.query_row(
            "SELECT count(*) FROM users WHERE is_admin=1 AND disabled=0",
            [],
            |row| row.get(0),
        )?;
        ensure!(
            administrators > 1,
            "cannot disable the last enabled administrator"
        );
    }
    db.execute(
        "UPDATE users SET disabled=?1,auth_version=auth_version+1,updated_at=?2 WHERE account_id=?3",
        params![disabled, now(), id],
    )?;
    get(db, id)?.context("updated account missing")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn accounts_hash_passwords_and_enforce_lifecycle() {
        let db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        assert_eq!(get(&db, LEGACY_ACCOUNT).unwrap().unwrap().username, "owner");
        assert_eq!(username("Owner").unwrap(), "owner");
        let hash = hash_password_async("correct horse battery".into())
            .await
            .unwrap();
        assert!(!hash.contains("correct horse battery"));
        assert!(verify_password_async("correct horse battery".into(), Some(hash.clone())).await);
        assert!(!verify_password_async("wrong password".into(), Some(hash.clone())).await);
        assert!(!verify_password_async("correct horse battery".into(), None).await);
        let alice = create(&db, " Alice ", &hash, false).unwrap();
        assert_eq!(alice.username, "alice");
        assert!(create(&db, "ALICE", &hash, false).is_err());
        assert!(
            verify_password_async(
                "correct horse battery".into(),
                login_record(&db, "alice").unwrap().unwrap().1
            )
            .await
        );
        let changed = set_password(
            &db,
            &alice.id,
            &hash_password("another correct password").unwrap(),
        )
        .unwrap();
        assert_eq!(changed.auth_version, alice.auth_version + 1);
        assert!(set_disabled(&db, LEGACY_ACCOUNT, true).is_err());
        create(&db, "admin-two", &hash, true).unwrap();
        assert!(set_disabled(&db, LEGACY_ACCOUNT, true).unwrap().disabled);
        assert!(enabled(&db, LEGACY_ACCOUNT).is_none());
        assert!(!set_disabled(&db, LEGACY_ACCOUNT, false).unwrap().disabled);
        assert_eq!(list(&db).unwrap().len(), 3);
        assert!(account_id(&alice.id).is_ok());
        assert!(account_id("not-a-user").is_err());
    }
}
