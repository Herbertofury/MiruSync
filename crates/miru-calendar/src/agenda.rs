use crate::{
    Calendar, Confidence, Date, Error, Interest, Kind, Provider, Release, Result, TimeZone, Zoned,
};

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum Audience {
    #[default]
    All,
    Followed,
    Watching,
    Watchlist,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Quarter {
    Winter,
    Spring,
    Summer,
    Fall,
}

impl Quarter {
    pub fn of(day: Date) -> Self {
        match day.month() {
            1..=3 => Self::Winter,
            4..=6 => Self::Spring,
            7..=9 => Self::Summer,
            _ => Self::Fall,
        }
    }
}

/// Date ranges are inclusive in the viewer's IANA zone, with no hidden horizon.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub from: Option<Date>,
    pub through: Option<Date>,
    pub kind: Option<Kind>,
    pub source: Option<Provider>,
    pub audience: Audience,
    pub confirmed_only: bool,
    pub returning_only: bool,
    pub search: String,
    /// Local anime release quarter; not a guess at the series' original debut.
    pub anime_quarter: Option<(i16, Quarter)>,
}

#[derive(Debug)]
pub struct Agenda<'a> {
    pub(crate) items: Vec<AgendaItem<'a>>,
}

impl<'a> Agenda<'a> {
    pub fn items(&self) -> &[AgendaItem<'a>] {
        &self.items
    }
}

#[derive(Debug)]
pub struct AgendaItem<'a> {
    pub release: &'a Release,
    pub day: Date,
    /// A date-only schedule intentionally has no invented local midnight.
    pub local: Option<Zoned>,
}

impl Calendar {
    pub fn agenda(&self, zone: &str, filter: &Filter) -> Result<Agenda<'_>> {
        if filter.from.zip(filter.through).is_some_and(|(a, b)| a > b) {
            return Err(Error::Invalid("date range"));
        }
        let zone = TimeZone::get(zone).map_err(|_| Error::UnknownZone)?;
        let query = filter.search.trim().to_lowercase();
        let mut items = Vec::new();
        for release in &self.releases {
            let report = release.preferred();
            let follows = release.interests();
            let audience = match filter.audience {
                Audience::All => true,
                Audience::Followed => !follows.is_empty(),
                Audience::Watching => follows.contains(&Interest::Watching),
                Audience::Watchlist => follows.contains(&Interest::Watchlist),
            };
            if !audience
                || (filter.returning_only && !report.is_returning_premiere())
                || filter.kind.is_some_and(|k| k != report.kind)
                || filter
                    .source
                    .is_some_and(|p| !release.reports().iter().any(|r| r.source == p))
                || (filter.confirmed_only
                    && (report.confidence != Confidence::Confirmed || release.conflict()))
                || (!query.is_empty()
                    && !release
                        .reports()
                        .iter()
                        .any(|r| r.label().to_lowercase().contains(&query)))
            {
                continue;
            }
            let local = report.when.in_zone(&zone);
            let day = local
                .as_ref()
                .map_or_else(|| report.when.day_in(&zone), Zoned::date);
            if filter.from.is_some_and(|d| d > day)
                || filter.through.is_some_and(|d| d < day)
                || filter.anime_quarter.is_some_and(|q| {
                    report.kind != Kind::Anime || q != (day.year(), Quarter::of(day))
                })
            {
                continue;
            }
            items.push(AgendaItem {
                release,
                day,
                local,
            });
        }
        // Compare actual instants within a day, including both sides of a DST fold.
        items.sort_by_key(|item| {
            (
                item.day,
                item.release.preferred().when.instant(),
                item.release.uid(),
            )
        });
        Ok(Agenda { items })
    }
}
