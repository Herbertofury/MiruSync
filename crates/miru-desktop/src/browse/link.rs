//! Public website URLs only: https://api.simkl.org/api-reference/redirect
//! Library IDs are local, NOT SIMKL IDs. Never infer a show from a title or send
//! filenames to a resolver. The user supplies a public show/media URL; validate
//! its kind and coordinates, then preview the canonical destination before use.
use miru_core::{Entry, MediaKind};

pub(super) const HOME: &str = "https://simkl.com/";
const BAD: &str =
    "Paste a public https://simkl.com page without a query, fragment or sign-in code.";
const KIND: &str =
    "This page is for a different media type. Check the link or correct the card first.";
const COORDS: &str =
    "Season or episode does not match this card. Check the link or correct the card.";
const RANGE: &str =
    "This card covers several episodes. Choose a single episode or visit SIMKL home.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    pub id: i64,
    pub label: String,
    year: Option<u32>,
    kind: MediaKind,
    season: Option<u32>,
    episode: Option<u32>,
    end: Option<u32>,
}

impl From<&Entry> for Card {
    fn from(e: &Entry) -> Self {
        Self {
            id: e.id,
            label: crate::model::title_with_numbers(e),
            year: e.year,
            kind: e.kind,
            season: e.season,
            episode: e.episode,
            end: e.episode_end,
        }
    }
}

/// Only constructed by validating a public website path, never a free-form URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link(String);

impl Link {
    pub fn home() -> Self {
        Self(HOME.into())
    }

    #[cfg(any(all(windows, target_env = "msvc"), test))]
    pub fn from_public_media(url: String) -> Option<Self> {
        parse(&url)?;
        Some(Self(url))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

struct Parsed<'a> {
    root: &'a str,
    kind: MediaKind,
    season: Option<u32>,
    episode: Option<u32>,
}

fn number(part: &str, prefix: &str) -> Option<u32> {
    let digits = part.strip_prefix(prefix)?;
    let n = digits.parse::<u32>().ok()?;
    (digits == n.to_string()).then_some(n)
}

// A positive provider ID and non-empty plain slug, with *only* the documented
// suffixes. Reject encoded paths, dot segments, ports, credentials and queries.
fn parse(url: &str) -> Option<Parsed<'_>> {
    let path = url.strip_prefix(HOME)?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let mut parts = path.split('/');
    let group = parts.next()?;
    let id = parts.next()?;
    let slug = parts.next()?;
    if id.starts_with('0')
        || !id.bytes().all(|b| b.is_ascii_digit())
        || id.parse::<u64>().is_err()
        || !slug.bytes().any(|b| b.is_ascii_alphanumeric())
        || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return None;
    }
    let root = &path[..group.len() + id.len() + slug.len() + 2];
    let kind = match group {
        "tv" => MediaKind::Television,
        "movies" => MediaKind::Movie,
        "anime" => MediaKind::Anime,
        _ => return None,
    };
    let mut season = None;
    let mut episode = None;
    if let Some(extra) = parts.next() {
        match kind {
            MediaKind::Television => {
                season = Some(number(extra, "season-")?);
                if let Some(ep) = parts.next() {
                    episode = Some(number(ep, "episode-")?);
                }
            }
            MediaKind::Anime => episode = Some(number(extra, "episode-")?),
            _ => return None,
        }
    }
    if parts.next().is_some() || episode == Some(0) {
        return None;
    }
    Some(Parsed {
        root,
        kind,
        season,
        episode,
    })
}

impl Card {
    pub fn resolve(&self, input: &str) -> Result<Link, &'static str> {
        let page = parse(input.trim()).ok_or(BAD)?;
        if self.kind != page.kind {
            return Err(KIND);
        }
        if self.end.is_some() {
            return Err(RANGE);
        }
        if (page.season.is_some() && page.season != self.season)
            || (page.episode.is_some() && page.episode != self.episode)
        {
            return Err(COORDS);
        }
        let suffix = match (self.kind, self.season, self.episode) {
            (_, _, Some(0)) => return Err(COORDS),
            (MediaKind::Television, Some(s), Some(ep)) => format!("/season-{s}/episode-{ep}"),
            (MediaKind::Anime, None, Some(ep)) => format!("/episode-{ep}"),
            (_, None, None) => String::new(),
            _ => {
                return Err(
                    "This card needs unambiguous numbering. Correct it or visit SIMKL home.",
                );
            }
        };
        Ok(Link(format!("{HOME}{}{suffix}", page.root)))
    }
}

/// MiruBrowse is a public-media surface, never an API login callback or a
/// general-purpose address bar. Never forward a blocked URL to another app.
#[cfg(any(all(windows, target_env = "msvc"), test))]
pub(super) fn allowed_navigation(url: &str) -> bool {
    url == HOME || parse(url).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOW: &str = "https://simkl.com/tv/2090/the-walking-dead";
    const EP: &str = "https://simkl.com/tv/2090/the-walking-dead/season-1/episode-4";
    const FILM: &str = "https://simkl.com/movies/472214/inception";
    const ANIME: &str = "https://simkl.com/anime/37226/sword-art-online";

    fn tv() -> Card {
        Card {
            id: 31,
            label: "Private local title (2010) S01E04".into(),
            year: Some(2010),
            kind: MediaKind::Television,
            season: Some(1),
            episode: Some(4),
            end: None,
        }
    }

    #[test]
    fn public_show_season_and_matching_episode_resolve_to_the_same_page() {
        for input in [
            SHOW.to_owned(),
            format!("{SHOW}/season-1/"),
            format!(" {EP}/ "),
        ] {
            assert_eq!(tv().resolve(&input).unwrap().as_str(), EP);
        }
        let special = Card {
            season: Some(0),
            ..tv()
        };
        assert_eq!(
            special.resolve(SHOW).unwrap().as_str(),
            format!("{SHOW}/season-0/episode-4")
        );
        assert_eq!(special.resolve(EP), Err(COORDS));
    }

    #[test]
    fn never_guess_or_drop_episode_identity() {
        assert_eq!(tv().resolve(FILM), Err(KIND));
        assert_eq!(tv().resolve(ANIME), Err(KIND));
        assert_eq!(
            tv().resolve(&EP.replace("episode-4", "episode-5")),
            Err(COORDS)
        );
        assert_eq!(
            Card {
                end: Some(5),
                ..tv()
            }
            .resolve(SHOW),
            Err(RANGE)
        );
        assert!(
            Card {
                season: None,
                ..tv()
            }
            .resolve(SHOW)
            .is_err()
        );
        let film = Card {
            kind: MediaKind::Movie,
            season: None,
            episode: None,
            ..tv()
        };
        assert_eq!(film.resolve(FILM).unwrap().as_str(), FILM);
        let anime = Card {
            kind: MediaKind::Anime,
            season: None,
            ..tv()
        };
        assert_eq!(
            anime.resolve(ANIME).unwrap().as_str(),
            format!("{ANIME}/episode-4")
        );
        assert!(
            Card {
                season: Some(2),
                ..anime
            }
            .resolve(ANIME)
            .is_err()
        );
    }

    #[test]
    fn only_canonical_media_pages_can_leave_the_native_form() {
        assert!(allowed_navigation(HOME));
        assert!(Link::from_public_media(HOME.into()).is_none());
        assert_eq!(Link::from_public_media(EP.into()).unwrap().as_str(), EP);
        assert!(allowed_navigation(EP));
        assert!(tv().resolve(HOME).is_err());
        for bad in [
            "http://simkl.com/tv/2090/show",
            "https://simkl.com.evil.test/tv/2090/show",
            "https://simkl.com@evil.test/tv/2090/show",
            "https://simkl.com:443/tv/2090/show",
            "https://api.simkl.com/redirect?to=watched",
            "https://simkl.com/oauth/authorize?code=test",
            "https://simkl.com/redirect?to=watched",
            "https://simkl.com/tv/2090/../../oauth",
            "https://simkl.com/tv/2090/%2e%2e",
            "https://simkl.com/tv/2090/show?to=watched",
            "https://simkl.com/tv/2090/show#token",
            "https://simkl.com/tv/0/show",
            "https://simkl.com/tv/18446744073709551616/show",
            "https://simkl.com/tv/2090/show/season-1/episode-0",
            "https://simkl.com/tv/2090/show/season-+1/episode-4",
            "https://simkl.com/tv/2090/show/season-1/episode-4/extra",
            "https://simkl.com/tv/2090/show//",
            "https://simkl.com/tv/2090/show\\evil",
            "javascript:alert(0)",
            "file:///C:/media/example",
        ] {
            assert!(!allowed_navigation(bad), "{bad}");
            assert!(Link::from_public_media(bad.into()).is_none());
            assert_eq!(tv().resolve(bad), Err(BAD));
        }
    }
}
