use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
    str::FromStr,
};

use crate::{
    Date, Edition, Episode, Error, Kind, Provider, Release, Report, Result, Snapshot, TimeZone,
    Timestamp, Zoned,
};

/// Input is either a calendar date or a timestamp with an explicit UTC offset.
/// Retain the original wording and offset for provenance and local round trips.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct When {
    text: String,
    day: Date,
    instant: Option<Timestamp>,
}

impl When {
    pub fn reported(&self) -> &str {
        &self.text
    }
    pub fn instant(&self) -> Option<Timestamp> {
        self.instant
    }
    pub fn in_zone(&self, zone: &TimeZone) -> Option<Zoned> {
        self.instant.map(|t| t.to_zoned(zone.clone()))
    }
    pub fn day_in(&self, zone: &TimeZone) -> Date {
        self.in_zone(zone).map_or(self.day, |dt| dt.date())
    }
    fn disagrees(&self, other: &Self) -> bool {
        match (self.instant, other.instant) {
            (Some(a), Some(b)) => a != b,
            _ => self.day != other.day,
        }
    }
}

impl FromStr for When {
    type Err = Error;
    fn from_str(text: &str) -> Result<Self> {
        Self::try_from(text.to_owned())
    }
}
impl From<When> for String {
    fn from(value: When) -> Self {
        value.text
    }
}
impl TryFrom<String> for When {
    type Error = Error;
    fn try_from(text: String) -> Result<Self> {
        let invalid =
            || Error::Invalid("schedule (expected YYYY-MM-DD or timestamp with UTC offset)");
        if !text.is_ascii() || text.len() < 10 {
            return Err(invalid());
        }
        let day: Date = text[..10].parse().map_err(|_| invalid())?;
        if day.year() < 1 || day.to_string() != text[..10] {
            return Err(invalid());
        }
        let instant = if text.len() == 10 {
            None
        } else {
            let b = text.as_bytes();
            if b.len() < 20
                || b[10] != b'T'
                || b[13] != b':'
                || b[16] != b':'
                || &text[17..19] == "60"
            {
                return Err(invalid());
            }
            let end = if b.last() == Some(&b'Z') {
                b.len() - 1
            } else if matches!(b[b.len() - 6], b'+' | b'-') && b[b.len() - 3] == b':' {
                let hours = text[b.len() - 5..b.len() - 3]
                    .parse::<u8>()
                    .map_err(|_| invalid())?;
                if hours > 23 {
                    return Err(invalid());
                }
                b.len() - 6
            } else {
                return Err(invalid());
            };
            // RFC 5545 has whole-second precision. Never silently round an event.
            if end < 19
                || (end != 19
                    && !(b[19] == b'.' && end > 20 && b[20..end].iter().all(|&c| c == b'0')))
            {
                return Err(invalid());
            }
            let time: Timestamp = text.parse().map_err(|_| invalid())?;
            if time.to_zoned(TimeZone::UTC).year() < 1 {
                return Err(invalid());
            }
            Some(time)
        };
        Ok(Self { text, day, instant })
    }
}

type Title = (Kind, Provider, NonZeroU64);
type Slot = (Title, Option<Episode>, Edition, Option<String>);

fn validate(r: &Report) -> Result<()> {
    if r.title.trim().is_empty()
        || r.title
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err(Error::Invalid("title"));
    }
    if r.region
        .as_ref()
        .is_some_and(|s| s.len() != 2 || !s.bytes().all(|c| c.is_ascii_uppercase()))
    {
        return Err(Error::Invalid("region (expected two uppercase letters)"));
    }
    if r.kind == Kind::Movie && r.episode.is_some() {
        return Err(Error::Invalid("movie episode"));
    }
    if r.kind == Kind::Television && r.episode.is_some_and(|e| e.season.is_none()) {
        return Err(Error::Invalid("television season"));
    }
    Ok(())
}

/// Collapse only explicit edges, never titles, release-day proximity, or naked
/// numbers. Check the entire connected component for inconsistent identifiers.
fn identities(snapshot: &Snapshot) -> Result<BTreeMap<Title, Title>> {
    let mut graph = BTreeMap::<Title, BTreeSet<Title>>::new();
    for r in &snapshot.reports {
        validate(r)?;
        let key = (r.kind, r.source, r.id);
        graph.entry(key).or_default();
        for (&source, &id) in &r.links {
            let linked = (r.kind, source, id);
            graph.entry(key).or_default().insert(linked);
            graph.entry(linked).or_default().insert(key);
        }
    }
    let mut roots = BTreeMap::new();
    for &root in graph.keys() {
        if roots.contains_key(&root) {
            continue;
        }
        let mut queue = vec![root];
        let mut seen = BTreeSet::new();
        while let Some(node) = queue.pop() {
            if roots.contains_key(&node) {
                continue;
            }
            if !seen.insert(node.1) {
                return Err(Error::ConflictingIds);
            }
            roots.insert(node, root);
            queue.extend(graph[&node].iter().copied());
        }
    }
    Ok(roots)
}

pub(crate) fn combine(snapshot: &Snapshot) -> Result<Vec<Release>> {
    let roots = identities(snapshot)?;
    let mut interests = BTreeMap::<Title, BTreeSet<_>>::new();
    for f in &snapshot.follows {
        if let Some(&key) = roots.get(&(f.kind, f.source, f.id)) {
            interests.entry(key).or_default().insert(f.interest);
        }
    }
    let mut groups = BTreeMap::<Slot, Vec<Report>>::new();
    for r in &snapshot.reports {
        let title = roots[&(r.kind, r.source, r.id)];
        groups
            .entry((title, r.episode, r.edition, r.region.clone()))
            .or_default()
            .push(r.clone());
    }
    groups
        .into_iter()
        .map(|(slot, mut reports)| {
            reports.sort_by(|a, b| {
                let rank = |r: &Report| (Reverse(r.confidence), r.when.instant.is_none());
                rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
            });
            reports.dedup();
            let preferred = &reports[0];
            let conflict = reports
                .iter()
                .any(|r| r.confidence == preferred.confidence && r.when.disagrees(&preferred.when));
            // Time, titles, certainty and subscriptions are mutable, not identity.
            let digest = Sha256::digest(serde_json::to_vec(&slot)?);
            let mut uid = String::with_capacity(77);
            for byte in digest {
                write!(uid, "{byte:02x}").expect("formatting into a String cannot fail");
            }
            uid.push_str("@miru.invalid");
            let interests = interests.get(&slot.0).cloned().unwrap_or_default();
            Ok(Release {
                uid,
                reports,
                interests,
                conflict,
            })
        })
        .collect()
}
