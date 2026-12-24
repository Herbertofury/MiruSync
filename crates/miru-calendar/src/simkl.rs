//! Offline adapter for the documented SIMKL calendar v2 file shape.
//! No API calls, auth, cached schedules or assertions of live availability.
use crate::{Confidence, Edition, Episode, Error, Kind, Provider, Report, Result, When};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    num::{NonZeroU32, NonZeroU64},
};

#[derive(Deserialize)]
struct File {
    calendar: Vec<Row>,
    #[serde(deserialize_with = "unique_metadata")]
    metadata: BTreeMap<String, Metadata>,
}
// BTreeMap's default deserializer silently replaces a repeated decoded key.
// A provider metadata join must never select an arbitrary surviving identity.
fn unique_metadata<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, Metadata>, D::Error> {
    struct UniqueMetadata;

    impl<'de> serde::de::Visitor<'de> for UniqueMetadata {
        type Value = BTreeMap<String, Metadata>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a SIMKL metadata object with unique keys")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut rows = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, Metadata>()? {
                if rows.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate SIMKL metadata key"));
                }
            }
            Ok(rows)
        }
    }

    deserializer.deserialize_map(UniqueMetadata)
}

#[derive(Deserialize)]
struct Row {
    simkl_id: NonZeroU64,
    date: When,
    episode: Option<Numbering>,
}
#[derive(Deserialize)]
struct Numbering {
    season: Option<u32>,
    episode: NonZeroU32,
}
#[derive(Deserialize)]
struct Metadata {
    title: String,
    ids: Ids,
    anime_type: Option<String>,
}
#[derive(Deserialize)]
struct Ids {
    simkl_id: NonZeroU64,
    tmdb: Option<Numeric>,
    tvdb: Option<Numeric>,
    anilist: Option<Numeric>,
    mal: Option<Numeric>,
    kitsu: Option<Numeric>,
    anidb: Option<Numeric>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Numeric {
    Number(NonZeroU64),
    Text(String),
}
impl Numeric {
    fn value(&self) -> Result<NonZeroU64> {
        match self {
            Self::Number(n) => Ok(*n),
            Self::Text(s) => s.parse().map_err(|_| Error::Invalid("SIMKL linked ID")),
        }
    }
}

/// The calendar event's time is authoritative for this observation. The title's
/// original metadata release_date and any separate DVD date are *not* that time.
pub fn parse_v2(kind: Kind, bytes: &[u8]) -> Result<Vec<Report>> {
    let file: File = serde_json::from_slice(bytes)?;
    file.calendar
        .into_iter()
        .map(|row| {
            let metadata = file
                .metadata
                .get(&row.simkl_id.to_string())
                .ok_or(Error::Invalid("SIMKL metadata join"))?;
            if metadata.ids.simkl_id != row.simkl_id || metadata.title.trim().is_empty() {
                return Err(Error::Invalid("SIMKL identity"));
            }
            if row.date.instant().is_none() || !row.date.reported().ends_with('Z') {
                return Err(Error::Invalid("SIMKL schedule requires UTC"));
            }
            let episode = row.episode.map(|e| Episode {
                season: e.season,
                number: e.episode,
            });
            let valid = match kind {
                Kind::Television => episode.is_some_and(|e| e.season.is_some()),
                Kind::Movie => episode.is_none(),
                Kind::Anime if metadata.anime_type.as_deref() == Some("movie") => episode.is_none(),
                Kind::Anime => episode.is_some_and(|e| matches!(e.season, None | Some(0))),
            };
            if !valid {
                return Err(Error::Invalid("SIMKL episode numbering"));
            }
            let ids = &metadata.ids;
            let mut links = BTreeMap::new();
            // A TV franchise ID is not necessarily the same work as a numbered anime
            // season. Do not bridge those namespaces implicitly.
            let candidates: &[(Provider, &Option<Numeric>)] = match kind {
                Kind::Anime => &[
                    (Provider::Anilist, &ids.anilist),
                    (Provider::Mal, &ids.mal),
                    (Provider::Kitsu, &ids.kitsu),
                    (Provider::Anidb, &ids.anidb),
                ],
                _ => &[(Provider::Tmdb, &ids.tmdb), (Provider::Tvdb, &ids.tvdb)],
            };
            for (provider, external) in candidates {
                if let Some(value) = external {
                    links.insert(*provider, value.value()?);
                }
            }
            Ok(Report {
                source: Provider::Simkl,
                id: row.simkl_id,
                kind,
                links,
                title: metadata.title.clone(),
                episode,
                edition: Edition::Standard,
                region: None,
                when: row.date,
                confidence: Confidence::Reported,
            })
        })
        .collect()
}
