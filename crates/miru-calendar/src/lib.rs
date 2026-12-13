#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

pub use jiff::{Timestamp, Zoned, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::{NonZeroU32, NonZeroU64},
};
use thiserror::Error;

mod agenda;
mod export;
mod schedule;
pub mod simkl;
pub use agenda::{Agenda, AgendaItem, Audience, Filter, Quarter};
pub use export::{Reminder, ReminderPolicy};
pub use schedule::When;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Invalid calendar JSON at line {line}, column {column}")]
    Json { line: usize, column: usize },
    #[error("Invalid calendar field: {0}")]
    Invalid(&'static str),
    #[error("Conflicting cross-provider identifiers; previous snapshot retained")]
    ConflictingIds,
    #[error("Unrecognized IANA time zone")]
    UnknownZone,
    #[error("Cannot write calendar file: {0}")]
    Output(#[from] std::io::Error),
}
impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Json {
            line: err.line(),
            column: err.column(),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Anime,
    Television,
    Movie,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Simkl,
    Anilist,
    Mal,
    Trakt,
    Tmdb,
    Tvdb,
    Anidb,
    Kitsu,
    Local,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Simkl => "SIMKL",
            Self::Anilist => "AniList",
            Self::Mal => "MyAnimeList",
            Self::Trakt => "Trakt",
            Self::Tmdb => "TMDB",
            Self::Tvdb => "TVDB",
            Self::Anidb => "AniDB",
            Self::Kitsu => "Kitsu",
            Self::Local => "Local",
        }
    }
}

/// A provider's schedule alone is not a guarantee of confirmation.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Estimated,
    #[default]
    Reported,
    Confirmed,
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edition {
    #[default]
    Standard,
    Broadcast,
    Theatrical,
    Digital,
    HomeVideo,
    Dubbed,
    Subtitled,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    /// None is absolute numbering. Season 0 is an explicit special.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    pub number: NonZeroU32,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub source: Provider,
    pub id: NonZeroU64,
    pub kind: Kind,
    /// Additional *confirmed title-level* equivalences, never name matches.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<Provider, NonZeroU64>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<Episode>,
    #[serde(default)]
    pub edition: Edition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    pub when: When,
    #[serde(default)]
    pub confidence: Confidence,
}

impl Report {
    pub fn label(&self) -> String {
        let mut label = match self.episode {
            Some(Episode {
                season: Some(season),
                number,
            }) => format!("{} S{season:02}E{number:02}", self.title),
            Some(Episode {
                season: None,
                number,
            }) => format!("{} E{number:02}", self.title),
            None => self.title.clone(),
        };
        if self.edition != Edition::Standard {
            label.push_str(&format!(" · {:?}", self.edition));
        }
        if let Some(region) = &self.region {
            label.push_str(&format!(" ({region})"));
        }
        label
    }

    pub fn is_returning_premiere(&self) -> bool {
        self.episode
            .is_some_and(|e| e.season.is_some_and(|s| s > 1) && e.number.get() == 1)
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interest {
    Watching,
    Watchlist,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub source: Provider,
    pub id: NonZeroU64,
    pub kind: Kind,
    pub interest: Interest,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub reports: Vec<Report>,
    #[serde(default)]
    pub follows: BTreeSet<Follow>,
}

impl Snapshot {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }
}

/// All source reports survive coalescing. Conflicting top-ranked dates are
/// explicitly flagged and never generate reminders.
#[derive(Clone, Debug)]
pub struct Release {
    pub(crate) uid: String,
    pub(crate) reports: Vec<Report>,
    pub(crate) interests: BTreeSet<Interest>,
    pub(crate) conflict: bool,
}

impl Release {
    pub fn uid(&self) -> &str {
        &self.uid
    }
    pub fn preferred(&self) -> &Report {
        &self.reports[0]
    }
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }
    pub fn interests(&self) -> &BTreeSet<Interest> {
        &self.interests
    }
    pub fn conflict(&self) -> bool {
        self.conflict
    }
    pub fn providers(&self) -> BTreeSet<Provider> {
        self.reports.iter().map(|r| r.source).collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Calendar {
    snapshot: Snapshot,
    releases: Vec<Release>,
}

impl Calendar {
    pub fn new(snapshot: Snapshot) -> Result<Self> {
        let releases = schedule::combine(&snapshot)?;
        Ok(Self { snapshot, releases })
    }
    pub fn releases(&self) -> &[Release] {
        &self.releases
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Replace one complete feed, not a partial page. Validation or identity
    /// failure leaves the last good feed and all personal follows untouched.
    pub fn replace_feed(&mut self, source: Provider, kind: Kind, rows: Vec<Report>) -> Result<()> {
        if rows.iter().any(|r| r.source != source || r.kind != kind) {
            return Err(Error::Invalid("feed scope"));
        }
        let mut next = self.snapshot.clone();
        next.reports
            .retain(|r| r.source != source || r.kind != kind);
        next.reports.extend(rows);
        *self = Self::new(next)?;
        Ok(())
    }
}
