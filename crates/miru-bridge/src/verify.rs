//! Per-item verification only. Not a second copy of a synchronized library.
//! See https://api.simkl.org/api-reference/simkl/get-watched.
use crate::Proposal;
use serde_json::{Value, json};
use std::time::UNIX_EPOCH;

/// Remote state at read time is not proof that our earlier write caused it.
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Readback {
    WatchedSameSecond,
    Watched,
    NotWatched,
    NoMatch,
    Inconclusive,
}

impl Proposal {
    pub(crate) fn lookup_request(&self) -> (&'static str, Value) {
        let mut lookup = json!({"ids":{"simkl":self.simkl_id()}});
        let path = match self.episode {
            None => "/sync/watched",
            Some((season, number)) => {
                lookup["season"] = json!(season);
                lookup["episode"] = json!(number);
                "/sync/watched?extended=episodes,specials"
            }
        };
        (path, json!([lookup]))
    }

    pub(crate) fn readback(&self, json: &Value) -> Readback {
        use Readback::*;
        let Some([row]) = json.as_array().map(Vec::as_slice) else {
            return Inconclusive;
        };
        if row["ids"]["simkl"] != self.simkl_id() {
            return Inconclusive;
        }
        if row["result"] == "not_found" {
            return NoMatch;
        }
        if row["simkl"] != self.simkl_id() || !row["result"].is_boolean() {
            return Inconclusive;
        }
        let timestamp = match self.episode {
            None => {
                if !row["episode"].is_null()
                    || !row["season"].is_null()
                    || !row["seasons"].is_null()
                {
                    return Inconclusive;
                }
                if row["result"] == false
                    && row["list"].is_null()
                    && row["last_watched_at"].is_null()
                {
                    return NotWatched;
                }
                if row["result"] != true || row["list"] != "completed" {
                    return Inconclusive;
                }
                &row["last_watched_at"]
            }
            Some((season, number)) => {
                // A completed series, summary count, or nearby episode never
                // proves this specific episode. Require its explicit boolean.
                if row["season"] != season || row["episode"] != number {
                    return Inconclusive;
                }
                let Some(s) = exactly_one(&row["seasons"], season) else {
                    return Inconclusive;
                };
                let Some(e) = exactly_one(&s["episodes"], number) else {
                    return Inconclusive;
                };
                if e["watched"] == false && e["last_watched_at"].is_null() {
                    return NotWatched;
                }
                if row["result"] != true || e["watched"] != true {
                    return Inconclusive;
                }
                &e["last_watched_at"]
            }
        };
        let second = timestamp
            .as_str()
            .and_then(|s| humantime::parse_rfc3339(s).ok())
            .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        if second == Some(self.event().at_ms as u64 / 1000) {
            WatchedSameSecond
        } else {
            Watched
        }
    }
}

fn exactly_one(rows: &Value, number: u32) -> Option<&Value> {
    let mut candidates = rows
        .as_array()?
        .iter()
        .filter(|row| row["number"] == number);
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}
