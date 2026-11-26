use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub pinned: bool,
    pub archived: bool,
}

impl Note {
    pub fn new(id: String, now: i64) -> Self {
        Self {
            id,
            title: String::new(),
            body: String::new(),
            created_at: now,
            updated_at: now,
            pinned: false,
            archived: false,
        }
    }

    pub fn preview(&self, max_chars: usize) -> String {
        self.body
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(max_chars)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteFilter {
    All,
    Pinned,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notebook {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub notes: Vec<Note>,
}

fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

impl Default for Notebook {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            theme: Theme::Light,
            notes: Vec::new(),
        }
    }
}

impl Notebook {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema version {}",
                self.schema_version
            ));
        }

        let mut ids = std::collections::HashSet::new();
        for note in &self.notes {
            if note.id.is_empty() {
                return Err("note id cannot be empty".into());
            }
            if !ids.insert(note.id.as_str()) {
                return Err(format!("duplicate note id {}", note.id));
            }
        }
        Ok(())
    }

    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    pub fn note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().find(|note| note.id == id)
    }

    pub fn create_note(&mut self, id: String, now: i64) -> bool {
        if self.note(&id).is_some() {
            return false;
        }
        self.notes.push(Note::new(id, now));
        true
    }

    pub fn update_content(&mut self, id: &str, title: String, body: String, now: i64) -> bool {
        let Some(note) = self.note_mut(id) else {
            return false;
        };
        if note.title == title && note.body == body {
            return false;
        }
        note.title = title;
        note.body = body;
        note.updated_at = now;
        true
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool, now: i64) -> bool {
        let Some(note) = self.note_mut(id) else {
            return false;
        };
        if note.pinned == pinned {
            return false;
        }
        note.pinned = pinned;
        note.updated_at = now;
        true
    }

    pub fn set_archived(&mut self, id: &str, archived: bool, now: i64) -> bool {
        let Some(note) = self.note_mut(id) else {
            return false;
        };
        if note.archived == archived {
            return false;
        }
        note.archived = archived;
        note.updated_at = now;
        true
    }

    pub fn delete_note(&mut self, id: &str) -> bool {
        let before = self.notes.len();
        self.notes.retain(|note| note.id != id);
        self.notes.len() != before
    }

    pub fn visible_notes(&self, filter: NoteFilter, query: &str) -> Vec<&Note> {
        let query = query.trim().to_lowercase();
        let mut notes = self
            .notes
            .iter()
            .filter(|note| match filter {
                NoteFilter::All | NoteFilter::Pinned => !note.archived,
                NoteFilter::Archived => note.archived,
            })
            .filter(|note| match filter {
                NoteFilter::Pinned => note.pinned,
                _ => true,
            })
            .filter(|note| {
                query.is_empty()
                    || note.title.to_lowercase().contains(&query)
                    || note.body.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();

        notes.sort_by(|left, right| {
            right
                .pinned
                .cmp(&left.pinned)
                .then_with(|| right.updated_at.cmp(&left.updated_at))
                .then_with(|| left.id.cmp(&right.id))
        });
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, updated_at: i64, pinned: bool, archived: bool) -> Note {
        Note {
            id: id.into(),
            title: format!("Title {id}"),
            body: format!("Body {id}"),
            created_at: updated_at - 10,
            updated_at,
            pinned,
            archived,
        }
    }

    #[test]
    fn creates_and_updates_notes_without_touching_unchanged_content() {
        let mut notebook = Notebook::default();
        assert!(notebook.create_note("n1".into(), 100));
        assert!(!notebook.create_note("n1".into(), 101));
        assert!(notebook.update_content("n1", "New title".into(), "New body".into(), 200));
        assert_eq!(notebook.note("n1").unwrap().updated_at, 200);
        assert!(!notebook.update_content("n1", "New title".into(), "New body".into(), 300));
        assert_eq!(notebook.note("n1").unwrap().updated_at, 200);
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn filters_and_sorts_visible_notes() {
        let mut notebook = Notebook::default();
        notebook.notes = vec![
            note("old", 100, false, false),
            note("pinned", 200, true, false),
            note("archived", 300, true, true),
        ];

        let ids = |filter, query| {
            notebook
                .visible_notes(filter, query)
                .into_iter()
                .map(|note| note.id.as_str())
                .collect::<Vec<_>>()
        };

        assert_eq!(ids(NoteFilter::All, ""), vec!["pinned", "old"]);
        assert_eq!(ids(NoteFilter::Pinned, ""), vec!["pinned"]);
        assert_eq!(ids(NoteFilter::Archived, ""), vec!["archived"]);
        assert_eq!(ids(NoteFilter::All, "OLD"), vec!["old"]);
    }

    #[test]
    fn validates_schema_and_unique_nonempty_ids() {
        let mut notebook = Notebook::default();
        assert!(notebook.validate().is_ok());
        notebook.schema_version = 99;
        assert!(notebook.validate().is_err());
        notebook.schema_version = SCHEMA_VERSION;
        notebook.notes = vec![
            note("same", 100, false, false),
            note("same", 200, false, false),
        ];
        assert!(notebook.validate().is_err());
    }

    #[test]
    fn previews_collapse_whitespace_and_limit_characters() {
        let item = note("n1", 100, false, false);
        let item = Note {
            body: "  alpha\n\n beta\t gamma  ".into(),
            ..item
        };
        assert_eq!(item.preview(10), "alpha beta");
    }
}
