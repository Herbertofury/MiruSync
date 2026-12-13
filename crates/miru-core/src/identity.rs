use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::{Error, MediaKind, Observation, Result};

/// A *local* match, never an assertion that a provider has the same title or numbering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub title: String,
    pub kind: MediaKind,
    pub year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// One file spanning episodes remains one unit until the split is confirmed.
    pub episode_end: Option<u32>,
}

impl Identity {
    pub(crate) fn key(&self) -> String {
        // Separate metadata from the free-form final field. Never collapse punctuation
        // in names like "K-On!" vs "K-On", or guess a season for absolute numbering.
        format!(
            "{:?}:{:?}:{:?}:{:?}:{}",
            self.year,
            self.season,
            self.episode,
            self.episode_end,
            self.title.nfkc().collect::<String>().to_lowercase()
        )
    }
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static identity pattern")
}

static EXT: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\.(mkv|m4v|avi|mov|mp4|webm|wmv|ogm|mpg|mpeg|ts|m2ts|flv|vob)$"));
/// Local filename filter for explicit imports. The extension is a hint for
/// identification only, not a guarantee that a player can decode the file.
pub fn is_video_filename(filename: &str) -> bool {
    let value = filename.trim();
    let name = value.rsplit(['/', '\\']).next().unwrap_or("");
    !value.contains("://")
        && !value.to_ascii_lowercase().starts_with("file:")
        && !value.chars().any(char::is_control)
        && !name.contains('?')
        && EXT
            .find(name)
            .is_some_and(|m| !name[..m.start()].trim().is_empty())
}

static GROUP: LazyLock<Regex> = LazyLock::new(|| re(r"^\[[^\]]+\]\s+"));
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:\s+|^)[\[(]?(?:[0-9]{3,4}[pi]|4k|uhd|(?:h|x)[ .]?26[45]|hevc|av1|web[- ]?dl|webrip|blu[- ]?ray|bdrip|dual audio|dubbed|subbed|multi[- ]?subs?|[a-f0-9]{8}\])\b",
    )
});
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|\s)[\[(]?((?:18|19|20)\d\d)[\])]?\s*$"));
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?ix)(?:^|[\s\-:])(?:(?:s(?:eason)?\s*(?<s>[0-9]{1,3})\s*[-:]?\s*e(?:p(?:isode)?)?\s*)|(?:(?<x>[0-9]{1,3})x)|(?:(?<special>OVA|OAD|SP|Special)\s*[-:]?\s*)|(?:e(?:p(?:isode)?)?\s*[-:]?\s*)|(?:-\s+))(?<e>[0-9]{1,5})(?:\s*(?:-\s*e?|e)\s*(?<end>[0-9]{1,5}))?(?:v[0-9]+)?(?:$|[\s:\-\[])",
    )
});

fn clean(raw: &str) -> Result<String> {
    // Work on a leaf only, even for Windows paths on a Linux host.
    let raw = raw.trim();
    if raw.contains("://")
        || raw.chars().any(char::is_control)
        || raw.to_ascii_lowercase().starts_with("file:")
        || (raw.contains('?') && raw.contains('='))
    {
        return Err(Error::Invalid("title (use a name or filename, not a URL)"));
    }
    let is_file = EXT.is_match(raw);
    let raw = if is_file || raw.contains('\\') || raw.starts_with('/') {
        raw.rsplit(['/', '\\']).next().unwrap_or("")
    } else {
        raw
    };
    let name = EXT.replace(raw, "");
    let mut name = name.replace('_', " ");
    if is_file || !name.contains(' ') {
        name = name.replace('.', " ");
    }
    let name = GROUP.replace(&name, "");
    let name = match TAGS.find(&name) {
        Some(m) if m.start() > 0 => &name[..m.start()],
        _ => &name,
    };
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::Invalid("empty title"));
    }
    Ok(name)
}

pub fn identify(raw: &str) -> Result<Identity> {
    let name = clean(raw)?;
    let found = EPISODE.captures(&name);
    let number = |field: &str| found.as_ref()?.name(field)?.as_str().parse::<u32>().ok();
    let special = found
        .as_ref()
        .is_some_and(|caps| caps.name("special").is_some());
    let season = number("s")
        .or_else(|| number("x"))
        .or_else(|| special.then_some(0));
    let episode = number("e");
    let episode_end = number("end");
    if episode_end.zip(episode).is_some_and(|(b, a)| b <= a) {
        return Err(Error::Invalid("episode range"));
    }
    let prefix = found
        .as_ref()
        .map_or(name.as_str(), |caps| &name[..caps.get(0).unwrap().start()]);
    let prefix = prefix.trim_end_matches([' ', ':', '-']);
    let year_match = YEAR
        .captures(prefix)
        .filter(|caps| caps.get(0).unwrap().start() > 0);
    let year = year_match.as_ref().and_then(|caps| caps[1].parse().ok());
    let title = year_match.map_or(prefix, |caps| {
        prefix[..caps.get(0).unwrap().start()].trim_end()
    });
    // With no series context "Episode 1" could belong to any number of shows.
    if title.is_empty() || !title.chars().any(char::is_alphanumeric) {
        return Err(Error::Invalid("missing movie or series title"));
    }
    let kind = if special || (episode.is_some() && season.is_none()) {
        MediaKind::Anime
    } else if episode.is_some() {
        MediaKind::Television
    } else if year.is_some() {
        MediaKind::Movie
    } else {
        MediaKind::Unknown
    };
    Ok(Identity {
        title: title.to_owned(),
        kind,
        year,
        season,
        episode,
        episode_end,
    })
}

pub(crate) fn resolve(sample: &Observation) -> Result<Identity> {
    let series = sample.series.as_deref().filter(|s| !s.trim().is_empty());
    let mut identity = match series {
        Some(s) => {
            let mut base = identify(s)?;
            // A structured episode takes precedence. Fill missing season and range
            // from the title only when its numbering agrees with that metadata.
            if let Ok(parsed) = identify(&format!("{} {}", s, sample.title))
                && parsed.episode.is_some()
                && (sample.episode.is_none() || sample.episode == parsed.episode)
                && (sample.season.is_none()
                    || parsed.season.is_none()
                    || sample.season == parsed.season)
            {
                base.season = parsed.season.or(base.season);
                base.episode = parsed.episode;
                base.episode_end = parsed.episode_end;
            }
            // Do not collapse all unnumbered episodes into the parent show.
            if sample.episode.is_none() && base.episode.is_none() && sample.title.trim() != s.trim()
            {
                base = identify(&format!("{s}: {}", sample.title))?;
            }
            base
        }
        None => identify(&sample.title)?,
    };
    identity.season = sample.season.or(identity.season);
    if let Some(e) = sample.episode {
        if identity.episode != Some(e) {
            identity.episode_end = None;
        }
        identity.episode = Some(e);
    }
    if sample.kind != MediaKind::Unknown {
        identity.kind = sample.kind;
    } else if identity.episode.is_some() && (sample.season.is_some() || series.is_some()) {
        identity.kind = MediaKind::Television;
    }
    Ok(identity)
}
