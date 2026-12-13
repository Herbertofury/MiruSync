use crate::{Action, Entry, Error, Event, Identity, MediaKind, Result, identify};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod playback;
mod snapshot;

const MAX_SAMPLE_MS: i64 = 15_000;
const APP_ID: i64 = 0x4d495255;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Each handle owns a playback sampling boundary: reopening never extrapolates
/// viewing time across a crash or shutdown. Other handles can read live sessions.
pub struct Library {
    conn: Mutex<Connection>,
    owner: String,
    anime: Mutex<Option<playback::anime::Watch>>,
}

impl Library {
    pub fn default_db_path() -> Result<PathBuf> {
        crate::default_db_path()
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(Error::Invalid("library path"));
        }
        if path.to_str().is_some_and(|s| s.starts_with("file:")) {
            return Err(Error::Invalid("library path (not a URI)"));
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder.recursive(true).create(parent)?;
        }
        // SQLite inherits the main file's permissions for new WAL files. Create
        // user-private data at the correct mode rather than patching it afterwards.
        #[cfg(unix)]
        if path != Path::new(":memory:") {
            use std::os::unix::fs::OpenOptionsExt;
            let created = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path);
            if let Err(err) = created
                && err.kind() != std::io::ErrorKind::AlreadyExists
            {
                return Err(err.into());
            }
        }
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        match (app, version) {
            (0, 0)
                if !tx.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master)", [], |r| {
                    r.get::<_, bool>(0)
                })? =>
            {
                tx.execute_batch(include_str!("schema.sql"))?;
            }
            (APP_ID, 1) => {}
            _ => return Err(Error::Unsupported),
        }
        tx.commit()?;
        // FULL is intentional: committed history and its journal must survive power loss.
        conn.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
        conn.execute_batch("PRAGMA synchronous=FULL;")?;
        let owner = conn.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        Ok(Self {
            conn: Mutex::new(conn),
            owner,
            anime: Mutex::new(None),
        })
    }

    pub fn memory() -> Result<Self> {
        Self::open(":memory:")
    }

    fn db(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| Error::Unavailable)
    }

    fn write<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut db = self.db()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn library_id(&self) -> Result<String> {
        Ok(self
            .db()?
            .query_row("SELECT library_id FROM preferences", [], |r| r.get(0))?)
    }

    pub fn threshold(&self) -> Result<u8> {
        Ok(self
            .db()?
            .query_row("SELECT threshold FROM preferences", [], |r| r.get(0))?)
    }

    pub fn set_threshold(&self, percent: u8) -> Result<()> {
        check_percent(percent)?;
        self.db()?
            .execute("UPDATE preferences SET threshold=?", [percent])?;
        Ok(())
    }

    pub fn set_source_threshold(&self, source: &str, percent: Option<u8>) -> Result<()> {
        playback::validate_token(source)?;
        self.set_override("source", source, percent)
    }

    pub fn set_kind_threshold(&self, kind: MediaKind, percent: Option<u8>) -> Result<()> {
        self.set_override("kind", &(kind as i64).to_string(), percent)
    }

    fn set_override(&self, scope: &str, value: &str, percent: Option<u8>) -> Result<()> {
        if value.trim().is_empty() {
            return Err(Error::Invalid("threshold key"));
        }
        if let Some(p) = percent {
            check_percent(p)?;
            self.db()?.execute(
                "INSERT OR REPLACE INTO overrides(scope,value,threshold) VALUES (?1,?2,?3)",
                params![scope, value, p],
            )?;
        } else {
            self.db()?.execute(
                "DELETE FROM overrides WHERE scope=? AND value=?",
                [scope, value],
            )?;
        }
        Ok(())
    }

    pub fn paused(&self) -> Result<bool> {
        Ok(self
            .db()?
            .query_row("SELECT paused FROM preferences", [], |r| r.get(0))?)
    }

    pub fn set_paused(&self, paused: bool) -> Result<()> {
        self.write(|db| {
            db.execute("UPDATE preferences SET paused=?", [paused])?;
            if paused {
                db.execute("UPDATE sessions SET playing=0 WHERE playing=1", [])?;
            }
            Ok(())
        })
    }

    pub fn get(&self, id: i64) -> Result<Entry> {
        entry(&*self.db()?, id)
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let conn = self.db()?;
        let mut stmt = conn.prepare(&format!(
            "{SELECT} ORDER BY m.updated_at_ms DESC, m.id DESC"
        ))?;
        Ok(stmt
            .query_map([now() - MAX_SAMPLE_MS], read_entry)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn add(&self, title: &str) -> Result<Entry> {
        let identity = identify(title)?;
        self.write(|db| entry(db, ensure_media(db, &identity, now())?))
    }

    /// Add a complete batch or none of it. Preserve input order and reuse the
    /// same id for repeated titles, just like individual manual additions.
    pub fn add_many(&self, titles: &[&str]) -> Result<Vec<Entry>> {
        let identities = titles
            .iter()
            .map(|s| identify(s))
            .collect::<Result<Vec<_>>>()?;
        let at = now();
        self.write(|db| {
            identities
                .iter()
                .map(|identity| entry(db, ensure_media(db, identity, at)?))
                .collect()
        })
    }

    /// Correct a title without losing evidence. Retain the original lookup as an alias.
    pub fn rename(&self, id: i64, title: &str) -> Result<Entry> {
        let identity = identify(title)?;
        self.write(|db| {
            let original = entry(db, id)?;
            add_alias(db, id, &identity)?;
            // Keep the current category when editing spelling. A new year or
            // episode number supplies fresh identification evidence.
            let kind = if original.year == identity.year
                && original.season == identity.season
                && original.episode == identity.episode
                && original.episode_end == identity.episode_end
            {
                original.kind
            } else {
                identity.kind
            };
            db.execute(
                "UPDATE media SET title=?, kind=?, year=?, season=?,
                    episode=?, episode_end=?, updated_at_ms=? WHERE id=?",
                params![
                    identity.title,
                    kind as i64,
                    identity.year,
                    identity.season,
                    identity.episode,
                    identity.episode_end,
                    now(),
                    id
                ],
            )?;
            entry(db, id)
        })
    }

    /// Correct a category while retaining identity, aliases, progress and history.
    pub fn set_kind(&self, id: i64, kind: MediaKind) -> Result<Entry> {
        self.write(|db| {
            let item = entry(db, id)?;
            if kind == MediaKind::Movie && (item.season.is_some() || item.episode.is_some()) {
                return Err(Error::Invalid("movie (remove episode numbering first)"));
            }
            if item.kind != kind {
                db.execute(
                    "UPDATE media SET kind=?,updated_at_ms=? WHERE id=?",
                    params![kind as i64, now(), id],
                )?;
            }
            entry(db, id)
        })
    }

    /// User-confirmed alternate title, not a fuzzy merge.
    pub fn add_alias(&self, id: i64, title: &str) -> Result<()> {
        let identity = identify(title)?;
        self.write(|db| {
            entry(db, id)?;
            add_alias(db, id, &identity)
        })
    }
    pub fn set_favorite(&self, id: i64, favorite: bool) -> Result<Entry> {
        self.write(|db| {
            db.execute(
                "UPDATE media SET favorite=?,updated_at_ms=? WHERE id=?",
                params![favorite, now(), id],
            )?;
            entry(db, id)
        })
    }

    /// A manual bookmark is not evidence of viewing.
    pub fn set_position(&self, id: i64, ms: u64) -> Result<Entry> {
        self.write(|db| {
            let item = entry(db, id)?;
            if ms > i64::MAX as u64 || (item.duration_ms > 0 && ms > item.duration_ms) {
                return Err(Error::Invalid("position"));
            }
            db.execute(
                "UPDATE media SET position_ms=?,updated_at_ms=? WHERE id=?",
                params![ms, now(), id],
            )?;
            db.execute("UPDATE sessions SET playing=0 WHERE media_id=?", [id])?;
            entry(db, id)
        })
    }

    /// Explicit undo preserves the evidence and inhibits immediate re-completion
    /// until the user watches manually or starts a fresh viewing pass.
    pub fn set_watched(&self, id: i64, watched: bool) -> Result<Entry> {
        self.write(|db| set_watched(db, id, watched))
    }

    /// All changes succeed together or none do, including journal rows.
    pub fn set_watched_many(&self, ids: &[i64], watched: bool) -> Result<Vec<Entry>> {
        self.write(|db| ids.iter().map(|&id| set_watched(db, id, watched)).collect())
    }

    /// Apply exactly the titles, episodes and statuses shown in a review.
    ///
    /// An IMMEDIATE transaction prevents a concurrent writer from changing a
    /// selected row between the comparison and the first write. A conflict
    /// rolls back earlier updates and journal entries in this same batch.
    /// Playback progress, bookmarks and favorites may continue independently.
    /// Returns only the changed rows; no-op choices never introduce an override.
    pub fn set_watched_reviewed(&self, expected: &[Entry], watched: bool) -> Result<Vec<Entry>> {
        self.write(|db| {
            let mut changed = Vec::new();
            for prior in expected {
                let current = entry(db, prior.id)?;
                if current.title != prior.title
                    || current.kind != prior.kind
                    || current.year != prior.year
                    || current.season != prior.season
                    || current.episode != prior.episode
                    || current.episode_end != prior.episode_end
                    || current.watched != prior.watched
                {
                    return Err(Error::StaleReview);
                }
                if current.watched != watched {
                    changed.push(set_watched(db, current.id, watched)?);
                }
            }
            Ok(changed)
        })
    }

    pub fn events(&self, after_id: i64) -> Result<Vec<Event>> {
        let conn = self.db()?;
        let mut stmt = conn.prepare(&format!("{EVENTS} WHERE id>? ORDER BY id"))?;
        Ok(stmt
            .query_map([after_id], read_event)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn event(&self, id: i64) -> Result<Event> {
        Ok(self
            .db()?
            .query_row(&format!("{EVENTS} WHERE id=?"), [id], read_event)?)
    }
    pub fn latest_completion(&self, media_id: i64) -> Result<Option<Event>> {
        Ok(self
            .db()?
            .query_row(
                &format!("{EVENTS} WHERE media_id=? AND action IN (1,2) ORDER BY id DESC LIMIT 1"),
                [media_id],
                read_event,
            )
            .optional()?)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        if let Ok(conn) = self.conn.get_mut() {
            // Best effort; crashed processes time out without an idle timer.
            let _ = conn.execute(
                "UPDATE sessions SET playing=0 WHERE playing=1 AND owner IN (?1,'anime/' || ?1)",
                [&self.owner],
            );
        }
    }
}

fn check_percent(p: u8) -> Result<()> {
    if !(1..=100).contains(&p) {
        return Err(Error::Invalid("threshold (expected 1 to 100)"));
    }
    Ok(())
}

fn add_alias(db: &Connection, id: i64, identity: &Identity) -> Result<()> {
    if let Some(existing) = lookup(db, identity)? {
        if existing != id {
            return Err(Error::Conflict);
        }
    } else {
        db.execute(
            "INSERT INTO aliases(identity,media_id) VALUES (?,?)",
            params![identity.key(), id],
        )?;
    }
    Ok(())
}

fn lookup(db: &Connection, identity: &Identity) -> Result<Option<i64>> {
    Ok(db
        .prepare_cached("SELECT media_id FROM aliases WHERE identity=?")?
        .query_row([identity.key()], |row| row.get(0))
        .optional()?)
}

fn ensure_media(db: &Connection, identity: &Identity, at: i64) -> Result<i64> {
    if let Some(id) = lookup(db, identity)? {
        return Ok(id);
    }
    db.prepare_cached(
        "INSERT INTO media(title,kind,year,season,episode,episode_end,updated_at_ms)
        VALUES (?,?,?,?,?,?,?)",
    )?
    .execute(params![
        identity.title,
        identity.kind as i64,
        identity.year,
        identity.season,
        identity.episode,
        identity.episode_end,
        at
    ])?;
    let id = db.last_insert_rowid();
    // The immediate transaction still owns the missing key checked above.
    db.prepare_cached("INSERT INTO aliases(identity,media_id) VALUES (?,?)")?
        .execute(params![identity.key(), id])?;
    Ok(id)
}

fn set_watched(db: &Connection, id: i64, watched: bool) -> Result<Entry> {
    let item = entry(db, id)?;
    if item.watched == watched {
        return Ok(item);
    }
    let at = now();
    db.execute(
        "UPDATE media SET watched=?, pass_completed=?, manual_hold=?,updated_at_ms=? WHERE id=?",
        params![watched, watched, !watched, at, id],
    )?;
    journal(
        db,
        id,
        if watched {
            Action::Watched
        } else {
            Action::Unwatched
        },
        at,
    )?;
    entry(db, id)
}

fn journal(db: &Connection, id: i64, action: Action, at: i64) -> Result<()> {
    db.execute(
        "INSERT INTO journal(media_id,action,at_ms,position_ms,duration_ms,viewed_ms)
        SELECT id,?,?,position_ms,duration_ms,viewed_ms FROM media WHERE id=?",
        params![action as i64, at, id],
    )?;
    Ok(())
}

const EVENTS: &str =
    "SELECT id,media_id,action,at_ms,position_ms,duration_ms,viewed_ms FROM journal";
fn read_event(r: &Row<'_>) -> rusqlite::Result<Event> {
    Ok(Event {
        id: r.get(0)?,
        media_id: r.get(1)?,
        action: match r.get::<_, i64>(2)? {
            0 => Action::Watching,
            1 => Action::Watched,
            2 => Action::Unwatched,
            v => return Err(rusqlite::Error::IntegralValueOutOfRange(2, v)),
        },
        at_ms: r.get(3)?,
        position_ms: r.get(4)?,
        duration_ms: r.get(5)?,
        viewed_ms: r.get(6)?,
    })
}

const SELECT: &str = "SELECT m.id,m.title,m.kind,m.year,m.season,m.episode,m.episode_end,
    m.position_ms,m.duration_ms,m.viewed_ms,m.watched,m.watching,m.favorite,m.updated_at_ms,
    EXISTS(SELECT 1 FROM sessions WHERE media_id=m.id AND playing=1 AND received_at_ms >= ?1)
    FROM media m";
fn entry(db: &Connection, id: i64) -> Result<Entry> {
    db.prepare_cached(&format!("{SELECT} WHERE m.id=?2"))?
        .query_row([now() - MAX_SAMPLE_MS, id], read_entry)
        .optional()?
        .ok_or(Error::Missing(id))
}
fn read_entry(r: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        title: r.get(1)?,
        kind: match r.get::<_, i64>(2)? {
            0 => MediaKind::Movie,
            1 => MediaKind::Anime,
            2 => MediaKind::Television,
            3 => MediaKind::Unknown,
            v => return Err(rusqlite::Error::IntegralValueOutOfRange(2, v)),
        },
        year: r.get(3)?,
        season: r.get(4)?,
        episode: r.get(5)?,
        episode_end: r.get(6)?,
        position_ms: r.get(7)?,
        duration_ms: r.get(8)?,
        viewed_ms: r.get(9)?,
        watched: r.get(10)?,
        watching: r.get(11)?,
        favorite: r.get(12)?,
        updated_at_ms: r.get(13)?,
        playing: r.get(14)?,
    })
}
