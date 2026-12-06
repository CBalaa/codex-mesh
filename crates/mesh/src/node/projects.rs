use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS session_projects(session_id TEXT PRIMARY KEY,root TEXT NOT NULL);",
    )?;
    Ok(())
}

pub(super) fn directory(input: &str) -> Result<PathBuf> {
    let path = Path::new(input);
    ensure!(
        path.is_absolute(),
        "native working directory must be absolute"
    );
    let canonical = std::fs::canonicalize(path).context("native working directory must exist")?;
    ensure!(
        canonical.is_dir(),
        "native working directory is not a directory"
    );
    Ok(canonical)
}

pub(super) fn grant(db: &Connection, id: &str, cwd: &str) -> Result<()> {
    let joined: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sessions WHERE session_id=?1 AND joined=1)",
        [id],
        |row| row.get(0),
    )?;
    ensure!(
        joined,
        "project scope requires an explicitly joined session"
    );
    let root = directory(cwd)?;
    db.execute(
        "INSERT INTO session_projects(session_id,root) VALUES(?1,?2) ON CONFLICT(session_id) DO UPDATE SET root=excluded.root",
        params![id, root.to_str().context("native working directory is not UTF-8")?],
    )?;
    Ok(())
}

pub(super) fn roots(db: &Connection) -> Result<Vec<PathBuf>> {
    let mut query = db.prepare(
        "SELECT p.root FROM session_projects p JOIN sessions s ON s.session_id=p.session_id WHERE s.joined=1",
    )?;
    let stored = query
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let roots = stored
        .into_iter()
        .map(PathBuf::from)
        .filter(|root| {
            root.is_absolute()
                && root.is_dir()
                && std::fs::canonicalize(root).is_ok_and(|canonical| canonical == *root)
        })
        .collect::<BTreeSet<_>>();
    Ok(roots.into_iter().collect())
}

pub(super) fn missing(db: &Connection) -> Result<Vec<String>> {
    let mut query = db.prepare(
        "SELECT s.session_id FROM sessions s LEFT JOIN session_projects p ON p.session_id=s.session_id WHERE s.joined=1 AND p.session_id IS NULL",
    )?;
    Ok(query
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn fixture() -> (PathBuf, Connection) {
        let root = std::env::temp_dir().join(format!("mesh-projects-{}", Uuid::new_v4()));
        std::fs::create_dir_all(root.join("project")).unwrap();
        std::fs::create_dir_all(root.join("other")).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE sessions(session_id TEXT PRIMARY KEY,joined INTEGER NOT NULL);INSERT INTO sessions VALUES('joined',1),('private',0);").unwrap();
        initialize(&db).unwrap();
        (root, db)
    }

    #[test]
    fn only_explicit_joined_session_projects_are_accessible() {
        let (root, db) = fixture();
        assert!(roots(&db).unwrap().is_empty());
        assert!(grant(&db, "private", root.join("other").to_str().unwrap()).is_err());
        assert!(grant(&db, "unknown", root.join("other").to_str().unwrap()).is_err());
        grant(&db, "joined", root.join("project").to_str().unwrap()).unwrap();
        assert_eq!(roots(&db).unwrap(), vec![root.join("project")]);
        db.execute("UPDATE sessions SET joined=0 WHERE session_id='joined'", [])
            .unwrap();
        assert!(roots(&db).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn migration_requests_only_missing_explicit_members() {
        let (root, db) = fixture();
        assert_eq!(missing(&db).unwrap(), vec!["joined"]);
        grant(&db, "joined", root.join("project").to_str().unwrap()).unwrap();
        assert!(missing(&db).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shared_project_stays_accessible_until_its_last_member_leaves() {
        let (root, db) = fixture();
        db.execute("INSERT INTO sessions VALUES('second-joined',1)", [])
            .unwrap();
        for id in ["joined", "second-joined"] {
            grant(&db, id, root.join("project").to_str().unwrap()).unwrap();
        }
        assert_eq!(roots(&db).unwrap(), vec![root.join("project")]);
        db.execute("UPDATE sessions SET joined=0 WHERE session_id='joined'", [])
            .unwrap();
        assert_eq!(roots(&db).unwrap(), vec![root.join("project")]);
        db.execute("UPDATE sessions SET joined=0", []).unwrap();
        assert!(roots(&db).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejoin_replaces_the_previous_project_scope() {
        let (root, db) = fixture();
        grant(&db, "joined", root.join("project").to_str().unwrap()).unwrap();
        grant(&db, "joined", root.join("other").to_str().unwrap()).unwrap();
        assert_eq!(roots(&db).unwrap(), vec![root.join("other")]);
        assert!(grant(&db, "joined", "relative").is_err());
        assert!(grant(&db, "joined", root.join("absent").to_str().unwrap()).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn replaced_project_root_cannot_follow_a_new_symlink_target() {
        let (root, db) = fixture();
        grant(&db, "joined", root.join("project").to_str().unwrap()).unwrap();
        std::fs::remove_dir(root.join("project")).unwrap();
        std::os::unix::fs::symlink(root.join("other"), root.join("project")).unwrap();
        assert!(roots(&db).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
