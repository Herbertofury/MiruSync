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

static GROUP: LazyLock<Regex> = LazyLock::new(|| re(r"^\[[^\]]+\]"));
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:\s+|^|[\[(])[\[(]?(?:[0-9]{3,4}[pi]|4k|uhd|(?:h|x)[ .]?26[45]|hevc|av1|web[- ]?dl|webrip|blu[- ]?ray|bdrip|dual audio|dubbed|subbed|multi[- ]?subs?|[a-f0-9]{8}\])\b",
    )
});
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|\s)[\[(]?((?:18|19|20)\d\d)[\])]?\s*$"));
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        (?:
            (?:^|[\s\-:\[])
            (?:
                s(?:eason)?\s*(?<s>[0-9]{1,3})\s*[-:]?\s*e(?:p(?:isode)?)?\s*
                | (?<x>[0-9]{1,3})x
                | (?<special>OVA|OAD|SP|Special)\s*[-:]?\s*
                | e(?:p(?:isode)?)?\s*[-:]?\s*
                | (?<absolute>-\s+)
            )
            | (?<tag>\[\s*)
            | (?<japanese>第\s*)
        )
        (?<e>[0-9]{1,5})(?<version>v[0-9]+)?
        (?:\s*(?:-\s*e?|e)\s*(?<end>[0-9]{1,5})(?:v[0-9]+)?)?
        (?<tail>$|[\s:\-\[\]話])")
});
static FAN_SEASON: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)(?:
        (?:^|\s|\[)(?:s(?:eason)?\s*([0-9]{1,3})|([0-9]{1,3})(?:st|nd|rd|th)\s+season)\]?
        | 第\s*([0-9]{1,3})\s*期
    )$")
});
static JAPANESE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| re(r"第\s*([0-9]{1,5})\s*話\s*[-~〜～]\s*第?\s*([0-9]{1,5})\s*話"));
static FRACTION: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:-[ .]+|(?:e(?:p(?:isode)?)?|OVA|OAD|SP|Special)[ .]*|[0-9]x|\[|第)[0-9]{1,5}(\.)[0-9]{1,2}(?:v[0-9]+)?(?:\b|話)",
    )
});

fn clean(raw: &str) -> Result<(String, bool)> {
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
        // A fractional special (07.5) has no integer episode identity. Keep
        // the decimal in its title rather than crediting regular episode 7.
        let mut words = name.replace('.', " ");
        for fractional in FRACTION.captures_iter(&name) {
            words.replace_range(fractional.get(1).unwrap().range(), ".");
        }
        name = words;
    }
    let group = GROUP.find(&name).filter(|m| {
        let rest = &name[m.end()..];
        rest.starts_with(char::is_whitespace) || (is_file && EPISODE.is_match(rest))
    });
    let name = group.map_or(name.as_str(), |m| name[m.end()..].trim_start());
    let name = match TAGS.find(name) {
        Some(m) if m.start() > 0 => &name[..m.start()],
        _ => name,
    };
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::Invalid("empty title"));
    }
    // Treat 第07話～第08話 like 第07-08話, never as just the first episode.
    let name = if name.contains('話') {
        JAPANESE_RANGE.replace_all(&name, "第$1-$2話").into_owned()
    } else {
        name
    };
    Ok((name, group.is_some()))
}

pub fn identify(raw: &str) -> Result<Identity> {
    let (name, grouped) = clean(raw)?;
    let found = EPISODE.captures_iter(&name).find(|c| {
        if c.name("japanese").is_some() {
            return &c["tail"] == "話";
        }
        // Dash-separated release years and bracketed years are not episodes.
        // An explicit E2024 remains unambiguous.
        if (c.name("absolute").is_some() || c.name("tag").is_some()) && YEAR.is_match(&c["e"]) {
            return false;
        }
        if c.name("tag").is_some() {
            let before = name[..c.get(0).unwrap().start()].trim_end();
            // A bare [07] could be part of a movie title or release tag.
            let possible_resolution = matches!(&c["e"], "480" | "720" | "1080" | "2160");
            return &c["tail"] == "]"
                && ((grouped && !possible_resolution)
                    || c.name("version").is_some()
                    || before.ends_with('-')
                    || FAN_SEASON.is_match(before));
        }
        true
    });
    let number = |field: &str| found.as_ref()?.name(field)?.as_str().parse::<u32>().ok();
    let special = found
        .as_ref()
        .is_some_and(|caps| caps.name("special").is_some());
    let mut season = number("s")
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
    let mut prefix = prefix.trim_end_matches([' ', ':', '-']);
    let anime_number = episode.is_some() && season.is_none();
    if anime_number && let Some(marker) = FAN_SEASON.captures(prefix) {
        season = marker
            .iter()
            .skip(1)
            .flatten()
            .next()
            .and_then(|n| n.as_str().parse().ok());
        prefix = prefix[..marker.get(0).unwrap().start()].trim_end_matches([' ', ':', '-']);
    }
    if grouped
        && let Some(inner) = prefix.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
        && !inner.contains(['[', ']'])
    {
        prefix = inner.trim();
    }
    let year_match = YEAR
        .captures(prefix)
        .filter(|caps| caps.get(0).unwrap().start() > 0);
    let year = year_match.as_ref().and_then(|caps| caps[1].parse().ok());
    let title = year_match.map_or(prefix, |caps| {
        let title = prefix[..caps.get(0).unwrap().start()].trim_end();
        title.strip_suffix(" -").unwrap_or(title)
    });
    // With no series context "Episode 1" could belong to any number of shows.
    if title.is_empty() || !title.chars().any(char::is_alphanumeric) {
        return Err(Error::Invalid("missing movie or series title"));
    }
    let kind = if special || anime_number {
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
    // A player may publish its new season before the title catches up.
    // Never transplant a stale range onto a different season's episode:
    // it would select another library key and skip single-episode exclusions.
    let season_conflict = sample
        .season
        .zip(identity.season)
        .is_some_and(|(player, title)| player != title);
    if season_conflict && sample.episode.is_none() {
        return Err(Error::Invalid(
            "season conflict: missing player episode number",
        ));
    }
    identity.season = sample.season.or(identity.season);
    if let Some(e) = sample.episode {
        if season_conflict || identity.episode != Some(e) {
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
