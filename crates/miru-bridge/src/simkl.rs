//! Wire contract: https://api.simkl.org/guides/mark-as-watched and
//! https://api.simkl.org/api-reference/simkl/scrobble-start
//! Native anime numbering: https://api.simkl.org/guides/anime#path-b-anime-native-integration.
use crate::{Error, Result, State};
use miru_core::{Action, Entry, Event, MediaKind};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{Duration, UNIX_EPOCH};

/// A single local event paired with a user-specified SIMKL ID. Not a title match.
/// Private fields prevent a caller from replacing a reviewed ID, path or payload.
pub struct Proposal {
    pub(crate) event: Event,
    pub(crate) simkl_id: i64,
    pub(crate) fingerprint: [u8; 32],
    pub(crate) body: Value,
    pub(crate) episode: Option<(u32, u32)>,
    kind: MediaKind,
    title: String,
    year: Option<u32>,
}

impl Proposal {
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn year(&self) -> Option<u32> {
        self.year
    }
    pub fn kind(&self) -> MediaKind {
        self.kind
    }
    pub fn event(&self) -> &Event {
        &self.event
    }
    pub fn simkl_id(&self) -> i64 {
        self.simkl_id
    }
    pub fn body(&self) -> &Value {
        &self.body
    }
    pub fn endpoint(&self) -> &'static str {
        if self.event.action == Action::Watching {
            "/scrobble/start"
        } else {
            "/sync/history"
        }
    }

    pub(crate) fn build(
        library: &str,
        event: Event,
        entry: Entry,
        simkl_id: i64,
        now: i64,
    ) -> Result<Self> {
        if simkl_id <= 0 {
            return Err(Error::InvalidId);
        }
        if event.media_id != entry.id || event.at_ms <= 0 || event.at_ms > now {
            return Err(Error::Stale);
        }
        if event.action == Action::Unwatched {
            return Err(Error::LocalOnly);
        }
        // Do not expand ranges or infer a missing season. Anime here is in
        // SIMKL/AniDB sequential order, not a guessed TVDB mapping.
        let (key, number) = match (entry.kind, entry.season, entry.episode, entry.episode_end) {
            (MediaKind::Movie, None, None, None) => ("movie", None),
            (MediaKind::Television, Some(s), Some(e), None) if e > 0 => ("show", Some((s, e))),
            (MediaKind::Anime, None | Some(1), Some(e), None) if e > 0 => ("anime", Some((1, e))),
            _ => return Err(Error::Unresolved),
        };
        let ids = json!({"simkl":simkl_id});
        let body = if event.action == Action::Watching {
            if !entry.playing
                || entry.duration_ms == 0
                || entry.position_ms >= entry.duration_ms
                || !(0..=30_000).contains(&now.saturating_sub(entry.updated_at_ms))
            {
                return Err(Error::Stale);
            }
            // Position is legitimate for presence only. Completion comes solely
            // from MiruCore's separate Watched transition, never a seek.
            let basis_points =
                u128::from(entry.position_ms) * 10_000 / u128::from(entry.duration_ms);
            let mut body = json!({(key):{"ids":ids},"progress":basis_points as f64 / 100.0});
            if let Some((season, episode)) = number {
                body["episode"] = if entry.kind == MediaKind::Anime {
                    json!({"number":episode})
                } else {
                    json!({"season":season,"number":episode})
                };
            }
            body
        } else {
            // The queue checks current watched state on every send path.
            // Readback reconstructs the original fingerprint even after undo.
            if event.at_ms > 253_402_300_799_999 {
                return Err(Error::Stale);
            }
            let utc = UNIX_EPOCH
                .checked_add(Duration::from_millis(event.at_ms as u64))
                .ok_or(Error::Clock)?;
            let at = humantime::format_rfc3339_millis(utc).to_string();
            match number {
                None => json!({"movies":[{"ids":ids, "watched_at":at}]}),
                Some((_, episode)) if entry.kind == MediaKind::Anime => {
                    json!({"anime":[{"ids":ids,"episodes":[{"number":episode,"watched_at":at}]}]})
                }
                Some((season, episode)) => json!({"shows":[{"ids":ids,"seasons":[
                    {"number":season,"episodes":[{"number":episode,"watched_at":at}]}
                ]}]}),
            }
        };
        // Hold for review on a library restore with ID reuse, rename, remap
        // or changed classification. Advancing playhead alone is not a remap.
        let fingerprint = Sha256::digest(
            json!([
                library,
                event,
                entry.title,
                entry.kind,
                entry.year,
                number,
                simkl_id
            ])
            .to_string(),
        )
        .into();
        Ok(Self {
            event,
            simkl_id,
            fingerprint,
            body,
            episode: number,
            kind: entry.kind,
            title: entry.title,
            year: entry.year,
        })
    }

    fn accepted(&self, value: &Value) -> bool {
        if self.event.action == Action::Watching {
            let key = match self.kind {
                MediaKind::Movie => "movie",
                MediaKind::Television => "show",
                MediaKind::Anime => "anime",
                MediaKind::Unknown => return false,
            };
            return value["action"] == "start"
                // SIMKL ScrobbleResponse.id is zero while a session is opening.
                // This is the playback receipt, not the positive catalog ID below.
                && value["id"].as_u64().is_some()
                && value[key]["ids"]["simkl"] == self.simkl_id
                && value["progress"].as_f64() == self.body["progress"].as_f64()
                && match self.episode {
                    None => value["episode"].is_null(),
                    Some((1, number)) if self.kind == MediaKind::Anime => {
                        value["episode"]["number"] == number
                            && (value["episode"]["season"].is_null() || value["episode"]["season"] == 1)
                    }
                    Some((season, number)) => {
                        value["episode"]["season"] == season
                            && value["episode"]["number"] == number
                    }
                };
        }
        let added = &value["added"];
        let Some([status]) = added["statuses"].as_array().map(Vec::as_slice) else {
            return false;
        };
        let catalog = match self.kind {
            MediaKind::Movie => "movie",
            MediaKind::Television => "tv",
            MediaKind::Anime => "anime",
            MediaKind::Unknown => return false,
        };
        // History responses echo the show ID but not episode numbers. Require
        // exactly one affected episode and no unrelated movie/series writes.
        status["request"]["ids"]["simkl"] == self.simkl_id
            && status["response"]["simkl_type"] == catalog
            && ["movies", "shows", "episodes"].iter().all(|key| {
                value["not_found"][*key]
                    .as_array()
                    .is_some_and(Vec::is_empty)
            })
            && value["not_found"]
                .get("anime")
                .is_none_or(|rows| rows.as_array().is_some_and(Vec::is_empty))
            && if self.kind == MediaKind::Movie {
                added["movies"] == 1
                    && added["shows"] == 0
                    && added["episodes"] == 0
                    && status["response"]["status"] == "completed"
            } else {
                added["movies"] == 0
                    && added["shows"].as_u64().is_some_and(|n| n <= 1)
                    && added["episodes"] == 1
            }
    }

    pub(crate) fn classify(
        &self,
        code: u16,
        value: &Value,
        retry_after: Option<u64>,
    ) -> (State, u64) {
        let error = value["error"].as_str();
        match code {
            201 if value.get("error").is_none() && self.accepted(value) => (State::Acknowledged, 1),
            401 | 403 => (State::NeedsAuth, 1),
            400 if error.is_some_and(|s| s.eq_ignore_ascii_case("rate_limit")) => {
                (State::Deferred, retry_after.unwrap_or(2).max(1))
            }
            429 if error == Some("rate_limit") => {
                (State::Deferred, retry_after.unwrap_or(1).max(1))
            }
            429 => (
                State::Deferred,
                retry_after
                    .unwrap_or(
                        if matches!(error, Some("user_limit_exceeded" | "app_limit_exceeded")) {
                            86_400
                        } else {
                            2
                        },
                    )
                    .max(1),
            ),
            400 | 404 | 422 => (State::Rejected, 1),
            412 => (State::Rejected, 60),
            // Includes transport ambiguity, 5xx, partial success, unexpected
            // IDs and the documented empty 201 / zero-count responses.
            _ => (State::Unknown, 1),
        }
    }
}
