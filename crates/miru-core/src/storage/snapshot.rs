//! User-initiated backups. No copying live SQLite files or replacing existing data.
use std::{io, path::Path};

use rusqlite::{Connection, MAIN_DB, OpenFlags, backup::NO_PROGRESS};
use tempfile::NamedTempFile;

use super::{APP_ID, Library};
use crate::{Error, Result};

impl Library {
    /// Export the local library and journal, including committed WAL transactions.
    /// No transient sessions, provider credentials, or external queues are included.
    pub fn backup_to(&self, destination: impl AsRef<Path>) -> Result<()> {
        let destination = destination.as_ref();
        let stage = stage_file(destination)?;
        self.db()?.backup(MAIN_DB, stage.path(), NO_PROGRESS)?;
        verify_and_publish(stage, destination)
    }

    /// Restore to an unused path, never over a live database. Reopen the restored
    /// file explicitly to use it. Only a MiruSync snapshot of this schema is accepted.
    pub fn restore_to(backup: impl AsRef<Path>, destination: impl AsRef<Path>) -> Result<()> {
        let destination = destination.as_ref();
        let source = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        source.execute_batch("PRAGMA trusted_schema=OFF;")?;
        let stage = stage_file(destination)?;
        source.backup(MAIN_DB, stage.path(), NO_PROGRESS)?;
        verify_and_publish(stage, destination)
    }
}

fn ensure_unused(destination: &Path) -> Result<()> {
    // Orphaned sidecars could otherwise be mistaken for transactions from this copy.
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut sibling = destination.as_os_str().to_owned();
        sibling.push(suffix);
        if Path::new(&sibling).try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Choose a new destination without an existing library or journal",
            )
            .into());
        }
    }
    Ok(())
}

fn stage_file(destination: &Path) -> Result<NamedTempFile> {
    ensure_unused(destination)?;
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // A private, randomized sibling allows same-filesystem no-clobber publication.
    Ok(NamedTempFile::new_in(parent)?)
}

fn schema(db: &Connection) -> Result<Vec<String>> {
    let mut statement =
        db.prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY type,name")?;
    Ok(statement
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn verify_and_publish(stage: NamedTempFile, destination: &Path) -> Result<()> {
    {
        let db = Connection::open(stage.path())?;
        db.execute_batch("PRAGMA trusted_schema=OFF;")?;
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(include_str!("schema.sql"))?;
        // Check the actual definitions as well as the app/version numbers before
        // executing a single write on a copy supplied for restore.
        if db.query_row("PRAGMA application_id", [], |r| r.get::<_, i64>(0))? != APP_ID
            || db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 1
            || schema(&db)? != schema(&expected)?
        {
            return Err(Error::Unsupported);
        }
        if db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
            || db.prepare("PRAGMA foreign_key_check")?.exists([])?
            || inconsistent_evidence(&db)?
            || !db.query_row(
                "SELECT EXISTS(SELECT 1 FROM preferences WHERE id=1)",
                [],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::Invalid("backup integrity"));
        }
        // Publish a self-contained file with no requirement for WAL or SHM files.
        db.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()))?;
        db.execute_batch("PRAGMA secure_delete=ON; DELETE FROM sessions; VACUUM;")?;
    }
    stage.as_file().sync_all()?;
    ensure_unused(destination)?;
    stage.persist_noclobber(destination).map_err(|e| e.error)?;
    Ok(())
}

// SQLite page and foreign-key checks cannot establish that the denormalized
// progress totals match the actual disjoint ranges. Never install a damaged
// snapshot that could turn a later observation into a false completion.
fn inconsistent_evidence(db: &Connection) -> Result<bool> {
    let bad_totals = db
        .prepare(
            "SELECT 1 FROM media m WHERE m.pass < 1 OR m.viewed_ms > m.duration_ms
            OR NOT EXISTS (SELECT 1 FROM aliases a WHERE a.media_id=m.id)
            OR m.viewed_ms <> coalesce((
                SELECT sum(end_ms-start_ms) FROM intervals i
                WHERE i.media_id=m.id AND i.pass=m.pass),0)
            OR EXISTS (SELECT 1 FROM intervals i WHERE i.media_id=m.id AND
                (i.pass<1 OR i.pass>m.pass OR i.end_ms>m.duration_ms))",
        )?
        .exists([])?;
    if bad_totals {
        return Ok(true);
    }
    Ok(db
        .prepare(
            "WITH ordered AS (
            SELECT start_ms,lag(end_ms) OVER
                (PARTITION BY media_id,pass ORDER BY start_ms) AS previous_end
            FROM intervals
         ) SELECT 1 FROM ordered WHERE previous_end >= start_ms",
        )?
        .exists([])?)
}
