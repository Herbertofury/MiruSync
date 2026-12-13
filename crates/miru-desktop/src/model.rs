//! Local library presentation and commands. GPUI owns the view, MiruCore owns all writes.
use miru_core::{Entry, Library, MediaKind};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "mirusync [--db <path>]\nOpen a local MiruSync library. --db overrides MIRUSYNC_DB and the per-user default.";

#[derive(Debug, PartialEq)]
pub enum Launch {
    Help,
    Library(Option<PathBuf>),
}

pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Launch, &'static str> {
    let mut args = args.into_iter();
    let Some(first) = args.next() else {
        return Ok(Launch::Library(None));
    };
    if (first == "--help" || first == "-h") && args.next().is_none() {
        return Ok(Launch::Help);
    }
    if first == "--db"
        && let Some(path) = args.next()
        && !path.is_empty()
        && args.next().is_none()
    {
        return Ok(Launch::Library(Some(path.into())));
    }
    Err(USAGE)
}

pub fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

pub fn parse_clock(raw: &str) -> Result<u64, &'static str> {
    const BAD: &str = "Use M:SS or H:MM:SS, for example 7:05.";
    let parts: Vec<_> = raw.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(BAD);
    }
    let mut seconds = 0u64;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BAD);
        }
        let n: u64 = part.parse().map_err(|_| BAD)?;
        if i > 0 && (part.len() != 2 || n >= 60) {
            return Err(BAD);
        }
        seconds = seconds
            .checked_mul(60)
            .and_then(|s| s.checked_add(n))
            .ok_or(BAD)?;
    }
    seconds
        .checked_mul(1000)
        .filter(|x| *x <= i64::MAX as u64)
        .ok_or(BAD)
}

pub fn kind_name(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Anime => "Anime",
        MediaKind::Movie => "Movie",
        MediaKind::Television => "TV",
        MediaKind::Unknown => "Unclassified",
    }
}

/// Round-trippable local identity, including episode ranges and release years.
pub fn title_with_numbers(e: &Entry) -> String {
    format!(
        "{}{}",
        e.title,
        numbers(e.year, e.season, e.episode, e.episode_end)
    )
}
pub fn numbers(
    year: Option<u32>,
    season: Option<u32>,
    episode: Option<u32>,
    end: Option<u32>,
) -> String {
    let mut out = year.map_or_else(String::new, |year| format!(" ({year})"));
    if let Some(ep) = episode {
        out.push_str(&match season {
            Some(0) => format!(" Special {ep:02}"),
            Some(s) => format!(" S{s:02}E{ep:02}"),
            None => format!(" E{ep:02}"),
        });
        if let Some(end) = end {
            out.push_str(&format!("-{end:02}"));
        }
    }
    out
}

pub fn remaining_ms(e: &Entry, threshold: u8) -> Option<u64> {
    if e.duration_ms == 0 {
        return None;
    }
    let required = (u128::from(e.duration_ms) * u128::from(threshold)).div_ceil(100);
    Some((required as u64).saturating_sub(e.viewed_ms))
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Library,
    Active,
    Continue,
    Favorites,
    Watched,
    Movies,
    TV,
    Anime,
    Unknown,
}
impl Filter {
    pub const ALL: [Self; 9] = [
        Self::Library,
        Self::Active,
        Self::Continue,
        Self::Favorites,
        Self::Watched,
        Self::Movies,
        Self::TV,
        Self::Anime,
        Self::Unknown,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::Active => "Watching now",
            Self::Continue => "In progress",
            Self::Favorites => "Favorites",
            Self::Watched => "Watched",
            Self::Movies => "Movies",
            Self::TV => "Television",
            Self::Anime => "Anime",
            Self::Unknown => "Unclassified",
        }
    }
    pub fn matches(self, e: &Entry) -> bool {
        match self {
            Self::Library => true,
            Self::Active => e.watching || e.playing,
            Self::Continue => !e.watched && (e.viewed_ms > 0 || e.position_ms > 0 || e.watching),
            Self::Favorites => e.favorite,
            Self::Watched => e.watched,
            Self::Movies => e.kind == MediaKind::Movie,
            Self::TV => e.kind == MediaKind::Television,
            Self::Anime => e.kind == MediaKind::Anime,
            Self::Unknown => e.kind == MediaKind::Unknown,
        }
    }
}

#[derive(Default, Copy, Clone, Eq, PartialEq)]
pub enum Sort {
    #[default]
    Recent,
    Name,
    Viewed,
}
impl Sort {
    pub fn next(self) -> Self {
        match self {
            Self::Recent => Self::Name,
            Self::Name => Self::Viewed,
            Self::Viewed => Self::Recent,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Name => "Name",
            Self::Viewed => "Coverage",
        }
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum Edit {
    Add,
    Rename(i64),
    Position(i64),
    Threshold,
}
impl Edit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Title or filename",
            Self::Rename(_) => "Correct title, year or episode",
            Self::Position(_) => "Bookmark time",
            Self::Threshold => "Auto-complete at",
        }
    }
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Add | Self::Rename(_) => "A movie (2025), a series S01E03 or a filename",
            Self::Position(_) => "M:SS or H:MM:SS",
            Self::Threshold => "1 to 100",
        }
    }
}

#[derive(Default, PartialEq)]
pub struct Snapshot {
    pub titles: Vec<Entry>,
    pub threshold: u8,
    pub paused: bool,
}
impl Snapshot {
    fn load(library: &Library) -> miru_core::Result<Self> {
        Ok(Self {
            titles: library.list()?,
            threshold: library.threshold()?,
            paused: library.paused()?,
        })
    }
}

pub struct Model {
    library: Library,
    pub data: Snapshot,
    pub filter: Filter,
    pub sort: Sort,
    pub selected: Option<i64>,
    pub query: String,
    /// Fully materialized, ordered indices into data.titles. Never cap the result set.
    pub visible: Vec<usize>,
    search_keys: Vec<String>,
}

impl Model {
    pub fn open(path: &Path) -> miru_core::Result<Self> {
        let library = Library::open(path)?;
        let data = Snapshot::load(&library)?;
        let mut model = Self {
            library,
            data,
            filter: Filter::Library,
            sort: Sort::Recent,
            selected: None,
            query: String::new(),
            visible: vec![],
            search_keys: vec![],
        };
        model.index();
        Ok(model)
    }

    fn index(&mut self) {
        self.search_keys = self
            .data
            .titles
            .iter()
            .map(|e| title_with_numbers(e).to_lowercase())
            .collect();
        self.refilter();
    }

    pub fn refresh(&mut self) -> miru_core::Result<bool> {
        let data = Snapshot::load(&self.library)?;
        if self.data == data {
            return Ok(false);
        }
        self.data = data;
        self.index();
        Ok(true)
    }

    pub fn refilter(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.visible = self
            .data
            .titles
            .iter()
            .enumerate()
            .filter(|(i, e)| self.filter.matches(e) && self.search_keys[*i].contains(&query))
            .map(|(i, _)| i)
            .collect();
        let titles = &self.data.titles;
        self.visible.sort_unstable_by(|&a, &b| {
            let left = &titles[a];
            let right = &titles[b];
            match self.sort {
                Sort::Name => self.search_keys[a].cmp(&self.search_keys[b]),
                Sort::Recent => right.updated_at_ms.cmp(&left.updated_at_ms),
                Sort::Viewed => right.coverage_percent().total_cmp(&left.coverage_percent()),
            }
            .then_with(|| right.id.cmp(&left.id))
        });
        if !self
            .visible
            .iter()
            .any(|&i| Some(titles[i].id) == self.selected)
        {
            self.selected = self.visible.first().map(|&i| titles[i].id);
        }
    }

    pub fn selected(&self) -> Option<&Entry> {
        self.data
            .titles
            .iter()
            .find(|e| Some(e.id) == self.selected)
    }

    pub fn save(&mut self, edit: Edit, value: &str) -> Result<&'static str, String> {
        let v = value.trim();
        let (entry, message) = match edit {
            Edit::Add => (
                Some(self.library.add(v).map_err(|e| e.to_string())?),
                "Saved to library",
            ),
            Edit::Rename(id) => (
                Some(self.library.rename(id, v).map_err(|e| e.to_string())?),
                "Identification corrected",
            ),
            Edit::Position(id) => {
                let ms = parse_clock(v)?;
                let e = self
                    .data
                    .titles
                    .iter()
                    .find(|e| e.id == id)
                    .ok_or("This item is no longer available.")?;
                if e.duration_ms > 0 && ms > e.duration_ms {
                    return Err("Bookmark exceeds the known duration.".into());
                }
                // Preserve sub-second precision when the displayed value is unchanged.
                let ms = if clock(e.position_ms) == v {
                    e.position_ms
                } else {
                    ms
                };
                (
                    Some(
                        self.library
                            .set_position(id, ms)
                            .map_err(|e| e.to_string())?,
                    ),
                    "Bookmark saved",
                )
            }
            Edit::Threshold => {
                let p = v
                    .parse::<u8>()
                    .ok()
                    .filter(|n| (1..=100).contains(n))
                    .ok_or("Choose a whole percent from 1 to 100.")?;
                self.library.set_threshold(p).map_err(|e| e.to_string())?;
                (None, "Completion threshold saved")
            }
        };
        if let Some(e) = entry {
            self.selected = Some(e.id);
            if matches!(edit, Edit::Add | Edit::Rename(_)) {
                self.filter = Filter::Library;
                self.query.clear();
            }
        }
        self.refresh().map_err(|e| e.to_string())?;
        self.refilter();
        Ok(message)
    }

    pub fn set_favorite(&mut self, id: i64, value: bool) -> miru_core::Result<()> {
        self.library.set_favorite(id, value)?;
        self.refresh().map(|_| ())
    }
    pub fn set_watched(&mut self, id: i64, value: bool) -> miru_core::Result<()> {
        self.library.set_watched(id, value)?;
        self.refresh().map(|_| ())
    }
    pub fn toggle_pause(&mut self) -> miru_core::Result<()> {
        self.library.set_paused(!self.data.paused)?;
        self.refresh().map(|_| ())
    }
}
