//! One in-memory, handle-bound proof. Never infer a live watch from the journal:
//! manual marks and imported captures can produce identical Watched events.
use super::{Capture, blocked, media_blocked, validate_envelope};
use crate::storage::{EVENTS, MAX_SAMPLE_MS, entry, lookup, now, read_event};
use crate::{Entry, Error, Event, Library, MediaKind, Observation, Result, identity::resolve};
use rusqlite::{Connection, params};

pub(in crate::storage) struct Watch {
    nonce: [u8; 16],
    armed_at_ms: i64,
    expected: Entry,
    source: Option<String>,
    completion: Option<Event>,
}

fn timely(armed_at_ms: i64, captured_at_ms: i64, received_at_ms: i64) -> bool {
    armed_at_ms > 0
        && captured_at_ms >= armed_at_ms
        && (0..=MAX_SAMPLE_MS).contains(&received_at_ms.saturating_sub(captured_at_ms))
}

impl Watch {
    fn check(&self, db: &Connection, id: i64) -> Result<()> {
        let prior = &self.expected;
        if prior.id != id {
            return Err(Error::StaleReview);
        }
        let current = entry(db, id)?;
        let source_blocked = match &self.source {
            Some(source) => blocked(db, "source", source)?,
            None => false,
        };
        // Ordinary captures, imports, manual status changes, renames and
        // rewatch resets must not be combined with this scoped evidence.
        if current.title != prior.title
            || current.kind != prior.kind
            || current.year != prior.year
            || current.season != prior.season
            || current.episode != prior.episode
            || current.episode_end != prior.episode_end
            || current.viewed_ms != prior.viewed_ms
            || current.watched != self.completion.is_some()
            || media_blocked(db, id)?
            || source_blocked
            || !db.query_row(
                "SELECT pass=1 AND NOT paused AND NOT EXISTS(
                   SELECT 1 FROM journal WHERE media_id=?1 AND action IN (1,2) AND id IS NOT ?2
                 ) FROM media CROSS JOIN preferences WHERE media.id=?1",
                params![id, self.completion.as_ref().map(|e| e.id)],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::StaleReview);
        }
        Ok(())
    }
}

impl Library {
    /// Prepare a single, fresh first pass on this library handle. The nonce
    /// cannot recreate a watch after a crash, database copy or restore.
    pub fn arm_live_anime(&self, expected: &Entry) -> Result<[u8; 16]> {
        if expected.kind != MediaKind::Anime
            || !matches!(expected.season, None | Some(1))
            || expected.episode.unwrap_or_default() == 0
            || expected.episode_end.is_some()
            || expected.watched
            || expected.viewed_ms != 0
        {
            return Err(Error::StaleReview);
        }
        let mut guard = self.anime.lock().map_err(|_| Error::Unavailable)?;
        let mut watch = Watch {
            nonce: [0; 16],
            armed_at_ms: 0,
            expected: expected.clone(),
            source: None,
            completion: None,
        };
        let token = self.write(|db| {
            watch.check(db, expected.id)?;
            db.execute(
                "UPDATE sessions SET playing=0 WHERE owner='anime/' || ?",
                [&self.owner],
            )?;
            Ok(db.query_row("SELECT randomblob(16)", [], |row| row.get(0))?)
        })?;
        watch.nonce = token;
        watch.armed_at_ms = now();
        *guard = Some(watch);
        Ok(token)
    }

    /// Only this entry's exact identity (or an explicit matching alias)
    /// may reach storage. A different title breaks continuity but is never
    /// added to the library, even when it comes from the same player.
    pub fn observe_for_anime(&self, media_id: i64, sample: &Observation) -> Result<Option<Entry>> {
        validate_envelope(sample)?;
        let mut guard = self.anime.lock().map_err(|_| Error::Unavailable)?;
        let watch = guard.as_mut().ok_or(Error::StaleReview)?;
        if watch.completion.is_some() {
            return Ok(None);
        }
        let owner = format!("anime/{}", self.owner);
        let (outcome, event) = self.write(|db| {
            watch.check(db, media_id)?;
            if !timely(watch.armed_at_ms, sample.at_ms, now()) {
                // Do not move a session clock into the future, or let a
                // rejected sample join two otherwise separate intervals.
                db.execute(
                    "UPDATE sessions SET playing=0 WHERE owner=? AND source=? AND session=?",
                    params![owner, sample.source, sample.session],
                )?;
                return Ok((Capture::Ignored, None));
            }
            // A provider's structured metadata may override a parsed title in
            // ordinary tracking. Conflicting episode evidence cannot authorize a send.
            let conflict =
                (sample.episode.is_some() || sample.season.is_some() || sample.series.is_some())
                    && crate::identify(&sample.title).is_ok_and(|raw| {
                        raw.episode_end.is_some()
                            || raw.episode.is_some() && raw.episode != watch.expected.episode
                            || !matches!(raw.season, None | Some(1))
                    });
            let matches = if sample.excluded
                || sample.kind == MediaKind::Movie
                || conflict
                || watch.source.as_ref().is_some_and(|s| s != &sample.source)
                || blocked(db, "source", &sample.source)?
            {
                false
            } else if let Ok(candidate) = resolve(sample) {
                candidate.episode == watch.expected.episode
                    && candidate.episode_end.is_none()
                    && matches!(candidate.season, None | Some(1))
                    && lookup(db, &candidate)? == Some(media_id)
            } else {
                false
            };
            if !matches {
                db.execute(
                    "UPDATE sessions SET playing=0, at_ms=?1 WHERE owner=?2 AND source=?3
                     AND session=?4 AND at_ms<?1",
                    params![sample.at_ms, owner, sample.source, sample.session],
                )?;
                return Ok((Capture::Ignored, None));
            }
            let result = Self::capture(db, sample, &owner, false)?;
            let event = match &result {
                Capture::Accepted(item) if item.id != media_id => return Err(Error::StaleReview),
                Capture::Accepted(item) if item.watched => Some(db.query_row(
                    &format!("{EVENTS} WHERE media_id=? AND action=1 ORDER BY id DESC LIMIT 1"),
                    [media_id],
                    read_event,
                )?),
                _ => None,
            };
            Ok((result, event))
        })?;
        // Never grant proof if the transaction failed to commit.
        match outcome {
            Capture::Accepted(item) => {
                watch.expected = item.clone();
                watch.source = Some(sample.source.clone());
                watch.completion = event;
                Ok(Some(item))
            }
            Capture::Ignored => Ok(None),
            Capture::Invalid(reason) => Err(Error::Invalid(reason)),
        }
    }

    /// Return only a completion actually observed during the armed pass.
    pub fn live_anime_completion(&self, media_id: i64, nonce: &[u8; 16]) -> Result<Option<Event>> {
        let guard = self.anime.lock().map_err(|_| Error::Unavailable)?;
        let watch = guard
            .as_ref()
            .filter(|w| w.nonce == *nonce)
            .ok_or(Error::StaleReview)?;
        let db = self.db()?;
        watch.check(&db, media_id)?;
        Ok(watch.completion.clone())
    }

    /// Drop only the matching pass; an old window cannot revoke a fresh one.
    pub fn disarm_live_anime(&self, nonce: &[u8; 16]) -> Result<()> {
        let mut guard = self.anime.lock().map_err(|_| Error::Unavailable)?;
        if guard.as_ref().is_some_and(|w| w.nonce == *nonce) {
            *guard = None;
            self.db()?.execute(
                "UPDATE sessions SET playing=0 WHERE owner='anime/' || ?",
                [&self.owner],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_SAMPLE_MS, timely};

    #[test]
    fn live_clock_window_is_inclusive_and_never_predates_consent() {
        let at = 1_700_000_000_000;
        assert!(timely(at, at, at));
        assert!(timely(at, at + 1, at + 1 + MAX_SAMPLE_MS));
        assert!(!timely(at, at - 1, at));
        assert!(!timely(at, at + 1, at));
        assert!(!timely(at, at, at + MAX_SAMPLE_MS + 1));
        assert!(!timely(0, 0, 0));
    }
}
