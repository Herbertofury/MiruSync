//! Review-only SIMKL watchlist planning. Preview and Batch are always offline.
//! Only an explicit Watchlist::refresh uses the separate API session.
//! Shape references: https://api.simkl.org/guides/sync and
//! https://api.simkl.org/api-reference/simkl/get-activities.
mod live;
pub use live::Watchlist;

use miru_core::Library;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::SystemTime,
};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("different local library or SIMKL account")]
    Scope,
    #[error("missing, invalid or conflicting SIMKL data")]
    Shape,
    #[error("activity cursor regressed or changed without advancing")]
    Cursor,
    #[error("read does not belong to the current step")]
    Stale,
    #[error("provider did not return a complete successful response")]
    Response,
    #[error("provider needs a narrower request; do not replay this batch")]
    SplitRequired,
    #[error("not all required reads have finished")]
    Incomplete,
}

type Result<T> = std::result::Result<T, ImportError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Catalog {
    Shows,
    Movies,
    Anime,
}

const TYPES: [Catalog; 3] = [Catalog::Shows, Catalog::Movies, Catalog::Anime];
impl Catalog {
    pub fn name(self) -> &'static str {
        match self {
            Self::Shows => "shows",
            Self::Movies => "movies",
            Self::Anime => "anime",
        }
    }

    fn activity_key(self) -> &'static str {
        if self == Self::Shows {
            "tv_shows"
        } else {
            self.name()
        }
    }

    fn statuses(self) -> &'static [&'static str] {
        if self == Self::Movies {
            &["plantowatch", "completed", "dropped"]
        } else {
            &["plantowatch", "watching", "hold", "completed", "dropped"]
        }
    }
}

/// Never identify an item by title alone, or merge catalogs that share a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub catalog: Catalog,
    pub simkl_id: i64,
}

/// Provider summary only. An aggregate count or a completed series is not
/// per-episode evidence. Deliberately no memo, raw response or authorization data.
#[derive(PartialEq, Eq)]
pub struct Evidence {
    pub title: String,
    pub status: String,
    pub year: Option<u32>,
    pub reported_episodes: Option<u32>,
}

/// A plan, not a network operation. Baselines are sequential by type; deltas
/// are combined. Removal audits require a complete, unfiltered IDs-only set.
#[derive(Debug, PartialEq, Eq)]
pub enum Read {
    Baseline(Catalog),
    Delta { date_from: String },
    AuditIds(Catalog),
}

/// Local, single-step capability. Even an identical read from an aborted
/// batch cannot satisfy a later batch.
#[derive(Clone)]
pub struct Ticket(Arc<Read>);
impl Ticket {
    pub fn read(&self) -> &Read {
        &self.0
    }
}

// Keep validated times, not arbitrary extra fields from the response. Reuse
// the exact wire form of "all" instead of reformatting it on the next read.
struct Anchor {
    raw: Option<String>,
    all: Option<SystemTime>,
    times: BTreeMap<(Catalog, &'static str), Option<SystemTime>>,
}

#[derive(Default)]
struct Changes {
    lists: bool,
    audits: Vec<Catalog>,
}

/// The caller labels the source of offline data; this is **not** proof of
/// authentication. A preview is scoped to exactly one account and library.
pub struct Preview {
    account: i64,
    library_id: String,
    snapshot: Option<Anchor>,
    items: BTreeMap<Key, Evidence>,
    possible_removals: BTreeSet<Key>,
    missing_details: BTreeSet<Key>,
}

impl Preview {
    pub fn new(library: &Library, account: i64) -> Result<Self> {
        if account <= 0 {
            return Err(ImportError::Scope);
        }
        Ok(Self {
            account,
            library_id: library.library_id().map_err(|_| ImportError::Scope)?,
            snapshot: None,
            items: BTreeMap::new(),
            possible_removals: BTreeSet::new(),
            missing_details: BTreeSet::new(),
        })
    }

    pub fn account(&self) -> i64 {
        self.account
    }
    pub fn items(&self) -> &BTreeMap<Key, Evidence> {
        &self.items
    }
    pub fn possible_removals(&self) -> &BTreeSet<Key> {
        &self.possible_removals
    }
    pub fn missing_details(&self) -> &BTreeSet<Key> {
        &self.missing_details
    }
    pub fn has_baseline(&self) -> bool {
        self.snapshot.is_some()
    }
    pub fn cursor(&self) -> Option<&str> {
        self.snapshot.as_ref()?.raw.as_deref()
    }

    /// Freeze the pre-read activities watermark. No cursor or evidence changes
    /// until every planned step is accepted and the batch is explicitly finished.
    pub fn begin(
        &mut self,
        library: &Library,
        account: i64,
        activities: &Value,
    ) -> Result<Batch<'_>> {
        if account != self.account
            || library.library_id().map_err(|_| ImportError::Scope)? != self.library_id
        {
            return Err(ImportError::Scope);
        }
        let (anchor, changes) = capture(self.snapshot.as_ref(), activities)?;
        let mut pending = VecDeque::new();
        let mut push = |r| pending.push_back(Ticket(Arc::new(r)));
        if !self.has_baseline() || changes.lists {
            if let Some(previous) = self.cursor() {
                push(Read::Delta {
                    date_from: previous.to_owned(),
                });
            } else {
                for catalog in TYPES {
                    push(Read::Baseline(catalog));
                }
            }
        }
        for catalog in changes.audits {
            push(Read::AuditIds(catalog));
        }
        Ok(Batch {
            preview: self,
            anchor,
            pending,
            rows: BTreeMap::new(),
            audits: BTreeMap::new(),
        })
    }
}

/// Dropping a batch, returning an error or finishing early discards *all* its
/// new rows. No local/remote library mutation or journal replay on any path.
#[must_use]
pub struct Batch<'a> {
    preview: &'a mut Preview,
    anchor: Anchor,
    pending: VecDeque<Ticket>,
    rows: BTreeMap<Key, Evidence>,
    audits: BTreeMap<Catalog, BTreeSet<Key>>,
}

impl Batch<'_> {
    pub fn next_read(&self) -> Option<Ticket> {
        self.pending.front().cloned()
    }

    /// Supply a response for the exact outstanding step. Failure consumes this
    /// batch so a later, unrelated reply cannot accidentally complete it.
    pub fn accept(
        mut self,
        account: i64,
        ticket: &Ticket,
        status: u16,
        body: &Value,
    ) -> Result<Self> {
        if account != self.preview.account {
            return Err(ImportError::Scope);
        }
        if !self
            .pending
            .pop_front()
            .is_some_and(|t| Arc::ptr_eq(&t.0, &ticket.0))
        {
            return Err(ImportError::Stale);
        }
        if status == 400 && body["error"] == "max_items" {
            return Err(ImportError::SplitRequired);
        }
        if status != 200 {
            return Err(ImportError::Response);
        }
        let filter = match ticket.read() {
            Read::Baseline(c) => Some(*c),
            Read::Delta { .. } => None,
            Read::AuditIds(c) => {
                self.audits.insert(*c, BTreeSet::new());
                Some(*c)
            }
        };
        // A documented empty result is {}, not null. A missing catalog in a
        // delta is not evidence of removal.
        for (name, list) in body.as_object().ok_or(ImportError::Shape)? {
            let catalog = TYPES
                .into_iter()
                .find(|c| c.name() == name)
                .filter(|c| filter.is_none_or(|f| f == *c))
                .ok_or(ImportError::Shape)?;
            for row in list.as_array().ok_or(ImportError::Shape)? {
                let item = match catalog {
                    Catalog::Movies => &row["movie"],
                    Catalog::Shows => &row["show"],
                    Catalog::Anime => {
                        // Current anime-native responses use "anime"; older
                        // all-items responses used "show". Do not choose a
                        // winner when a row contains two competing objects.
                        match (row.get("anime"), row.get("show")) {
                            (Some(anime), None) => anime,
                            (None, Some(show)) => show,
                            _ => return Err(ImportError::Shape),
                        }
                    }
                };
                let simkl_id = item["ids"]["simkl"]
                    .as_i64()
                    .filter(|id| *id > 0)
                    .ok_or(ImportError::Shape)?;
                let key = Key { catalog, simkl_id };
                let duplicate = if let Some(ids) = self.audits.get_mut(&catalog) {
                    !ids.insert(key)
                } else {
                    let title = item["title"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or(ImportError::Shape)?;
                    let status = row["status"]
                        .as_str()
                        .filter(|s| catalog.statuses().contains(s))
                        .ok_or(ImportError::Shape)?;
                    self.rows
                        .insert(
                            key,
                            Evidence {
                                title: title.to_owned(),
                                status: status.to_owned(),
                                year: number(&item["year"])?,
                                reported_episodes: number(&row["watched_episodes_count"])?,
                            },
                        )
                        .is_some()
                };
                // Duplicate canonical IDs can be rewatch sessions. Do not
                // merge them into a single fabricated state.
                if duplicate {
                    return Err(ImportError::Shape);
                }
            }
        }
        Ok(self)
    }

    /// Commit to the in-memory review only. Absence from an IDs audit is an
    /// unresolved candidate, never a reason to remove the last known record.
    pub fn finish(self) -> Result<()> {
        if !self.pending.is_empty() {
            return Err(ImportError::Incomplete);
        }
        let view = self.preview;
        for (key, item) in self.rows {
            view.possible_removals.remove(&key);
            view.missing_details.remove(&key);
            view.items.insert(key, item);
        }
        for (catalog, ids) in self.audits {
            view.possible_removals.retain(|k| k.catalog != catalog);
            view.missing_details.retain(|k| k.catalog != catalog);
            view.possible_removals.extend(
                view.items
                    .keys()
                    .filter(|k| k.catalog == catalog && !ids.contains(k))
                    .copied(),
            );
            view.missing_details
                .extend(ids.into_iter().filter(|k| !view.items.contains_key(k)));
        }
        view.snapshot = Some(self.anchor);
        Ok(())
    }
}

fn number(v: &Value) -> Result<Option<u32>> {
    if v.is_null() {
        return Ok(None);
    }
    v.as_u64()
        .and_then(|n| n.try_into().ok())
        .map(Some)
        .ok_or(ImportError::Shape)
}

fn stamp(obj: &Value, key: &str) -> Result<Option<SystemTime>> {
    let v = obj.get(key).ok_or(ImportError::Shape)?;
    if v.is_null() {
        return Ok(None);
    }
    humantime::parse_rfc3339(v.as_str().ok_or(ImportError::Shape)?)
        .map(Some)
        .map_err(|_| ImportError::Shape)
}

fn capture(old: Option<&Anchor>, new: &Value) -> Result<(Anchor, Changes)> {
    let current = stamp(new, "all")?;
    let previous = old.and_then(|s| s.all);
    let mut anchor = Anchor {
        all: current,
        raw: new["all"].as_str().map(str::to_owned),
        times: BTreeMap::new(),
    };
    if current < previous {
        return Err(ImportError::Cursor);
    }
    let mut changes = Changes::default();
    for catalog in TYPES {
        let domain = catalog.activity_key();
        let group = &new[domain];
        let newest = stamp(group, "all")?;
        if newest > current {
            return Err(ImportError::Shape);
        }
        for &key in catalog
            .statuses()
            .iter()
            .chain(&["removed_from_list", "rated_at", "playback"])
        {
            let value = stamp(group, key)?;
            if value > newest {
                return Err(ImportError::Shape);
            }
            anchor.times.insert((catalog, key), value);
            if let Some(prior) = old {
                let before = prior.times[&(catalog, key)];
                if value == before {
                    continue;
                }
                if value <= previous {
                    // A delta is strictly after the old watermark. A late
                    // timestamp at or before it cannot safely be consumed.
                    return Err(ImportError::Cursor);
                }
                match key {
                    "removed_from_list" => changes.audits.push(catalog),
                    "rated_at" | "playback" => {} // outside this list-only preview
                    _ => changes.lists = true,
                }
            }
        }
    }
    Ok((anchor, changes))
}

#[cfg(test)]
mod tests;
