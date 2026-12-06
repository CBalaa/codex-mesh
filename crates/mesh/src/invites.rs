use super::*;
use crate::accounts::Account;
use rusqlite::TransactionBehavior;

const LIFETIME: i64 = 86400;
const MAX_ACTIVE_PER_ACCOUNT: i64 = 8;
const MAX_ACTIVE_GLOBAL: i64 = 256;

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS invites (
          invite_id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES users(account_id),
          code_sha256 TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL,
          expires_at INTEGER NOT NULL, used_by TEXT, used_at INTEGER, revoked_at INTEGER);
        CREATE INDEX IF NOT EXISTS invites_account ON invites(account_id,expires_at);",
    )?;
    Ok(())
}

fn digest(code: &str) -> Result<String> {
    anyhow::ensure!(
        code.len() == 64
            && code
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "invalid invitation code"
    );
    Ok(format!("{:x}", Sha256::digest(code.as_bytes())))
}

pub(super) fn issue(db: &Connection, account: &str) -> Result<(String, Value)> {
    let active: i64 = db.query_row(
        "SELECT count(*) FROM invites WHERE account_id=?1 AND used_by IS NULL AND revoked_at IS NULL AND expires_at>?2",
        params![account, now()], |row| row.get(0),
    )?;
    anyhow::ensure!(
        active < MAX_ACTIVE_PER_ACCOUNT,
        "too many active invitations"
    );
    let global: i64 = db.query_row(
        "SELECT count(*) FROM invites WHERE used_by IS NULL AND revoked_at IS NULL AND expires_at>?1",
        [now()], |row| row.get(0),
    )?;
    anyhow::ensure!(global < MAX_ACTIVE_GLOBAL, "too many active invitations");
    let code = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let id = Uuid::new_v4().to_string();
    let created = now();
    let expires = created + LIFETIME;
    db.execute(
        "INSERT INTO invites(invite_id,account_id,code_sha256,created_at,expires_at) VALUES(?1,?2,?3,?4,?5)",
        params![id, account, digest(&code)?, created, expires],
    )?;
    Ok((
        code,
        json!({"invite_id":id,"created_at":created,"expires_at":expires,"status":"active"}),
    ))
}

pub(super) fn list(db: &Connection, account: &str) -> Result<Vec<Value>> {
    let mut statement = db.prepare(
        "SELECT i.invite_id,i.created_at,i.expires_at,i.used_by,u.username,
          CASE WHEN i.revoked_at IS NOT NULL THEN 'revoked'
               WHEN i.used_by IS NOT NULL THEN 'used'
               WHEN i.expires_at<=?1 THEN 'expired' ELSE 'active' END AS state
          FROM invites i LEFT JOIN users u ON u.account_id=i.used_by
          WHERE i.account_id=?2 ORDER BY i.created_at DESC,i.invite_id LIMIT 100",
    )?;
    let rows = statement.query_map(params![now(), account], |row| {
        let id: String = row.get(0)?;
        let created_at: i64 = row.get(1)?;
        let expires_at: i64 = row.get(2)?;
        let used_by: Option<String> = row.get(4)?;
        let status: String = row.get(5)?;
        Ok(json!({"invite_id":id,"created_at":created_at,"expires_at":expires_at,"used_by":used_by,"status":status}))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub(super) fn revoke(db: &Connection, account: &str, id: &str) -> Result<()> {
    Uuid::parse_str(id).context("unknown invitation")?;
    let changed = db.execute(
        "UPDATE invites SET revoked_at=?1 WHERE invite_id=?2 AND account_id=?3 AND used_by IS NULL AND revoked_at IS NULL",
        params![now(), id, account],
    )?;
    anyhow::ensure!(changed == 1, "invitation cannot be revoked");
    Ok(())
}

pub(super) fn redeem(
    db: &mut Connection,
    code: &str,
    name: &str,
    encoded: &str,
) -> Result<Account> {
    let digest = digest(code)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let invitation: Option<(String, i64)> = tx.query_row(
        "SELECT invite_id,expires_at FROM invites WHERE code_sha256=?1 AND used_by IS NULL AND revoked_at IS NULL",
        [&digest], |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let (id, expires) = invitation.context("invalid, used, revoked or unknown invitation")?;
    anyhow::ensure!(expires > now(), "invitation expired");
    let account = crate::accounts::create(&tx, name, encoded, false)?;
    let changed = tx.execute(
        "UPDATE invites SET used_by=?1,used_at=?2 WHERE invite_id=?3 AND used_by IS NULL AND revoked_at IS NULL AND expires_at>?4",
        params![account.id, now(), id, now()],
    )?;
    anyhow::ensure!(changed == 1, "invitation was already used");
    tx.commit()?;
    Ok(account)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitations_are_hashed_single_use_and_recoverable() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::accounts::initialize(&db).unwrap();
        initialize(&db).unwrap();
        let (code, _) = issue(&db, crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert!(
            !db.query_row("SELECT code_sha256 FROM invites", [], |r| r
                .get::<_, String>(0))
                .unwrap()
                .contains(&code)
        );
        let password = crate::accounts::hash_password("invitee password").unwrap();
        let account = redeem(&mut db, &code, "invitee", &password).unwrap();
        assert!(!account.is_admin);
        assert!(redeem(&mut db, &code, "other-user", &password).is_err());
        assert!(redeem(&mut db, &code, "another-user", &password).is_err());
        let listed = list(&db, crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert!(
            listed
                .iter()
                .any(|row| row["status"] == "used" && row["used_by"] == "invitee")
        );
        let (rollback, _) = issue(&db, crate::accounts::LEGACY_ACCOUNT).unwrap();
        assert!(redeem(&mut db, &rollback, "invitee", &password).is_err());
        assert_eq!(
            redeem(&mut db, &rollback, "other-user", &password)
                .unwrap()
                .username,
            "other-user"
        );
        let (revoked, metadata) = issue(&db, crate::accounts::LEGACY_ACCOUNT).unwrap();
        revoke(
            &db,
            crate::accounts::LEGACY_ACCOUNT,
            metadata["invite_id"].as_str().unwrap(),
        )
        .unwrap();
        assert!(redeem(&mut db, &revoked, "third-user", &password).is_err());
        let (expired, metadata) = issue(&db, crate::accounts::LEGACY_ACCOUNT).unwrap();
        db.execute(
            "UPDATE invites SET expires_at=0 WHERE invite_id=?1",
            [metadata["invite_id"].as_str().unwrap()],
        )
        .unwrap();
        assert!(
            list(&db, crate::accounts::LEGACY_ACCOUNT)
                .unwrap()
                .iter()
                .any(|row| row["status"] == "expired")
        );
        assert!(redeem(&mut db, &expired, "fourth-user", &password).is_err());
    }
}
