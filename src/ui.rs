use crate::app::{AppState, SaveState};
use crate::model::{NoteFilter, Theme};
use crate::storage::Storage;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const ROW_HEIGHT: f32 = 76.0;

pub fn run(storage: Storage) -> Result<(), String> {
    let state = AppState::load(storage).map_err(|error| error.to_string())?;

    rust_glass::run(
        Options {
            title: "KB-Notes".into(),
            size: (1120.0, 760.0),
            min_size: (860.0, 620.0),
            vsync: true,
            low_power: false,
        },
        NotesApp::new(state),
    )
}

struct NotesApp {
    state: AppState,
    title: String,
    body: String,
    editor_note: Option<String>,
    last_frame: Instant,
}

impl NotesApp {
    fn new(state: AppState) -> Self {
        Self {
            state,
            title: String::new(),
            body: String::new(),
            editor_note: None,
            last_frame: Instant::now(),
        }
    }

    fn apply_theme(&self, ctx: &mut Context) {
        ctx.theme.dark = self.state.notebook.theme == Theme::Dark;
        ctx.theme.accent = Color::hex(0x4F8A68);
        ctx.theme.frost = 0.35;
    }

    fn sync_editor(&mut self) {
        if self.editor_note == self.state.selected_id {
            return;
        }

        self.editor_note = self.state.selected_id.clone();
        match self
            .state
            .selected_id
            .as_ref()
            .and_then(|id| self.state.notebook.note(id))
        {
            Some(note) => {
                self.title = note.title.clone();
                self.body = note.body.clone();
            }
            None => {
                self.title.clear();
                self.body.clear();
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &mut Context) {
        if !ctx.input.modifiers.command {
            return;
        }

        if ctx.input.take_key(Key::Char('n')) {
            self.state.new_note(unix_millis());
            self.sync_editor();
            ctx.toast(Some(Icon::Plus), "New note");
        }

        if ctx.input.take_key(Key::Char('s')) {
            self.state.save_now();
            if let Some((icon, message)) = save_feedback(&self.state.save_state) {
                ctx.toast(Some(icon), &message);
            }
        }
    }
}

impl App for NotesApp {
    fn setup(&mut self, ctx: &mut Context) {
        self.apply_theme(ctx);
        if let Some(message) = self.state.startup_message.take() {
            ctx.toast(Some(Icon::Warning), message);
        }
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let elapsed = self.last_frame.elapsed();
        self.last_frame = Instant::now();
        self.state.tick(elapsed);

        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        self.sync_editor();

        let screen = ctx.screen;
        let (start, end) = if self.state.notebook.theme == Theme::Dark {
            (Color::gray(0.10), Color::gray(0.04))
        } else {
            (Color::hex(0xF4EFE7), Color::hex(0xE7E0F2))
        };
        ctx.background()
            .gradient(screen.expand(64.0), 0.0, start, end, vec2(0.6, 0.8));

        let [nav_rect, list_rect, editor_rect] = panes(screen.width(), screen.height());
        let focus_search = ctx.input.modifiers.command && ctx.input.take_key(Key::Char('k'));

        Panel::new("nav", nav_rect).padding(16.0).show(ctx, |ui| {
            ui.label("KB-Notes");
            ui.label("A quiet place for your thoughts.");

            if ui.prominent_button("New note").clicked() {
                self.state.new_note(unix_millis());
            }

            let mut query = self.state.query.clone();
            let search = ui.search_field(&mut query, "Search notes");
            if search.changed() {
                self.state.set_query(query);
            }
            if focus_search {
                ui.ctx.set_focus(Some(search.id));
                ui.ctx.request_repaint();
            }

            let views = [
                (Icon::Grid, "All notes"),
                (Icon::Star, "Pinned"),
                (Icon::Folder, "Archived"),
            ];
            let mut selected_view = match self.state.filter {
                NoteFilter::All => 0,
                NoteFilter::Pinned => 1,
                NoteFilter::Archived => 2,
            };
            if nav_list(ui, &mut selected_view, &views) {
                self.state.set_filter(match selected_view {
                    1 => NoteFilter::Pinned,
                    2 => NoteFilter::Archived,
                    _ => NoteFilter::All,
                });
            }

            let theme_button = ui.icon_button(if self.state.notebook.theme == Theme::Dark {
                Icon::Moon
            } else {
                Icon::Sun
            });
            if theme_button.tip(ui, "Toggle theme").clicked() {
                self.state.toggle_theme();
            }
        });

        let notes = self
            .state
            .notebook
            .visible_notes(self.state.filter, &self.state.query)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();

        Panel::new("note-list", list_rect)
            .padding(14.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Notes");
                    ui.horizontal_right(|ui| {
                        ui.label(&format!("{} total", notes.len()));
                    });
                });

                if notes.is_empty() {
                    ui.label("No notes found.");
                    return;
                }

                ui.spacing = 0.0;
                ScrollArea::new()
                    .id("notes-list")
                    .insets(8.0, 8.0)
                    .show_rows(ui, ROW_HEIGHT, notes.len(), |ui, rows| {
                        for index in rows {
                            let note = &notes[index];
                            let width = ui.available_width();
                            let row = ui.alloc(vec2(width, ROW_HEIGHT));
                            ui.in_rect(("note-row", note.id.as_str()), row, |ui| {
                                let title = if note.title.trim().is_empty() {
                                    "Untitled".to_string()
                                } else {
                                    note.title.clone()
                                };
                                let label = if note.pinned {
                                    format!("★ {title}")
                                } else {
                                    title
                                };
                                let selected =
                                    self.state.selected_id.as_deref() == Some(note.id.as_str());
                                let response = ui.add(
                                    Button::new(&label)
                                        .id(Id::new(("select-note", note.id.as_str())))
                                        .selected(selected),
                                );
                                if response.clicked() {
                                    self.state.select_note(note.id.clone());
                                }
                                ui.label(&note.preview(56));
                            });
                        }
                    });
            });

        self.sync_editor();

        let selected_note = self
            .state
            .selected_id
            .as_ref()
            .and_then(|id| self.state.notebook.note(id))
            .cloned();
        let status = match &self.state.save_state {
            SaveState::Saved => "Saved locally".to_string(),
            SaveState::Dirty | SaveState::Saving => "Saving…".to_string(),
            SaveState::Error(error) => format!("Save failed: {error}"),
        };

        let toolbar_height = 54.0;
        let toolbar =
            Rect::from_min_size(editor_rect.min, vec2(editor_rect.width(), toolbar_height));
        Panel::new("editor-toolbar", toolbar)
            .padding(12.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(note) = &selected_note {
                        if ui
                            .add(
                                Button::new(if note.pinned { "Unpin" } else { "Pin" })
                                    .icon(Icon::Star)
                                    .id(Id::new("toggle-pin")),
                            )
                            .clicked()
                        {
                            self.state.toggle_pinned(unix_millis());
                        }

                        let archive_label = if note.archived { "Restore" } else { "Archive" };
                        if ui
                            .add(
                                Button::new(archive_label)
                                    .icon(Icon::Folder)
                                    .id(Id::new("toggle-archive")),
                            )
                            .clicked()
                        {
                            self.state.toggle_archived(unix_millis());
                        }

                        if ui
                            .add(
                                Button::new("Delete")
                                    .icon(Icon::Trash)
                                    .tinted(Color::RED)
                                    .id(Id::new("ask-delete")),
                            )
                            .clicked()
                        {
                            self.state.confirm_delete = true;
                        }
                    }

                    ui.horizontal_right(|ui| {
                        ui.label(&status);
                    });
                });
            });

        let body_rect = Rect::from_min_size(
            vec2(
                editor_rect.min.x + 8.0,
                editor_rect.min.y + toolbar_height + 12.0,
            ),
            vec2(
                (editor_rect.width() - 16.0).max(1.0),
                (editor_rect.height() - toolbar_height - 20.0).max(1.0),
            ),
        );
        let editor_key = self.state.selected_id.clone().unwrap_or_default();
        region(ctx, ("editor-body", editor_key.as_str()), body_rect, |ui| {
            if selected_note.is_none() {
                ui.label("Create or select a note to begin.");
                if ui.prominent_button("New note").clicked() {
                    self.state.new_note(unix_millis());
                }
                return;
            }

            let title = ui.text_edit(&mut self.title, "Untitled");
            let body = ui.add(
                TextEdit::new(&mut self.body)
                    .hint("Start writing…")
                    .rows(12)
                    .width(ui.available_width()),
            );
            if title.changed() || body.changed() {
                self.state.update_selected_content(
                    self.title.clone(),
                    self.body.clone(),
                    unix_millis(),
                );
            }
        });

        if let Some(button) = alert(
            ctx,
            Id::new("confirm-delete"),
            &mut self.state.confirm_delete,
            "Delete note?",
            "This cannot be undone.",
            &["Cancel", "Delete"],
        ) && button == 1
        {
            self.state.delete_selected();
            ctx.toast(Some(Icon::Trash), "Note deleted");
        }

        if matches!(self.state.save_state, SaveState::Dirty | SaveState::Saving) {
            ctx.request_repaint();
        }
    }
}

fn panes(width: f32, height: f32) -> [Rect; 3] {
    let margin = 14.0;
    let gap = 14.0;
    let pane_height = (height - margin * 2.0).max(1.0);
    let inner_width = (width - margin * 2.0 - gap * 2.0).max(1.0);
    let nav_width = (inner_width * 0.18).clamp(160.0, 220.0);
    let list_width = (inner_width * 0.27).clamp(240.0, 320.0);
    let editor_width = (inner_width - nav_width - list_width).max(1.0);

    let nav = Rect::from_min_size(vec2(margin, margin), vec2(nav_width, pane_height));
    let list = Rect::from_min_size(vec2(nav.max.x + gap, margin), vec2(list_width, pane_height));
    let editor = Rect::from_min_size(
        vec2(list.max.x + gap, margin),
        vec2(editor_width, pane_height),
    );
    [nav, list, editor]
}

fn save_feedback(save_state: &SaveState) -> Option<(Icon, String)> {
    match save_state {
        SaveState::Saved => Some((Icon::Check, "Saved locally".to_string())),
        SaveState::Error(error) => Some((Icon::Warning, error.clone())),
        SaveState::Dirty | SaveState::Saving => None,
    }
}

fn unix_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_fit_the_minimum_window_without_overlapping() {
        let [nav, list, editor] = panes(860.0, 620.0);

        assert_eq!(nav.min.x, 14.0);
        assert_eq!(nav.min.y, 14.0);
        assert!(nav.max.x < list.min.x);
        assert!(list.max.x < editor.min.x);
        assert!(editor.max.x <= 860.0);
        assert!(editor.max.y <= 620.0);
        assert!(editor.width() >= 400.0);
    }

    #[test]
    fn manual_save_feedback_matches_save_state() {
        let (_, saved) = save_feedback(&SaveState::Saved).unwrap();
        assert_eq!(saved, "Saved locally");

        let (_, error) = save_feedback(&SaveState::Error("disk full".to_string())).unwrap();
        assert_eq!(error, "disk full");
        assert!(save_feedback(&SaveState::Dirty).is_none());
        assert!(save_feedback(&SaveState::Saving).is_none());
    }
}
