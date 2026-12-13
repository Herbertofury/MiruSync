//! Commit the uncertainty marker *before* crossing the network. We cannot
//! make HTTP POST and SQLite atomic; a crash must never mean "retry blindly".
use crate::{Error, Proposal, Readback, Result, Session, http::Response, now};
use miru_core::{Action, Entry, Event, Library};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior::Immediate, params};
use std::path::Path;

mod automation;

const APP: i64 = 0x4d425247; // MBRG

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(i64)]
pub enum State {
    Pending = 0,
    Acknowledged = 1,
    Unknown = 2,
    Deferred = 3,
    NeedsAuth = 4,
    Rejected = 5,
    Cancelled = 6,
}

impl State {
    fn read(number: i64) -> Result<Self> {
        [
            Self::Pending,
            Self::Acknowledged,
            Self::Unknown,
            Self::Deferred,
            Self::NeedsAuth,
            Self::Rejected,
            Self::Cancelled,
        ]
        .get(number as usize)
        .copied()
        .ok_or(Error::Schema)
    }
    fn sendable(self) -> bool {
        matches!(self, Self::Pending | Self::Deferred | Self::NeedsAuth)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Delivery {
    pub event_id: i64,
    pub simkl_id: i64,
    pub state: State,
    pub attempts: i64,
    pub retry_at_ms: i64,
}

pub struct Bridge<'a> {
    library: &'a Library,
    library_id: String,
    db: Connection,
}

impl<'a> Bridge<'a> {
    /// Use a private, dedicated sidecar. Never put tokens, titles, playback
    /// payloads, HTTP bodies or OAuth state in the queue.
    pub fn open(library: &'a Library, path: impl AsRef<Path>) -> Result<Self> {
        let library_id = library.library_id()?;
        let mut db = Connection::open(path)?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;")?;
        let tx = db.transaction_with_behavior(Immediate)?;
        let app = tx.query_row("PRAGMA application_id", [], |r| r.get::<_, i64>(0))?;
        let version = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
        match (app, version) {
            (0, 0)
                if !tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                    r.get::<_, bool>(0)
                })? =>
            {
                tx.execute_batch("CREATE TABLE delivery(
                    library TEXT NOT NULL, account INTEGER NOT NULL, event INTEGER NOT NULL,
                    simkl_id INTEGER NOT NULL, fingerprint BLOB NOT NULL,
                    state INTEGER NOT NULL CHECK(state BETWEEN 0 AND 6),
                    attempts INTEGER NOT NULL DEFAULT 0, retry_at INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY(library,account,event)) STRICT;
                    CREATE TABLE throttle(account INTEGER PRIMARY KEY, until_ms INTEGER NOT NULL) STRICT;
                    PRAGMA user_version=1;")?;
                tx.pragma_update(None, "application_id", APP)?;
            }
            (APP, 1 | 2) => {}
            _ => return Err(Error::Schema),
        }
        if version < 2 {
            tx.execute_batch(automation::SCHEMA)?;
        }
        tx.commit()?;
        Ok(Self {
            library,
            library_id,
            db,
        })
    }

    fn local_event(&self, event_id: i64) -> Result<(Event, Entry)> {
        let event = self.library.event(event_id)?;
        if self.library.paused()? || self.library.is_title_ignored(event.media_id)? {
            return Err(Error::Private);
        }
        let entry = self.library.get(event.media_id)?;
        Ok((event, entry))
    }

    /// Read the original event from MiruCore; callers cannot inject a watch.
    pub fn preview(&self, event_id: i64, simkl_id: i64) -> Result<Proposal> {
        let (event, entry) = self.local_event(event_id)?;
        match event.action {
            Action::Watched
                if !entry.watched
                    || self.library.latest_completion(event.media_id)?.as_ref() != Some(&event) =>
            {
                return Err(Error::Stale);
            }
            Action::Watching
                if self
                    .library
                    .events(event_id)?
                    .iter()
                    .any(|e| e.media_id == event.media_id && e.action == Action::Watching) =>
            {
                return Err(Error::Stale);
            }
            _ => {}
        }
        Proposal::build(&self.library_id, event, entry, simkl_id, now()?)
    }

    fn recheck(&self, proposal: &Proposal) -> Result<Proposal> {
        let current = self.preview(proposal.event.id, proposal.simkl_id)?;
        if current.fingerprint != proposal.fingerprint {
            return Err(Error::Conflict);
        }
        Ok(current)
    }

    /// Explicit, reviewed opt-in for one event and one account. Purely local.
    /// Repeating a stage never resets success, a cooldown or an uncertain write.
    pub fn stage(&mut self, account: i64, proposal: &Proposal) -> Result<State> {
        if account <= 0 {
            return Err(Error::InvalidId);
        }
        self.recheck(proposal)?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let key = (&self.library_id, account, proposal.event.id);
        tx.execute(
            "INSERT INTO delivery(library,account,event,simkl_id,fingerprint,state)
            VALUES(?1,?2,?3,?4,?5,0) ON CONFLICT(library,account,event) DO NOTHING",
            params![key.0, key.1, key.2, proposal.simkl_id, proposal.fingerprint],
        )?;
        let state = checked(&tx, key, proposal)?;
        tx.commit()?;
        Ok(state)
    }

    /// Correct the confirmed catalog ID of a never-attempted pending match.
    /// An old confirmation from another window cannot replace a newer match,
    /// revive a cancellation or retarget an uncertain write.
    pub fn rematch(
        &mut self,
        account: i64,
        expected_id: i64,
        replacement: &Proposal,
    ) -> Result<()> {
        if account <= 0 || expected_id <= 0 {
            return Err(Error::InvalidId);
        }
        if expected_id == replacement.simkl_id {
            return Err(Error::Conflict);
        }
        self.recheck(replacement)?;
        let old = self.preview(replacement.event.id, expected_id)?;
        // Compare the previous fingerprint, not just its numeric ID: a rename,
        // numbering change or restored library needs separate review.
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let changed = tx.execute(
            "UPDATE delivery SET simkl_id=?1,fingerprint=?2
            WHERE library=?3 AND account=?4 AND event=?5 AND simkl_id=?6
                AND fingerprint=?7 AND state=0 AND attempts=0",
            params![
                replacement.simkl_id,
                replacement.fingerprint,
                self.library_id,
                account,
                replacement.event.id,
                expected_id,
                old.fingerprint,
            ],
        )?;
        if changed != 1 {
            return Err(Error::Conflict);
        }
        // Manual correction permanently removes any automatic authority,
        // even if a later correction switches the numeric ID back.
        tx.execute(
            "DELETE FROM anime_consent WHERE library=? AND account=? AND event=?",
            (&self.library_id, account, replacement.event.id),
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn deliveries(&self, account: i64) -> Result<Vec<Delivery>> {
        if account <= 0 {
            return Err(Error::InvalidId);
        }
        let mut stmt = self.db.prepare(
            "SELECT event,simkl_id,state,attempts,retry_at
            FROM delivery WHERE library=? AND account=? ORDER BY event",
        )?;
        let mut rows = stmt.query((&self.library_id, account))?;
        let mut output = Vec::new();
        while let Some(row) = rows.next()? {
            output.push(Delivery {
                event_id: row.get(0)?,
                simkl_id: row.get(1)?,
                state: State::read(row.get(2)?)?,
                attempts: row.get(3)?,
                retry_at_ms: row.get(4)?,
            });
        }
        Ok(output)
    }

    /// Cancel an unsent, expired-auth or deferred item without touching SIMKL.
    pub fn cancel(&mut self, account: i64, event_id: i64) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE delivery SET state=6
            WHERE library=? AND account=? AND event=? AND state IN (0,3,4)",
            (&self.library_id, account, event_id),
        )?;
        if changed == 0 {
            return Err(Error::NotPending);
        }
        Ok(())
    }

    pub fn ready(&self, account: i64, proposal: &Proposal) -> Result<()> {
        self.recheck(proposal)?;
        ready(
            &self.db,
            (&self.library_id, account, proposal.event.id),
            proposal,
            now()?,
        )
    }

    /// Reconstruct exactly the identity of an attempted history write for
    /// explicit lookup. A later local undo or rewatch blocks another send,
    /// but cannot establish whether the original request reached SIMKL.
    pub fn verification_target(
        &self,
        account: i64,
        event_id: i64,
        simkl_id: i64,
    ) -> Result<Proposal> {
        if account <= 0 {
            return Err(Error::InvalidId);
        }
        let (event, entry) = self.local_event(event_id)?;
        if event.action != Action::Watched {
            return Err(Error::NotVerifiable);
        }
        let target = Proposal::build(&self.library_id, event, entry, simkl_id, now()?)?;
        let key = (&self.library_id, account, event_id);
        verification_ready(&self.db, key, &target, now()?)?;
        Ok(target)
    }

    /// Check again after sign-in, including the original caller's fingerprint.
    pub fn verifiable(&self, account: i64, proposal: &Proposal) -> Result<()> {
        let current = self.verification_target(account, proposal.event.id, proposal.simkl_id)?;
        if current.fingerprint != proposal.fingerprint {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    /// Look up exactly the approved item; do not update history, attempts or
    /// delivery status. An ambiguous POST remains ambiguous, even on a match.
    pub fn verify(
        &mut self,
        session: &Session,
        account: i64,
        proposal: &Proposal,
    ) -> Result<Readback> {
        if session.account_id() != account || !session.can_write() {
            return Err(Error::Account);
        }
        self.lookup(account, proposal, |current| session.lookup(current))
    }

    fn lookup(
        &mut self,
        account: i64,
        proposal: &Proposal,
        request: impl FnOnce(&Proposal) -> Result<Response>,
    ) -> Result<Readback> {
        self.verifiable(account, proposal)?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let start = now()?;
        verification_ready(
            &tx,
            (&self.library_id, account, proposal.event.id),
            proposal,
            start,
        )?;
        let reserved = reserve(&tx, account, start)?;
        tx.commit()?;
        let reply = request(proposal);
        let next = match &reply {
            Ok(r) if matches!(r.status, 400 | 412 | 429) => {
                deadline(proposal.classify(r.status, &r.json(), r.retry_after).1)?
            }
            _ => deadline(1)?,
        };
        release(&self.db, account, reserved, next)?;
        let reply = reply?;
        match reply.status {
            200 => Ok(proposal.readback(&reply.json())),
            401 | 403 => Err(Error::Account),
            429 | 412 => Err(Error::Cooldown(next)),
            400 if reply.json()["error"] == "RATE_LIMIT" => Err(Error::Cooldown(next)),
            _ => Err(Error::Network),
        }
    }

    /// Only this call may write; takes an authenticated session, not a raw token.
    /// Caller explicitly selects the reviewed event and expected numeric account.
    pub fn send(&mut self, session: &Session, account: i64, proposal: &Proposal) -> Result<State> {
        if session.account_id() != account || !session.can_write() {
            return Err(Error::Account);
        }
        self.deliver(account, proposal, |current| session.write(current))
    }

    fn deliver(
        &mut self,
        account: i64,
        proposal: &Proposal,
        send: impl FnOnce(&Proposal) -> Result<Response>,
    ) -> Result<State> {
        self.deliver_scoped(account, proposal, false, send)
    }

    fn deliver_scoped(
        &mut self,
        account: i64,
        proposal: &Proposal,
        automatic: bool,
        send: impl FnOnce(&Proposal) -> Result<Response>,
    ) -> Result<State> {
        let current = self.recheck(proposal)?;
        let key = (&self.library_id, account, proposal.event.id);
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let start = now()?;
        ready(&tx, key, proposal, start)?;
        if automatic {
            automation::authorize(&tx, self.library, key, proposal)?;
        }
        let reserved = reserve(&tx, account, start)?;
        tx.execute(
            "UPDATE delivery SET state=2,attempts=attempts+1,retry_at=0
            WHERE library=? AND account=? AND event=?",
            key,
        )?;
        tx.commit()?;

        let (state, wait) = match send(&current) {
            Ok(r) => current.classify(r.status, &r.json(), r.retry_after),
            Err(_) => (State::Unknown, 1),
        };
        let next = deadline(wait)?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        tx.execute(
            "UPDATE delivery SET state=?1,retry_at=?2 WHERE library=?3 AND account=?4 AND event=?5",
            params![
                state as i64,
                if state.sendable() { next } else { 0 },
                key.0,
                key.1,
                key.2
            ],
        )?;
        release(&tx, account, reserved, next)?;
        tx.commit()?;
        Ok(state)
    }
}

type Key<'a> = (&'a String, i64, i64);

fn checked(db: &Connection, key: Key<'_>, proposal: &Proposal) -> Result<State> {
    let Some((id, hash, state)) = db
        .query_row(
            "SELECT simkl_id,fingerprint,state FROM delivery
        WHERE library=? AND account=? AND event=?",
            key,
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
    else {
        return Err(Error::NotPending);
    };
    if id != proposal.simkl_id || hash != proposal.fingerprint {
        return Err(Error::Conflict);
    }
    State::read(state)
}

fn verification_ready(db: &Connection, key: Key<'_>, proposal: &Proposal, now: i64) -> Result<()> {
    if !matches!(
        checked(db, key, proposal)?,
        State::Unknown | State::Acknowledged
    ) {
        return Err(Error::NotVerifiable);
    }
    cooldown(db, key.1, now)
}

fn ready(db: &Connection, key: Key<'_>, proposal: &Proposal, now: i64) -> Result<()> {
    if !checked(db, key, proposal)?.sendable() {
        return Err(Error::NotPending);
    }
    cooldown(db, key.1, now)
}

fn deadline(wait: u64) -> Result<i64> {
    Ok(now()?.saturating_add(i64::try_from(wait).unwrap_or(i64::MAX).saturating_mul(1000)))
}

fn reserve(tx: &Connection, account: i64, start: i64) -> Result<i64> {
    // Serialize different events for this account across app instances.
    // This reservation outlives the HTTP deadline if the process dies.
    let reserved = start.saturating_add(30_000);
    tx.execute(
        "INSERT INTO throttle(account,until_ms) VALUES(?,?)
            ON CONFLICT(account) DO UPDATE SET until_ms=excluded.until_ms",
        (account, reserved),
    )?;

    Ok(reserved)
}

fn release(tx: &Connection, account: i64, reserved: i64, next: i64) -> Result<()> {
    tx.execute(
        "UPDATE throttle SET until_ms=CASE WHEN until_ms=? THEN ? ELSE max(until_ms,?) END
            WHERE account=?",
        (reserved, next, next, account),
    )?;

    Ok(())
}

fn cooldown(db: &Connection, account: i64, now: i64) -> Result<()> {
    let until = db
        .query_row(
            "SELECT until_ms FROM throttle WHERE account=?",
            [account],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .unwrap_or(0);
    if until > now {
        return Err(Error::Cooldown(until));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
