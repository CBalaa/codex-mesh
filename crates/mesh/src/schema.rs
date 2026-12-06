use super::*;
use crate::accounts;
use anyhow::ensure;

const SCHEMA_VERSION: i64 = 2;

fn table_exists(db: &Connection, name: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get(0),
    )?)
}

fn has_column(db: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut statement = db.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn create_tables(db: &Connection, indexes: bool) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS nodes (
          account_id TEXT NOT NULL, node_id TEXT NOT NULL, name TEXT NOT NULL,
          hostname TEXT NOT NULL DEFAULT '', home_dir TEXT NOT NULL DEFAULT '',
          metadata TEXT NOT NULL DEFAULT '{}', online INTEGER NOT NULL DEFAULT 0,
          last_seen INTEGER NOT NULL DEFAULT 0, generation INTEGER NOT NULL DEFAULT 0,
          PRIMARY KEY(account_id,node_id));
        CREATE TABLE IF NOT EXISTS agents (
          account_id TEXT NOT NULL, session_id TEXT NOT NULL, node_id TEXT NOT NULL,
          name TEXT NOT NULL, cwd TEXT NOT NULL, metadata TEXT NOT NULL,
          membership TEXT NOT NULL DEFAULT 'joined', task_status TEXT NOT NULL DEFAULT 'unknown',
          version INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
          PRIMARY KEY(account_id,session_id),
          FOREIGN KEY(account_id,node_id) REFERENCES nodes(account_id,node_id));
        CREATE TABLE IF NOT EXISTS messages (
          seq INTEGER PRIMARY KEY AUTOINCREMENT, account_id TEXT NOT NULL,
          message_id TEXT NOT NULL, sender TEXT NOT NULL, recipient TEXT NOT NULL,
          envelope TEXT NOT NULL, stage TEXT NOT NULL DEFAULT 'hub_received',
          created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL,
          UNIQUE(account_id,message_id),
          FOREIGN KEY(account_id,sender) REFERENCES agents(account_id,session_id),
          FOREIGN KEY(account_id,recipient) REFERENCES agents(account_id,session_id));
        CREATE TABLE IF NOT EXISTS create_requests (
          account_id TEXT NOT NULL, actor TEXT NOT NULL, request_id TEXT NOT NULL,
          fingerprint TEXT NOT NULL, state TEXT NOT NULL, response TEXT,
          created_at INTEGER NOT NULL, PRIMARY KEY(account_id,actor,request_id));
        CREATE TABLE IF NOT EXISTS audit (
          seq INTEGER PRIMARY KEY AUTOINCREMENT, account_id TEXT NOT NULL,
          created_at INTEGER NOT NULL, actor TEXT NOT NULL, operation TEXT NOT NULL,
          outcome TEXT NOT NULL);",
    )?;
    if indexes {
        db.execute_batch(
            "CREATE INDEX IF NOT EXISTS agents_node ON agents(account_id,node_id);
             CREATE INDEX IF NOT EXISTS inbox ON messages(account_id,recipient,seq);",
        )?;
    }
    Ok(())
}

fn check_foreign_keys(db: &Connection) -> Result<()> {
    let mut statement = db.prepare("PRAGMA foreign_key_check")?;
    let violations = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ensure!(
        violations.is_empty(),
        "foreign key violations after migration: {violations:?}"
    );
    Ok(())
}

pub(super) fn initialize(db: &mut Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    ensure!(
        version <= SCHEMA_VERSION,
        "database schema is newer than this Hub"
    );
    if version == 1 {
        super::invites::initialize(db)?;
        db.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    if version == SCHEMA_VERSION {
        accounts::initialize(db)?;
        db.execute_batch("PRAGMA foreign_keys=ON; UPDATE nodes SET online=0;")?;
        return Ok(());
    }
    let legacy = table_exists(db, "nodes")? && !has_column(db, "nodes", "account_id")?;
    if !legacy {
        accounts::initialize(db)?;
        create_tables(db, true)?;
        super::enrollment::initialize(db)?;
        super::invites::initialize(db)?;
        db.execute_batch("PRAGMA foreign_keys=ON; UPDATE nodes SET online=0;")?;
        db.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        return Ok(());
    }
    db.execute_batch("PRAGMA foreign_keys=OFF")?;
    let result = (|| -> Result<()> {
        let tx = db.transaction()?;
        accounts::initialize(&tx)?;
        for table in ["nodes", "agents", "messages", "create_requests", "audit"] {
            tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO {table}_old"))?;
        }
        create_tables(&tx, false)?;
        tx.execute_batch(
            "INSERT INTO nodes SELECT 'legacy',node_id,name,hostname,home_dir,metadata,0,last_seen,generation FROM nodes_old;
             INSERT INTO agents SELECT 'legacy',session_id,node_id,name,cwd,metadata,membership,task_status,version,created_at,updated_at FROM agents_old;
             INSERT INTO messages(seq,account_id,message_id,sender,recipient,envelope,stage,created_at,expires_at) SELECT seq,'legacy',message_id,sender,recipient,envelope,stage,created_at,expires_at FROM messages_old;
             INSERT INTO create_requests SELECT 'legacy',actor,request_id,fingerprint,state,response,created_at FROM create_requests_old;
             INSERT INTO audit(seq,account_id,created_at,actor,operation,outcome) SELECT seq,'legacy',created_at,actor,operation,outcome FROM audit_old;
             DROP TABLE messages_old; DROP TABLE agents_old; DROP TABLE nodes_old;
             DROP TABLE create_requests_old; DROP TABLE audit_old;
             CREATE INDEX agents_node ON agents(account_id,node_id);
             CREATE INDEX inbox ON messages(account_id,recipient,seq);",
        )?;
        if !has_column(&tx, "enrollments", "account_id")? {
            tx.execute_batch("ALTER TABLE enrollments ADD COLUMN account_id TEXT")?;
        }
        tx.execute(
            "UPDATE enrollments SET account_id='legacy' WHERE account_id IS NULL",
            [],
        )?;
        super::invites::initialize(&tx)?;
        check_foreign_keys(&tx)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit()?;
        Ok(())
    })();
    db.execute_batch("PRAGMA foreign_keys=ON")?;
    result?;
    db.execute("UPDATE nodes SET online=0", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_tables_migrate_without_losing_ids_or_cross_account_keys() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE nodes(node_id TEXT PRIMARY KEY,name TEXT NOT NULL,hostname TEXT NOT NULL DEFAULT '',home_dir TEXT NOT NULL DEFAULT '',metadata TEXT NOT NULL DEFAULT '{}',online INTEGER NOT NULL DEFAULT 0,last_seen INTEGER NOT NULL DEFAULT 0,generation INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE agents(session_id TEXT PRIMARY KEY,node_id TEXT NOT NULL REFERENCES nodes(node_id),name TEXT NOT NULL,cwd TEXT NOT NULL,metadata TEXT NOT NULL,membership TEXT NOT NULL DEFAULT 'joined',task_status TEXT NOT NULL DEFAULT 'unknown',version INTEGER NOT NULL DEFAULT 1,created_at INTEGER NOT NULL,updated_at INTEGER NOT NULL);
             CREATE TABLE messages(seq INTEGER PRIMARY KEY AUTOINCREMENT,message_id TEXT NOT NULL UNIQUE,sender TEXT NOT NULL REFERENCES agents(session_id),recipient TEXT NOT NULL REFERENCES agents(session_id),envelope TEXT NOT NULL,stage TEXT NOT NULL DEFAULT 'hub_received',created_at INTEGER NOT NULL,expires_at INTEGER NOT NULL);
             CREATE TABLE create_requests(actor TEXT NOT NULL,request_id TEXT NOT NULL,fingerprint TEXT NOT NULL,state TEXT NOT NULL,response TEXT,created_at INTEGER NOT NULL,PRIMARY KEY(actor,request_id));
             CREATE TABLE audit(seq INTEGER PRIMARY KEY AUTOINCREMENT,created_at INTEGER NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL,outcome TEXT NOT NULL);
             INSERT INTO nodes VALUES('node-a','old','host','/home/old','{}',1,10,2);
             INSERT INTO agents VALUES('agent-a','node-a','agent','/work','{}','joined','idle',1,10,11);
             INSERT INTO messages VALUES(7,'same-message','agent-a','agent-a','{}','processed',10,1000);
             INSERT INTO create_requests VALUES('owner','same-request','fingerprint','complete','{}',10);
             INSERT INTO audit VALUES(9,10,'owner','mesh.hello','ok');",
        ).unwrap();
        super::super::enrollment::initialize(&db).unwrap();
        db.execute("INSERT INTO enrollments(request_id,node_id,node_name,hostname,token_sha256,claim_sha256,user_code,expires_at,created_at) VALUES('request-a','node-new','node','host','a','b','CODE',1000,1)", []).unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(
            db.query_row(
                "SELECT account_id FROM agents WHERE session_id='agent-a'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "legacy"
        );
        assert_eq!(
            db.query_row("SELECT online FROM nodes WHERE node_id='node-a'", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("SELECT account_id FROM enrollments", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "legacy"
        );
        accounts::create(
            &db,
            "alice",
            &accounts::hash_password("alice password").unwrap(),
            false,
        )
        .unwrap();
        let alice = accounts::login_record(&db, "alice").unwrap().unwrap().0.id;
        db.execute(
            "INSERT INTO nodes(account_id,node_id,name) VALUES(?1,'node-a','other')",
            [&alice],
        )
        .unwrap();
        db.execute("INSERT INTO agents(account_id,session_id,node_id,name,cwd,metadata,created_at,updated_at) VALUES(?1,'agent-a','node-a','other','/other','{}',1,1)", [&alice]).unwrap();
        db.execute("INSERT INTO messages(account_id,message_id,sender,recipient,envelope,created_at,expires_at) VALUES(?1,'same-message','agent-a','agent-a','{}',1,1000)", [&alice]).unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM agents WHERE session_id='agent-a'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            2
        );
        check_foreign_keys(&db).unwrap();
    }

    #[test]
    fn invalid_legacy_relationship_rolls_back_schema_and_rows() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "PRAGMA foreign_keys=OFF;
             CREATE TABLE nodes(node_id TEXT PRIMARY KEY,name TEXT NOT NULL,hostname TEXT NOT NULL DEFAULT '',home_dir TEXT NOT NULL DEFAULT '',metadata TEXT NOT NULL DEFAULT '{}',online INTEGER NOT NULL DEFAULT 0,last_seen INTEGER NOT NULL DEFAULT 0,generation INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE agents(session_id TEXT PRIMARY KEY,node_id TEXT NOT NULL REFERENCES nodes(node_id),name TEXT NOT NULL,cwd TEXT NOT NULL,metadata TEXT NOT NULL,membership TEXT NOT NULL DEFAULT 'joined',task_status TEXT NOT NULL DEFAULT 'unknown',version INTEGER NOT NULL DEFAULT 1,created_at INTEGER NOT NULL,updated_at INTEGER NOT NULL);
             CREATE TABLE messages(seq INTEGER PRIMARY KEY AUTOINCREMENT,message_id TEXT NOT NULL UNIQUE,sender TEXT NOT NULL REFERENCES agents(session_id),recipient TEXT NOT NULL REFERENCES agents(session_id),envelope TEXT NOT NULL,stage TEXT NOT NULL DEFAULT 'hub_received',created_at INTEGER NOT NULL,expires_at INTEGER NOT NULL);
             CREATE TABLE create_requests(actor TEXT NOT NULL,request_id TEXT NOT NULL,fingerprint TEXT NOT NULL,state TEXT NOT NULL,response TEXT,created_at INTEGER NOT NULL,PRIMARY KEY(actor,request_id));
             CREATE TABLE audit(seq INTEGER PRIMARY KEY AUTOINCREMENT,created_at INTEGER NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL,outcome TEXT NOT NULL);
             INSERT INTO agents VALUES('orphan','missing','agent','/work','{}','joined','idle',1,1,1);",
        ).unwrap();
        super::super::enrollment::initialize(&db).unwrap();
        assert!(initialize(&mut db).is_err());
        assert!(table_exists(&db, "agents").unwrap());
        assert!(!has_column(&db, "agents", "account_id").unwrap());
        assert_eq!(
            db.query_row("SELECT count(*) FROM agents", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(!table_exists(&db, "agents_old").unwrap());
    }
}
