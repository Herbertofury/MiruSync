pub(super) mod anime;

use super::{Library, MAX_SAMPLE_MS, ensure_media, entry, journal, lookup, now};
use crate::{Action, Entry, Error, Observation, Playback, Result, identity::resolve};
use rusqlite::{Connection, OptionalExtension, params};

struct Anchor {
    id: i64,
    at: i64,
    position: u64,
    playing: bool,
    rate: f64,
}

// Rejecting a bad sample must commit the broken continuity link, but a storage
// or journal failure must roll the entire transaction back for a safe retry.
enum Capture {
    Accepted(Entry),
    Ignored,
    Invalid(&'static str),
}

impl Library {
    /// Commit one capture atomically with its viewed ranges and corresponding
    /// journal events. None = ignored/private, non-start, duplicate or stale sample.
    pub fn observe(&self, sample: &Observation) -> Result<Option<Entry>> {
        validate_envelope(sample)?;
        match self.write(|db| Self::capture(db, sample, &self.owner, false))? {
            Capture::Accepted(item) => Ok(Some(item)),
            Capture::Ignored => Ok(None),
            Capture::Invalid(reason) => Err(Error::Invalid(reason)),
        }
    }

    /// Apply an explicit offline replay as one SQLite transaction. A malformed
    /// observation or storage failure aborts the whole batch. This must not
    /// replace live `observe`, which commits continuity breaks on bad samples.
    pub fn replay_observations<'a>(
        &self,
        samples: impl IntoIterator<Item = &'a Observation>,
    ) -> Result<usize> {
        self.write(|db| {
            // Use a separate owner even when replay is invoked from a live
            // Library handle. Never extend, steal or stop its existing leases.
            let owner: String =
                db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
            let mut accepted = 0;
            for (index, sample) in samples.into_iter().enumerate() {
                let result = validate_envelope(sample)
                    .and_then(|()| Self::capture(db, sample, &owner, true));
                let error = match result {
                    Ok(Capture::Accepted(_)) => {
                        accepted += 1;
                        continue;
                    }
                    Ok(Capture::Ignored) => continue,
                    Ok(Capture::Invalid(reason)) => Error::Invalid(reason),
                    Err(error) => error,
                };
                return Err(Error::BatchObservation {
                    index,
                    source: Box::new(error),
                });
            }
            // A capture ending on Playing still represents an offline file
            // that is finished now. Do not fabricate a stop observation.
            db.execute(
                "UPDATE sessions SET playing=0 WHERE playing=1 AND owner=?",
                [&owner],
            )?;
            Ok(accepted)
        })
    }

    fn capture(
        db: &Connection,
        sample: &Observation,
        owner: &str,
        replay: bool,
    ) -> Result<Capture> {
        if db.query_row("SELECT paused FROM preferences", [], |r| {
            r.get::<_, bool>(0)
        })? {
            return Ok(Capture::Ignored);
        }
        let playing = sample.state == Playback::Playing;
        let prev = db
            .query_row(
                "SELECT media_id,at_ms,position_ms,playing AND owner=?1 AND received_at_ms>=?2,rate
                FROM sessions WHERE source=?3 AND session=?4",
                params![owner, now() - MAX_SAMPLE_MS, sample.source, sample.session],
                |r| {
                    Ok(Anchor {
                        id: r.get(0)?,
                        at: r.get(1)?,
                        position: r.get(2)?,
                        playing: r.get(3)?,
                        rate: r.get(4)?,
                    })
                },
            )
            .optional()?;
        if prev.as_ref().is_some_and(|prev| prev.at >= sample.at_ms) {
            return Ok(Capture::Ignored);
        }
        if replay
            && prev.is_some()
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM sessions WHERE source=?1 AND session=?2
             AND playing=1 AND owner<>?3 AND received_at_ms>=?4)",
                params![sample.source, sample.session, owner, now() - MAX_SAMPLE_MS],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(Capture::Invalid(
                "replay would interrupt an active player session",
            ));
        }
        let interrupt = |outcome: Capture| -> Result<Capture> {
            if prev.is_some() {
                db.execute(
                    "UPDATE sessions SET playing=0, at_ms=? WHERE source=? AND session=?",
                    params![sample.at_ms, sample.source, sample.session],
                )?;
            }
            Ok(outcome)
        };
        if sample.excluded || blocked(db, "source", &sample.source)? {
            return interrupt(Capture::Ignored);
        }
        if prev.is_none() && !playing {
            return Ok(Capture::Ignored);
        }
        if (playing && !(0.05..=16.0).contains(&sample.rate))
            || sample.position_ms > i64::MAX as u64
            || sample.duration_ms > i64::MAX as u64
            || (sample.duration_ms != 0 && sample.position_ms > sample.duration_ms)
        {
            return interrupt(Capture::Invalid("timeline or rate"));
        }
        if !playing && sample.title.trim().is_empty() {
            return interrupt(Capture::Ignored);
        }
        let identity = match resolve(sample) {
            Ok(identity) => identity,
            Err(Error::Invalid(reason)) => return interrupt(Capture::Invalid(reason)),
            Err(err) => return Err(err),
        };
        if blocked(db, "identity", &identity.key())? {
            return interrupt(Capture::Ignored);
        }
        let id = if playing {
            ensure_media(db, &identity, sample.at_ms)?
        } else {
            // A late stop for a previous episode must not terminate the next one.
            match lookup(db, &identity)? {
                Some(id) if prev.as_ref().is_some_and(|p| p.id == id) => id,
                _ => return Ok(Capture::Ignored),
            }
        };
        if media_blocked(db, id)? {
            return interrupt(Capture::Ignored);
        }
        let item = entry(db, id)?;
        let duration = item.duration_ms.max(sample.duration_ms);
        let mut viewed = item.viewed_ms;
        if let Some(anchor) = prev
            .as_ref()
            .filter(|p| p.id == id && continuous(p, sample))
        {
            viewed += merge_interval(db, id, anchor.position, sample.position_ms)?;
        }

        // A late sample can contribute new coverage, but it must not overwrite a
        // more recent concurrent bookmark. Preserve it too when players reset on stop.
        let newer_live = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE media_id=? AND playing=1
                AND received_at_ms>=? AND at_ms>?)",
            [id, now() - MAX_SAMPLE_MS, sample.at_ms],
            |r| r.get::<_, bool>(0),
        )?;
        let position = if sample.state == Playback::Stopped
            || newer_live
            || (sample.state == Playback::Ended && sample.position_ms == 0)
        {
            item.position_ms
        } else {
            sample.position_ms
        };
        db.execute(
            "UPDATE media SET position_ms=?,duration_ms=?,viewed_ms=?,watching=watching OR ?,
            updated_at_ms=max(updated_at_ms,?) WHERE id=?",
            params![position, duration, viewed, playing, sample.at_ms, id],
        )?;
        db.execute("INSERT INTO sessions(source,session,media_id,owner,playing,position_ms,at_ms,received_at_ms,rate)
            VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(source,session) DO UPDATE SET
            media_id=excluded.media_id,owner=excluded.owner,playing=excluded.playing,
            position_ms=excluded.position_ms,at_ms=excluded.at_ms,
            received_at_ms=excluded.received_at_ms,rate=excluded.rate",
            params![sample.source,sample.session,id,owner,playing,sample.position_ms,sample.at_ms,now(),
                if playing {sample.rate} else {1.0}])?;
        if playing && !item.watching {
            journal(db, id, Action::Watching, sample.at_ms)?;
        }
        // Exact integer comparison, including non-round durations and 100%.
        if duration > 0 && viewed > item.viewed_ms {
            let threshold: u8 = db.query_row(
                "SELECT coalesce(
                (SELECT threshold FROM overrides WHERE scope='source' AND value=?1),
                (SELECT threshold FROM overrides WHERE scope='kind' AND value=?2),
                threshold) FROM preferences",
                params![sample.source, (item.kind as i64).to_string()],
                |r| r.get(0),
            )?;
            if (viewed as u128) * 100 >= (duration as u128) * (threshold as u128)
                && db.execute(
                    "UPDATE media SET watched=1,pass_completed=1
                    WHERE id=? AND manual_hold=0 AND pass_completed=0",
                    [id],
                )? == 1
            {
                journal(db, id, Action::Watched, sample.at_ms)?;
            }
        }
        Ok(Capture::Accepted(entry(db, id)?))
    }

    /// Explicitly start a fresh viewing pass without retracting previous history.
    /// Normal replay/resume never emits a second completion by default.
    pub fn start_rewatch(&self, id: i64) -> Result<Entry> {
        self.write(|db| {
            db.execute(
                "UPDATE media SET pass=pass+1,viewed_ms=0,position_ms=0,watching=0,
                pass_completed=0,manual_hold=0,updated_at_ms=? WHERE id=?",
                [now(), id],
            )?;
            db.execute("UPDATE sessions SET playing=0 WHERE media_id=?", [id])?;
            entry(db, id)
        })
    }

    pub fn set_source_ignored(&self, source: &str, ignored: bool) -> Result<()> {
        validate_token(source)?;
        self.write(|db| {
            set_blocked(db, "source", source, ignored)?;
            if ignored {
                db.execute("UPDATE sessions SET playing=0 WHERE source=?", [source])?;
            }
            Ok(())
        })
    }

    /// One-shot delay to re-query live state if the player crashes instead of
    /// sending a terminal event. None means the UI can remain completely idle.
    pub fn next_playback_expiry_ms(&self) -> Result<Option<u64>> {
        let at = now();
        let first: Option<i64> = self.db()?.query_row(
            "SELECT min(received_at_ms) FROM sessions WHERE playing=1 AND received_at_ms>=?",
            [at - MAX_SAMPLE_MS],
            |r| r.get(0),
        )?;
        Ok(first.map(|stamp| {
            let age = (at - stamp).max(0);
            (MAX_SAMPLE_MS - age + 1) as u64
        }))
    }

    /// Resolve source → category → global precedence. Concurrent active players
    /// with different thresholds have no single reliable percentage to display.
    pub fn effective_threshold(&self, id: i64) -> Result<Option<u8>> {
        let db = self.db()?;
        let mut stmt = db.prepare_cached(
            "SELECT min(coalesce(src.threshold,kind.threshold,p.threshold)),
                    max(coalesce(src.threshold,kind.threshold,p.threshold))
             FROM media m CROSS JOIN preferences p
             LEFT JOIN sessions s ON s.media_id=m.id AND s.playing=1 AND s.received_at_ms>=?2
             LEFT JOIN overrides src ON src.scope='source' AND src.value=s.source
             LEFT JOIN overrides kind ON kind.scope='kind' AND kind.value=CAST(m.kind AS TEXT)
             WHERE m.id=?1 GROUP BY m.id",
        )?;
        let (low, high): (u8, u8) = stmt
            .query_row([id, now() - MAX_SAMPLE_MS], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or(Error::Missing(id))?;
        Ok((low == high).then_some(low))
    }

    /// Apply an explicit privacy decision to a corrected entry and all aliases.
    /// An ignored item stays in its library; only automatic tracking is stopped.
    pub fn set_entry_ignored(&self, id: i64, ignored: bool) -> Result<()> {
        self.write(|db| {
            entry(db, id)?;
            if ignored {
                db.execute(
                    "INSERT OR IGNORE INTO exclusions(scope,value)
                    SELECT 'identity',identity FROM aliases WHERE media_id=?",
                    [id],
                )?;
                db.execute("UPDATE sessions SET playing=0 WHERE media_id=?", [id])?;
            } else {
                db.execute(
                    "DELETE FROM exclusions WHERE scope='identity' AND value IN
                    (SELECT identity FROM aliases WHERE media_id=?)",
                    [id],
                )?;
            }
            Ok(())
        })
    }

    /// A confirmed alternate title cannot bypass a tracking exclusion.
    pub fn is_title_ignored(&self, media_id: i64) -> Result<bool> {
        let conn = self.db()?;
        entry(&conn, media_id)?;
        media_blocked(&conn, media_id)
    }

    pub fn set_title_ignored(&self, title: &str, ignored: bool) -> Result<()> {
        let identity = crate::identify(title)?;
        self.write(|db| {
            set_blocked(db, "identity", &identity.key(), ignored)?;
            if ignored && let Some(id) = lookup(db, &identity)? {
                db.execute("UPDATE sessions SET playing=0 WHERE media_id=?", [id])?;
            }
            Ok(())
        })
    }
}

fn media_blocked(db: &Connection, id: i64) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM aliases a JOIN exclusions e
        ON e.scope='identity' AND e.value=a.identity WHERE a.media_id=?)",
        [id],
        |r| r.get(0),
    )?)
}

fn set_blocked(db: &Connection, scope: &str, key: &str, ignored: bool) -> Result<()> {
    if ignored {
        db.execute(
            "INSERT OR IGNORE INTO exclusions VALUES (?,?)",
            [scope, key],
        )?;
    } else {
        db.execute(
            "DELETE FROM exclusions WHERE scope=? AND value=?",
            [scope, key],
        )?;
    }
    Ok(())
}

fn blocked(db: &Connection, scope: &str, key: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM exclusions WHERE scope=? AND value=?)",
        [scope, key],
        |r| r.get(0),
    )?)
}

fn validate_envelope(sample: &Observation) -> Result<()> {
    validate_token(&sample.source)?;
    validate_token(&sample.session)?;
    if sample.at_ms < 0 {
        return Err(Error::Invalid("timestamp"));
    }
    Ok(())
}

pub(super) fn validate_token(value: &str) -> Result<()> {
    if value.trim().is_empty()
        || value.contains(['\\', '?', '#'])
        || value.contains(":/")
        || value.starts_with('/')
        || value.chars().any(char::is_control)
    {
        return Err(Error::Invalid("opaque source or session identifier"));
    }
    Ok(())
}

fn continuous(prev: &Anchor, sample: &Observation) -> bool {
    let elapsed = sample.at_ms - prev.at;
    if !prev.playing
        || !matches!(
            sample.state,
            Playback::Playing | Playback::Paused | Playback::Ended
        )
        || !(1..=MAX_SAMPLE_MS).contains(&elapsed)
        || sample.position_ms <= prev.position
        || sample.duration_ms == 0
    {
        return false;
    }
    // A speed change takes effect at the capture boundary. Credit observed media
    // displacement only, not elapsed wall-clock time. At most 2% or 100ms jitter.
    let plausible = elapsed as f64 * prev.rate;
    (sample.position_ms - prev.position) as f64 <= plausible + (plausible * 0.02).min(100.0)
}

/// Keep disjoint, non-adjacent, half-open ranges. Return only newly observed ms.
/// The caller holds an immediate write transaction across all three statements.
fn merge_interval(db: &Connection, id: i64, start: u64, end: u64) -> Result<u64> {
    let pass: i64 = db.query_row("SELECT pass FROM media WHERE id=?", [id], |r| r.get(0))?;
    let (first, last, covered): (u64, u64, u64) = db.query_row(
        "SELECT min(?3,coalesce(min(start_ms),?3)),max(?4,coalesce(max(end_ms),?4)),
        coalesce(sum(end_ms-start_ms),0) FROM intervals WHERE media_id=?1 AND pass=?2
        AND start_ms<=?4 AND end_ms>=?3",
        params![id, pass, start, end],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let added = (last - first)
        .checked_sub(covered)
        .ok_or(Error::Invalid("overlapping stored intervals"))?;
    if added != 0 {
        db.execute(
            "DELETE FROM intervals WHERE media_id=?1 AND pass=?2 AND start_ms<=?4 AND end_ms>=?3",
            params![id, pass, start, end],
        )?;
        db.execute(
            "INSERT INTO intervals(media_id,pass,start_ms,end_ms) VALUES (?,?,?,?)",
            params![id, pass, first, last],
        )?;
    }
    Ok(added)
}
