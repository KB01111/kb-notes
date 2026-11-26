use crate::model::{NoteFilter, Notebook, Theme};
use crate::storage::{LoadOutcome, Storage, StorageError};
use std::time::Duration;

pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveState {
    Saved,
    Dirty,
    Saving,
    Error(String),
}

#[derive(Debug)]
struct IdGenerator {
    last_millis: i64,
    counter: u64,
}

impl IdGenerator {
    fn next(&mut self, now: i64) -> String {
        if now > self.last_millis {
            self.last_millis = now;
            self.counter = 0;
        }
        let id = format!("{}-{}-{}", now, std::process::id(), self.counter);
        self.counter += 1;
        id
    }
}

#[derive(Debug)]
pub struct AppState {
    pub notebook: Notebook,
    pub selected_id: Option<String>,
    pub filter: NoteFilter,
    pub query: String,
    pub save_state: SaveState,
    pub startup_message: Option<String>,
    pub confirm_delete: bool,
    dirty_for: Duration,
    ids: IdGenerator,
    storage: Storage,
}

impl AppState {
    pub fn load(storage: Storage) -> Result<Self, StorageError> {
        let (notebook, startup_message) = match storage.load()? {
            LoadOutcome::Loaded(notebook) => (notebook, None),
            LoadOutcome::Missing => (Notebook::default(), None),
            LoadOutcome::Recovered {
                notebook,
                backup_path,
            } => (
                notebook,
                Some(format!(
                    "Recovered from a damaged notes file. Backup: {}",
                    backup_path.display()
                )),
            ),
        };

        let mut state = Self {
            notebook,
            selected_id: None,
            filter: NoteFilter::All,
            query: String::new(),
            save_state: SaveState::Saved,
            startup_message,
            confirm_delete: false,
            dirty_for: Duration::ZERO,
            ids: IdGenerator {
                last_millis: 0,
                counter: 0,
            },
            storage,
        };
        state.selected_id = state.visible_ids().first().cloned();
        Ok(state)
    }

    pub fn visible_ids(&self) -> Vec<String> {
        self.notebook
            .visible_notes(self.filter, &self.query)
            .into_iter()
            .map(|note| note.id.clone())
            .collect()
    }

    pub fn new_note(&mut self, now: i64) {
        let id = self.ids.next(now);
        self.notebook.create_note(id.clone(), now);
        self.filter = NoteFilter::All;
        self.query.clear();
        self.selected_id = Some(id);
        self.confirm_delete = false;
        self.mark_dirty();
    }

    pub fn select_note(&mut self, id: String) {
        if self.notebook.note(&id).is_some() {
            self.selected_id = Some(id);
            self.confirm_delete = false;
        }
    }

    pub fn update_selected_content(&mut self, title: String, body: String, now: i64) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        if self.notebook.update_content(&id, title, body, now) {
            self.mark_dirty();
        }
    }

    pub fn set_query(&mut self, query: String) {
        self.query = query;
        self.ensure_selection_visible();
    }

    pub fn set_filter(&mut self, filter: NoteFilter) {
        self.filter = filter;
        self.ensure_selection_visible();
    }

    pub fn toggle_pinned(&mut self, now: i64) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let Some(note) = self.notebook.note(&id) else {
            return;
        };
        let pinned = !note.pinned;
        if self.notebook.set_pinned(&id, pinned, now) {
            self.mark_dirty();
            self.ensure_selection_visible();
        }
    }

    pub fn toggle_archived(&mut self, now: i64) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let Some(note) = self.notebook.note(&id) else {
            return;
        };
        let archived = !note.archived;
        if self.notebook.set_archived(&id, archived, now) {
            self.mark_dirty();
            self.ensure_selection_visible();
        }
    }

    pub fn delete_selected(&mut self) {
        let Some(id) = self.selected_id.take() else {
            return;
        };
        if self.notebook.delete_note(&id) {
            self.mark_dirty();
        }
        self.confirm_delete = false;
        self.ensure_selection_visible();
    }

    pub fn toggle_theme(&mut self) {
        self.notebook.theme = match self.notebook.theme {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        };
        self.save_now();
    }

    pub fn save_now(&mut self) {
        self.save_state = SaveState::Saving;
        match self.storage.save(&self.notebook) {
            Ok(()) => {
                self.save_state = SaveState::Saved;
                self.dirty_for = Duration::ZERO;
            }
            Err(error) => {
                self.save_state = SaveState::Error(error.to_string());
                self.dirty_for = Duration::ZERO;
            }
        }
    }

    pub fn tick(&mut self, elapsed: Duration) {
        if self.save_state != SaveState::Dirty {
            return;
        }
        self.dirty_for += elapsed;
        if self.dirty_for >= AUTOSAVE_DELAY {
            self.save_now();
        }
    }

    fn mark_dirty(&mut self) {
        self.save_state = SaveState::Dirty;
        self.dirty_for = Duration::ZERO;
    }

    fn ensure_selection_visible(&mut self) {
        let visible = self.visible_ids();
        let selected_is_visible = self
            .selected_id
            .as_ref()
            .is_some_and(|id| visible.iter().any(|visible_id| visible_id == id));
        if !selected_is_visible {
            self.selected_id = visible.first().cloned();
            self.confirm_delete = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NoteFilter;
    use std::time::Duration;

    fn open_app(directory: &tempfile::TempDir) -> AppState {
        AppState::load(Storage::new(directory.path().join("notes.json"))).unwrap()
    }

    fn expected_id(now: i64, counter: u64) -> String {
        format!("{now}-{}-{counter}", std::process::id())
    }

    #[test]
    fn new_note_is_selected_visible_and_dirty() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = open_app(&directory);
        app.new_note(100);
        assert_eq!(
            app.selected_id.as_deref(),
            Some(expected_id(100, 0).as_str())
        );
        assert_eq!(app.visible_ids(), vec![expected_id(100, 0)]);
        assert_eq!(app.save_state, SaveState::Dirty);
    }

    #[test]
    fn autosave_waits_for_the_debounce_window() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = open_app(&directory);
        app.new_note(100);
        app.tick(Duration::from_millis(499));
        assert_eq!(app.save_state, SaveState::Dirty);
        app.tick(Duration::from_millis(1));
        assert_eq!(app.save_state, SaveState::Saved);
    }

    #[test]
    fn archive_removes_note_from_all_and_moves_selection() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = open_app(&directory);
        app.new_note(100);
        let first = app.selected_id.clone().unwrap();
        app.new_note(200);
        let second = app.selected_id.clone().unwrap();
        app.select_note(first.clone());
        app.toggle_archived(300);
        assert_eq!(app.visible_ids(), vec![second]);
        app.set_filter(NoteFilter::Archived);
        assert_eq!(app.visible_ids(), vec![first]);
    }

    #[test]
    fn search_and_theme_changes_persist() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = open_app(&directory);
        app.new_note(100);
        app.update_selected_content("Grocery list".into(), "Milk and bread".into(), 200);
        app.set_query("bread".into());
        assert_eq!(app.visible_ids().len(), 1);
        app.set_query("missing".into());
        assert!(app.visible_ids().is_empty());
        app.toggle_theme();
        assert_eq!(app.save_state, SaveState::Saved);

        let reloaded = open_app(&directory);
        assert_eq!(reloaded.notebook.theme, Theme::Dark);
        assert_eq!(
            reloaded.notebook.note(&expected_id(100, 0)).unwrap().body,
            "Milk and bread"
        );
    }
}
