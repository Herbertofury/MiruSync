//! File import and bulk status changes use a review step. Selection is a snapshot:
//! no new watcher event can silently broaden an action already shown to the user.

use crate::model::{Model, kind_name, numbers, title_with_numbers};
use miru_core::{Entry, identify, is_video_filename};
use std::{collections::HashSet, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    Import,
    Mark(bool),
}

#[derive(Debug)]
enum Target {
    File(String),
    Entry(Entry),
}

#[derive(Debug)]
pub struct Choice {
    pub label: String,
    pub subtitle: String,
    pub selected: bool,
    target: Target,
}

#[derive(Debug)]
pub struct Review {
    pub rows: Vec<Choice>,
    pub files: bool,
    pub skipped: usize,
}

impl Review {
    /// Keep only filenames. Do not read file content, ask a provider or persist a path.
    pub fn import(paths: &[PathBuf]) -> Result<Self, &'static str> {
        let mut seen = HashSet::new();
        let rows: Vec<_> = paths
            .iter()
            .filter_map(|path| {
                // Validate before stripping a path: an HTTPS URL can end in a
                // valid filename too. Never retain directories of either style.
                let candidate = path.to_str()?;
                if !is_video_filename(candidate) {
                    return None;
                }
                let leaf = candidate.rsplit(['/', '\\']).next()?;
                let identity = identify(leaf).ok()?;
                if !seen.insert(leaf) {
                    return None;
                }
                let label = format!(
                    "{}{}",
                    identity.title,
                    numbers(
                        identity.year,
                        identity.season,
                        identity.episode,
                        identity.episode_end
                    )
                );
                Some(Choice {
                    label,
                    subtitle: format!("{}  ·  {leaf}", kind_name(identity.kind)),
                    selected: true,
                    target: Target::File(leaf.into()),
                })
            })
            .collect();
        if rows.is_empty() {
            return Err(
                "No recognizable video filenames. Select videos such as .mp4, .mkv or .webm, or add the title manually.",
            );
        }
        Ok(Self {
            skipped: paths.len() - rows.len(),
            rows,
            files: true,
        })
    }

    pub fn statuses(model: &Model) -> Self {
        let rows = model
            .visible
            .iter()
            .map(|&i| {
                let e = &model.data.titles[i];
                Choice {
                    label: title_with_numbers(e),
                    subtitle: format!(
                        "{}  ·  {}",
                        kind_name(e.kind),
                        if e.watched { "Watched" } else { "Unwatched" }
                    ),
                    selected: false,
                    target: Target::Entry(e.clone()),
                }
            })
            .collect();
        Self {
            rows,
            files: false,
            skipped: 0,
        }
    }

    pub fn selected(&self) -> usize {
        self.rows.iter().filter(|r| r.selected).count()
    }

    pub fn select_all(&mut self, value: bool) {
        for row in &mut self.rows {
            row.selected = value;
        }
    }

    pub fn toggle(&mut self, index: usize) {
        if let Some(row) = self.rows.get_mut(index) {
            row.selected = !row.selected;
        }
    }

    pub fn apply(&self, model: &mut Model, operation: Apply) -> Result<String, String> {
        if self.selected() == 0 {
            return Err("Select at least one item.".into());
        }
        let selected = self.rows.iter().filter(|r| r.selected);
        match operation {
            Apply::Import if self.files => {
                let titles: Vec<_> = selected
                    .filter_map(|row| match &row.target {
                        Target::File(leaf) => Some(leaf.as_str()),
                        _ => None,
                    })
                    .collect();
                model.import_titles(&titles)
            }
            Apply::Mark(watched) if !self.files => {
                // MiruCore compares these snapshots and commits the changes inside
                // one write transaction. No second writer can slip in between.
                let rows: Vec<_> = selected
                    .filter_map(|row| match &row.target {
                        Target::Entry(entry) => Some(entry.clone()),
                        _ => None,
                    })
                    .collect();
                let changed = model
                    .apply_statuses(&rows, watched)
                    .map_err(|e| e.to_string())?;
                Ok(format!("{changed} updated"))
            }
            _ => Err("This action does not apply to the current review.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::Library;

    #[test]
    fn import_keeps_only_recognized_leaves_and_changes_nothing_until_confirmed() {
        let mut m = Model::open(std::path::Path::new(":memory:")).unwrap();
        let paths = [
            "/never-read/夜明け.E03.mKv",
            "/private/Example.S02E04.mp4",
            "/private/skip.mp4.exe",
            "/another/Example.S02E04.mp4",
            r"C:\private\clip.WEBM",
            "https://private.example/not-a-file.mp4",
            "file:///private/uri.mkv",
        ]
        .map(PathBuf::from);
        let mut r = Review::import(&paths).unwrap();
        assert_eq!(r.skipped, 4);
        assert_eq!(r.selected(), 3);
        assert!(!format!("{r:?}").contains("private"));
        assert!(m.data.titles.is_empty());
        r.toggle(2);
        r.apply(&mut m, Apply::Import).unwrap();
        assert_eq!(m.data.titles.len(), 2);
        assert!(m.data.titles.iter().all(|e| !e.watched && e.viewed_ms == 0));
        r.apply(&mut m, Apply::Import).unwrap();
        assert_eq!(m.data.titles.len(), 2);
        assert!(Review::import(&[PathBuf::from("note.txt")]).is_err());
    }

    #[test]
    fn visible_status_review_excludes_unselected_filtered_and_new_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("review.db");
        let other = Library::open(&path).unwrap();
        other
            .add_many(&["Aster E02", "Aster E03", "Boreal E01", "Aster E04"])
            .unwrap();
        let mut m = Model::open(&path).unwrap();
        m.query = "aster".to_string();
        m.refilter();
        let mut r = Review::statuses(&m);
        assert_eq!(r.rows.len(), 3);
        assert!(r.apply(&mut m, Apply::Mark(true)).is_err());
        r.select_all(true);
        r.toggle(0);
        other.add("Aster E05").unwrap();
        r.apply(&mut m, Apply::Mark(true)).unwrap();
        let now = other.list().unwrap();
        assert_eq!(now.iter().filter(|e| e.watched).count(), 2);
        assert!(
            now.iter()
                .filter(|e| e.watched)
                .all(|e| e.title == "Aster" && e.episode != Some(5))
        );
        assert!(r.apply(&mut m, Apply::Mark(false)).is_err());
    }

    #[test]
    fn a_changed_identity_blocks_the_entire_bulk_write() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("changed.db");
        let other = Library::open(&path).unwrap();
        let added = other.add_many(&["Poppy", "Grove"]).unwrap();
        let mut m = Model::open(&path).unwrap();
        let mut r = Review::statuses(&m);
        r.select_all(true);
        other.rename(added[0].id, "New name").unwrap();
        assert!(r.apply(&mut m, Apply::Mark(true)).is_err());
        assert!(other.list().unwrap().iter().all(|e| !e.watched));
    }
}
