//! Exact ID lookup, not a title match. See SIMKL's get-anime and
//! get-anime-episodes references and its native anime numbering guide.
use crate::{
    Error, Result,
    http::{Api, Response},
    now,
};
use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
pub struct CatalogEpisode {
    pub simkl_title_id: i64,
    pub title: String,
    pub number: u32,
    pub episode_title: String,
}

/// Verify one explicitly supplied anime title ID and aired regular episode.
/// This is a public lookup (no bearer, account data or local filename).
pub fn review_anime_episode(
    client_id: &str,
    simkl_id: i64,
    episode: u32,
) -> Result<CatalogEpisode> {
    if simkl_id <= 0 || episode == 0 {
        return Err(Error::InvalidId);
    }
    review_with(&Api::new(client_id)?, simkl_id, episode)
}

/// Preview a specific TVDB coordinate against one already-selected SIMKL cour.
pub fn review_anime_tvdb_episode(
    client_id: &str,
    simkl_id: i64,
    season: u32,
    episode: u32,
) -> Result<CatalogEpisode> {
    if simkl_id <= 0 || season == 0 || episode == 0 {
        return Err(Error::InvalidId);
    }
    let api = Api::new(client_id)?;
    let detail = catalog_body(api.anime_catalog(simkl_id, false)?)?;
    let title = parent(&detail, simkl_id)?;
    let episodes = catalog_body(api.anime_catalog(simkl_id, true)?)?;
    tvdb_numbered(&episodes, simkl_id, title, season, episode)
}

fn tvdb_numbered(
    episodes: &Value,
    simkl_title_id: i64,
    title: String,
    season: u32,
    episode: u32,
) -> Result<CatalogEpisode> {
    let mut found = episodes
        .as_array()
        .ok_or(Error::Unresolved)?
        .iter()
        .filter(|row| {
            row["tvdb"]["season"].as_u64() == Some(u64::from(season))
                && row["tvdb"]["episode"].as_u64() == Some(u64::from(episode))
        });
    let row = found.next().ok_or(Error::Unresolved)?;
    let native_number = row["episode"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or(Error::Unresolved)?;
    if found.next().is_some() || row["type"] != "episode" {
        return Err(Error::Unresolved);
    }
    numbered(episodes, simkl_title_id, title, native_number)
}

pub(crate) fn review_with(api: &Api, simkl_id: i64, episode: u32) -> Result<CatalogEpisode> {
    let detail = catalog_body(api.anime_catalog(simkl_id, false)?)?;
    let title = parent(&detail, simkl_id)?;
    let episodes = catalog_body(api.anime_catalog(simkl_id, true)?)?;
    numbered(&episodes, simkl_id, title, episode)
}

fn catalog_body(reply: Response) -> Result<Value> {
    match reply.status {
        200 => Ok(reply.json()),
        429 => Err(Error::Cooldown(
            now()?.saturating_add(
                i64::try_from(reply.retry_after.unwrap_or(86_400).max(1))
                    .unwrap_or(i64::MAX)
                    .saturating_mul(1_000),
            ),
        )),
        _ => Err(Error::Network),
    }
}

fn visible(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|title| !title.trim().is_empty() && !title.chars().any(char::is_control))
}

fn parent(detail: &Value, simkl_id: i64) -> Result<String> {
    if detail["ids"]["simkl"].as_i64() != Some(simkl_id)
        || !matches!(detail["anime_type"].as_str(), Some("tv" | "ona" | "ova"))
    {
        return Err(Error::Unresolved);
    }
    visible(&detail["title"])
        .map(str::to_owned)
        .ok_or(Error::Unresolved)
}

fn numbered(
    episodes: &Value,
    simkl_title_id: i64,
    title: String,
    number: u32,
) -> Result<CatalogEpisode> {
    let entries = episodes.as_array().ok_or(Error::Unresolved)?;
    let mut matches = entries.iter().filter(|row| {
        row["episode"].as_u64() == Some(u64::from(number)) && row["type"] != "special"
    });
    let row = matches.next().ok_or(Error::Unresolved)?;
    if matches.next().is_some()
        || row["type"] != "episode"
        || !row["season"].is_null()
        || row["aired"].as_bool() != Some(true)
        || !row["ids"]["simkl_id"].as_i64().is_some_and(|id| id > 0)
    {
        return Err(Error::Unresolved);
    }
    Ok(CatalogEpisode {
        simkl_title_id,
        title,
        number,
        episode_title: visible(&row["title"]).ok_or(Error::Unresolved)?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_id_and_native_sequence_select_one_regular_aired_episode() {
        let name = parent(
            &json!({
                "title":"Fixture Season 3 Part 2","anime_type":"tv",
                "ids":{"simkl":931899,"tmdb":"1429"}
            }),
            931899,
        )
        .unwrap();
        let row = numbered(
            &json!([
                {"episode":1,"type":"episode","title":"Japanese title 日本語",
                 "aired":true,"ids":{"simkl_id":99111},"tvdb":{"season":3,"episode":13}},
                {"episode":1,"season":0,"type":"special","title":"Special","aired":true,
                 "ids":{"simkl_id":99112}}
            ]),
            931899,
            name,
            1,
        )
        .unwrap();
        assert_eq!(
            (row.simkl_title_id, row.number, row.episode_title.as_str()),
            (931899, 1, "Japanese title 日本語")
        );
    }

    #[test]
    fn split_cour_tvdb_coordinates_need_a_unique_regular_cross_reference() {
        let row = json!({"episode":1,"type":"episode","title":"Synthetic cour start","aired":true,
            "ids":{"simkl_id":97979},"tvdb":{"season":3,"episode":13}});
        let current = json!([row]);
        let got = tvdb_numbered(&current, 931899, "Fixture Cour 2".into(), 3, 13).unwrap();
        assert_eq!((got.simkl_title_id, got.number), (931899, 1));
        assert!(matches!(
            tvdb_numbered(&current, 931899, "Wrong cour".into(), 3, 12),
            Err(Error::Unresolved)
        ));
        assert!(matches!(
            tvdb_numbered(&json!([row, row]), 931899, "Duplicate".into(), 3, 13),
            Err(Error::Unresolved)
        ));
        let mut special = row;
        special["type"] = json!("special");
        assert!(matches!(
            tvdb_numbered(&json!([special]), 931899, "Special".into(), 3, 13),
            Err(Error::Unresolved)
        ));
    }

    #[test]
    fn never_guesses_on_ambiguous_or_wrong_catalog_data() {
        for detail in [
            json!({"title":"Other cour","anime_type":"tv","ids":{"simkl":694485}}),
            json!({"title":"Related movie","anime_type":"movie","ids":{"simkl":931899}}),
            json!({"title":"\u{001b}[31mCould modify terminal","anime_type":"tv","ids":{"simkl":931899}}),
        ] {
            assert!(matches!(parent(&detail, 931899), Err(Error::Unresolved)));
        }
        let good = json!({"episode":403,"type":"episode","title":"Episode 403","aired":true,"ids":{"simkl_id":44}});
        for entries in [
            json!([good, good]),
            json!([{"episode":403,"type":"episode","title":"Next week","aired":false,"ids":{"simkl_id":44}}]),
            json!([{"episode":403,"type":"special","season":0,"title":"Special","aired":true,"ids":{"simkl_id":44}}]),
            json!([{"episode":403,"type":"episode","season":10,"title":"TV-numbered","aired":true,"ids":{"simkl_id":44}}]),
            json!([]),
        ] {
            assert!(matches!(
                numbered(&entries, 38636, "Fixture".into(), 403),
                Err(Error::Unresolved)
            ));
        }
    }
}
