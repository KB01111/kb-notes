use crate::app::{AppState, SaveState};
use crate::model::{Note, NoteFilter, Theme};
use crate::storage::Storage;
use rust_glass::access::Role;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const ROW_HEIGHT: f32 = 96.0;
const PANEL_MARGIN: f32 = 18.0;
const PANEL_GAP: f32 = 14.0;
const EDITOR_CHROME: f32 = 190.0;

pub fn run(storage: Storage) -> Result<(), String> {
    let state = AppState::load(storage).map_err(|error| error.to_string())?;

    rust_glass::run(
        Options {
            title: "KB Notes".into(),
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
        let dark = self.state.notebook.theme == Theme::Dark;
        ctx.theme.dark = dark;
        ctx.theme.accent = if dark {
            Color::hex(0x4F8A68)
        } else {
            Color::hex(0x2F6B4F)
        };
        ctx.theme.frost = 0.24;
        ctx.theme.body = 15.0;
        ctx.theme.caption = 11.5;
        ctx.theme.title = 30.0;
        ctx.theme.control_height = 38.0;
        ctx.theme.spacing = 9.0;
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

    fn create_note(&mut self) {
        if !self.state.query.is_empty() {
            self.state.set_query(String::new());
        }
        if self.state.filter != NoteFilter::All {
            self.state.set_filter(NoteFilter::All);
        }
        self.state.new_note(unix_millis());
        self.sync_editor();
    }

    fn handle_shortcuts(&mut self, ctx: &mut Context) {
        if !ctx.input.modifiers.command {
            return;
        }

        if ctx.input.take_key(Key::Char('n')) {
            self.create_note();
            ctx.toast(Some(Icon::Plus), "New note");
        }

        if ctx.input.take_key(Key::Char('s')) {
            self.state.save_now();
            if let Some((icon, message)) = save_feedback(&self.state.save_state) {
                ctx.toast(Some(icon), &message);
            }
        }
    }

    fn show_sidebar(&mut self, ctx: &mut Context, rect: Rect, focus_search: bool) {
        let material = ctx.theme.thick.tinted(if ctx.theme.dark {
            Color::hex(0x22342B).alpha(0.10)
        } else {
            Color::hex(0xFFFBF2).alpha(0.12)
        });

        Panel::new("nav", rect)
            .padding(18.0)
            .corner(Corner::Radius(28.0))
            .material(material)
            .show(ctx, |ui| {
                ui.spacing = 10.0;

                ui.horizontal(|ui| {
                    let mark = ui.alloc(vec2(42.0, 42.0));
                    let accent = ui.ctx.theme.accent;
                    ui.painter().fill(mark, Corner::Radius(13.0), accent);
                    let letter = ui.layout_text("K", &TextStyle::new(21.0).weight(Weight::Bold));
                    ui.painter().text_centered(mark, &letter, Color::WHITE, 1.0);

                    let width = ui.available_width().max(80.0);
                    ui.vertical(width, |ui| {
                        ui.spacing = 1.0;
                        ui.text_with(
                            "KB Notes",
                            TextStyle::new(19.0).weight(Weight::Semibold),
                            ui.surface.text(),
                        );
                        ui.caption("Local notebook");
                    });
                });

                ui.space(8.0);

                let width = ui.available_width();
                if ui
                    .add(
                        Button::new("New note")
                            .icon(Icon::Plus)
                            .prominent()
                            .large()
                            .width(width),
                    )
                    .clicked()
                {
                    self.create_note();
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
                ui.caption("Ctrl K to search");

                ui.space(4.0);
                ui.text_with(
                    "LIBRARY",
                    TextStyle::new(10.5).weight(Weight::Semibold),
                    ui.surface.secondary(),
                );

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
                if show_nav_list(ui, &mut selected_view, &views) {
                    self.state.set_filter(match selected_view {
                        1 => NoteFilter::Pinned,
                        2 => NoteFilter::Archived,
                        _ => NoteFilter::All,
                    });
                }

                let footer_height = 62.0;
                let footer = Rect::from_min_size(
                    vec2(ui.max.min.x, ui.max.max.y - footer_height),
                    vec2(ui.max.width(), footer_height),
                );
                ui.in_rect(("nav-footer", 0), footer, |ui| {
                    let dark = self.state.notebook.theme == Theme::Dark;
                    let (label, icon) = if dark {
                        ("Light mode", Icon::Sun)
                    } else {
                        ("Dark mode", Icon::Moon)
                    };
                    let width = ui.available_width();
                    if ui
                        .add(
                            Button::new(label)
                                .icon(icon)
                                .small()
                                .width(width)
                                .id(Id::new("theme-toggle")),
                        )
                        .tip(ui, "Switch appearance")
                        .clicked()
                    {
                        self.state.toggle_theme();
                    }
                    ui.space(4.0);
                    ui.caption("Stored on this device");
                });
            });
    }

    fn show_note_list(&mut self, ctx: &mut Context, rect: Rect, notes: &[Note]) {
        let material = ctx.theme.regular.tinted(if ctx.theme.dark {
            Color::hex(0x23362C).alpha(0.08)
        } else {
            Color::hex(0xFFFBF3).alpha(0.10)
        });
        let now = unix_millis();

        Panel::new("note-list", rect)
            .padding(18.0)
            .corner(Corner::Radius(28.0))
            .material(material)
            .show(ctx, |ui| {
                ui.spacing = 6.0;
                ui.horizontal(|ui| {
                    ui.text_with(
                        "Notes",
                        TextStyle::new(19.0).weight(Weight::Semibold),
                        ui.surface.text(),
                    );
                    ui.horizontal_right(|ui| {
                        let count = notes.len();
                        ui.caption(&format!(
                            "{count} note{}",
                            if count == 1 { "" } else { "s" }
                        ));
                    });
                });
                ui.caption(filter_caption(self.state.filter));

                if notes.is_empty() {
                    ui.space(14.0);
                    ui.text_with(
                        "Nothing here yet",
                        TextStyle::new(17.0).weight(Weight::Semibold),
                        ui.surface.text(),
                    );
                    ui.secondary("Create a note, or try a different search.");
                    return;
                }

                ui.spacing = 0.0;
                ScrollArea::new()
                    .id("notes-list")
                    .insets(4.0, 4.0)
                    .show_rows(ui, ROW_HEIGHT, notes.len(), |ui, rows| {
                        for index in rows {
                            let note = &notes[index];
                            let row = ui.alloc(vec2(ui.available_width(), ROW_HEIGHT));
                            let id = ui.make_id(("note-row", note.id.as_str()));
                            let response = ui.interact(id, row, Sense::Click);
                            let selected =
                                self.state.selected_id.as_deref() == Some(note.id.as_str());

                            let background = if selected {
                                ui.ctx.theme.accent.alpha(if ui.ctx.theme.dark {
                                    0.20
                                } else {
                                    0.13
                                })
                            } else if response.hovered() {
                                ui.surface.fill().fade(0.55)
                            } else {
                                Color::TRANSPARENT
                            };
                            if background != Color::TRANSPARENT {
                                ui.painter().fill(
                                    row.shrink(2.0),
                                    Corner::Radius(20.0),
                                    background,
                                );
                            }
                            if selected {
                                let stripe = Rect::from_min_size(
                                    vec2(row.min.x + 1.0, row.min.y + 18.0),
                                    vec2(3.0, (row.height() - 36.0).max(1.0)),
                                );
                                let accent = ui.ctx.theme.accent;
                                ui.painter().fill(stripe, Corner::Capsule, accent);
                            }

                            let title = if note.title.trim().is_empty() {
                                "Untitled".to_string()
                            } else {
                                note.title.trim().to_string()
                            };
                            let title = if note.pinned {
                                format!("★  {title}")
                            } else {
                                title
                            };
                            let preview = card_preview(note);
                            let relative = relative_time(note.updated_at, now);
                            let meta = if preview.is_empty() {
                                relative
                            } else {
                                format!("{relative}  ·  {preview}")
                            };
                            let content = Rect::from_min_size(
                                vec2(row.min.x + 18.0, row.min.y + 14.0),
                                vec2(
                                    (row.width() - 34.0).max(1.0),
                                    (row.height() - 24.0).max(1.0),
                                ),
                            );
                            ui.in_rect(("note-content", note.id.as_str()), content, |ui| {
                                ui.spacing = 3.0;
                                ui.text_with(
                                    &title,
                                    TextStyle::new(15.0).weight(Weight::Semibold),
                                    ui.surface.text(),
                                );
                                ui.text_with(&meta, TextStyle::new(11.5), ui.surface.secondary());
                            });

                            if let Some(node) = ui.access(id, Role::Button, row) {
                                node.label(&title).selected(selected);
                            }
                            ui.focus_ring(id, row, Corner::Radius(20.0));
                            if response.clicked() {
                                self.state.select_note(note.id.clone());
                            }
                        }
                    });
            });
    }

    fn show_editor(&mut self, ctx: &mut Context, rect: Rect, selected: &Option<Note>) {
        let material = ctx.theme.regular.tinted(if ctx.theme.dark {
            Color::hex(0x1B2A22).alpha(0.08)
        } else {
            Color::hex(0xFFFDF8).alpha(0.08)
        });

        Panel::new("editor", rect)
            .padding(22.0)
            .corner(Corner::Radius(30.0))
            .material(material)
            .show(ctx, |ui| {
                ui.spacing = 8.0;

                let Some(note) = selected.as_ref() else {
                    self.show_empty_editor(ui);
                    return;
                };

                self.show_editor_header(ui, note);

                let panel_surface = ui.surface;
                let content_surface = Surface::Content {
                    dark: ui.ctx.theme.dark,
                };
                ui.surface = content_surface;
                let title_changed = self.title_field(ui);
                ui.surface = panel_surface;
                ui.separator();

                let rows = editor_body_rows(ui.max.height(), ui.ctx.theme.body);
                ui.surface = content_surface;
                let body = ui.add(
                    TextEdit::new(&mut self.body)
                        .hint("Start writing…")
                        .rows(rows)
                        .width(ui.available_width()),
                );
                ui.surface = panel_surface;
                if title_changed || body.changed() {
                    self.state.update_selected_content(
                        self.title.clone(),
                        self.body.clone(),
                        unix_millis(),
                    );
                }

                self.show_editor_footer(ui);
            });
    }

    fn show_editor_header(&mut self, ui: &mut Ui, note: &Note) {
        let meta = if note.archived {
            format!(
                "ARCHIVED  ·  {}",
                relative_time(note.updated_at, unix_millis())
            )
        } else {
            relative_time(note.updated_at, unix_millis()).to_uppercase()
        };
        ui.horizontal(|ui| {
            ui.text_with(
                &meta,
                TextStyle::new(10.5).weight(Weight::Semibold),
                ui.surface.secondary(),
            );
            ui.horizontal_right(|ui| {
                if ui
                    .add(
                        Button::icon_only(Icon::Star)
                            .small()
                            .selected(note.pinned)
                            .id(Id::new("toggle-pin")),
                    )
                    .tip(
                        ui,
                        if note.pinned {
                            "Unpin note"
                        } else {
                            "Pin note"
                        },
                    )
                    .clicked()
                {
                    self.state.toggle_pinned(unix_millis());
                }

                if ui
                    .add(
                        Button::icon_only(Icon::Folder)
                            .small()
                            .selected(note.archived)
                            .id(Id::new("toggle-archive")),
                    )
                    .tip(
                        ui,
                        if note.archived {
                            "Restore note"
                        } else {
                            "Archive note"
                        },
                    )
                    .clicked()
                {
                    self.state.toggle_archived(unix_millis());
                }

                if ui
                    .add(
                        Button::icon_only(Icon::Trash)
                            .small()
                            .id(Id::new("ask-delete")),
                    )
                    .tip(ui, "Delete note")
                    .clicked()
                {
                    self.state.confirm_delete = true;
                }
            });
        });
    }

    fn title_field(&mut self, ui: &mut Ui) -> bool {
        let body = ui.ctx.theme.body;
        let control = ui.ctx.theme.control_height;
        ui.ctx.theme.body = 24.0;
        ui.ctx.theme.control_height = 50.0;
        let width = ui.available_width();
        let response = ui.add(
            TextEdit::new(&mut self.title)
                .hint("Untitled note")
                .width(width),
        );
        ui.ctx.theme.body = body;
        ui.ctx.theme.control_height = control;
        response.changed()
    }

    fn show_editor_footer(&mut self, ui: &mut Ui) {
        let words = self.body.split_whitespace().count();
        let (status, color) = match &self.state.save_state {
            SaveState::Saved => ("Saved locally", ui.ctx.theme.accent),
            SaveState::Dirty | SaveState::Saving => ("Saving…", ui.surface.secondary()),
            SaveState::Error(_) => ("Save failed", Color::RED),
        };

        ui.horizontal(|ui| {
            ui.text_with(
                &word_label(words),
                TextStyle::new(11.5),
                ui.surface.secondary(),
            );
            ui.horizontal_right(|ui| {
                ui.text_with(status, TextStyle::new(11.5).weight(Weight::Medium), color);
            });
        });
    }

    fn show_empty_editor(&mut self, ui: &mut Ui) {
        let width = ui.max.width().min(460.0);
        let height = ui.max.height().min(330.0);
        let empty = Rect::from_center_size(ui.max.center(), vec2(width, height));

        ui.in_rect(("empty-editor", 0), empty, |ui| {
            ui.spacing = 10.0;

            ui.horizontal_centered(|ui| {
                let mark = ui.alloc(vec2(68.0, 68.0));
                let accent = ui.ctx.theme.accent;
                let fill = accent.alpha(if ui.ctx.theme.dark { 0.28 } else { 0.15 });
                ui.painter().fill(mark, Corner::Radius(22.0), fill);
                ui.painter().icon(mark.center(), 29.0, Icon::Pencil, accent);
            });

            ui.space(4.0);
            ui.text_with(
                "A quiet place to think",
                TextStyle::new(28.0)
                    .weight(Weight::Bold)
                    .align(TextAlign::Center)
                    .wrap(ui.max.width()),
                ui.surface.text(),
            );
            ui.text_with(
                "Write freely. Every note stays on this PC.",
                TextStyle::new(14.0)
                    .align(TextAlign::Center)
                    .wrap(ui.max.width()),
                ui.surface.secondary(),
            );
            ui.space(8.0);
            ui.horizontal_centered(|ui| {
                if ui
                    .add(
                        Button::new("Write a note")
                            .icon(Icon::Plus)
                            .large()
                            .prominent()
                            .width(188.0),
                    )
                    .clicked()
                {
                    self.create_note();
                }
            });
        });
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

        paint_background(ctx);

        let [nav_rect, list_rect, editor_rect] = panes(ctx.screen.width(), ctx.screen.height());
        let focus_search = ctx.input.modifiers.command && ctx.input.take_key(Key::Char('k'));

        let notes = self
            .state
            .notebook
            .visible_notes(self.state.filter, &self.state.query)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let selected_note = self
            .state
            .selected_id
            .as_ref()
            .and_then(|id| self.state.notebook.note(id))
            .cloned();

        self.show_sidebar(ctx, nav_rect, focus_search);
        self.show_note_list(ctx, list_rect, &notes);
        self.show_editor(ctx, editor_rect, &selected_note);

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

fn show_nav_list(ui: &mut Ui, selected: &mut usize, items: &[(Icon, &str)]) -> bool {
    let before = *selected;
    let old_spacing = ui.spacing;
    ui.spacing = 3.0;

    for (index, (icon, label)) in items.iter().enumerate() {
        let row = ui.alloc_interact(vec2(ui.available_width(), 40.0), Sense::Click);
        let active = index == *selected;
        let background = if active {
            ui.ctx.theme.accent.alpha(0.13)
        } else if row.hovered() {
            ui.surface.fill().fade(0.55)
        } else {
            Color::TRANSPARENT
        };
        if background != Color::TRANSPARENT {
            ui.painter()
                .fill(row.rect.shrink(1.0), Corner::Capsule, background);
        }

        let text_color = ui.surface.text();
        let icon_color = if active {
            ui.ctx.theme.accent
        } else {
            text_color
        };
        let style = TextStyle::new(ui.ctx.theme.body).weight(if active {
            Weight::Semibold
        } else {
            Weight::Medium
        });
        let layout = ui.layout_text(label, &style);
        let mut painter = ui.painter();
        painter.icon(
            vec2(row.rect.min.x + 22.0, row.rect.center().y),
            18.0,
            *icon,
            icon_color,
        );
        painter.text(
            vec2(
                row.rect.min.x + 44.0,
                row.rect.center().y - layout.size.y * 0.5,
            ),
            &layout,
            text_color,
        );

        if let Some(node) = ui.access(row.id, Role::Tab, row.rect) {
            node.label(*label).selected(active);
        }
        ui.focus_ring(row.id, row.rect, Corner::Capsule);
        if row.clicked() {
            *selected = index;
        }
    }

    ui.spacing = old_spacing;
    before != *selected
}

fn paint_background(ctx: &mut Context) {
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let (start, end, near, far) = if dark {
        (
            Color::hex(0x0E1712),
            Color::hex(0x050A07),
            Color::hex(0x2F6B4F).alpha(0.22),
            Color::hex(0xA96E43).alpha(0.09),
        )
    } else {
        (
            Color::hex(0xF7F1E6),
            Color::hex(0xDCE8DF),
            Color::hex(0x79A98B).alpha(0.22),
            Color::hex(0xE7B68B).alpha(0.16),
        )
    };

    let mut background = ctx.background();
    background.gradient(screen.expand(64.0), 0.0, start, end, vec2(0.18, 0.92));
    background.fill(
        Rect::from_center_size(
            vec2(screen.max.x - 70.0, screen.min.y + 90.0),
            vec2(520.0, 520.0),
        ),
        Corner::Radius(260.0),
        near,
    );
    background.fill(
        Rect::from_center_size(
            vec2(screen.min.x + 120.0, screen.max.y - 40.0),
            vec2(380.0, 380.0),
        ),
        Corner::Radius(190.0),
        far,
    );
}

fn panes(width: f32, height: f32) -> [Rect; 3] {
    let pane_height = (height - PANEL_MARGIN * 2.0).max(1.0);
    let inner_width = (width - PANEL_MARGIN * 2.0 - PANEL_GAP * 2.0).max(1.0);
    let nav_width = (inner_width * 0.18).clamp(156.0, 200.0);
    let list_width = (inner_width * 0.27).clamp(240.0, 300.0);
    let editor_width = (inner_width - nav_width - list_width).max(1.0);

    let nav = Rect::from_min_size(
        vec2(PANEL_MARGIN, PANEL_MARGIN),
        vec2(nav_width, pane_height),
    );
    let list = Rect::from_min_size(
        vec2(nav.max.x + PANEL_GAP, PANEL_MARGIN),
        vec2(list_width, pane_height),
    );
    let editor = Rect::from_min_size(
        vec2(list.max.x + PANEL_GAP, PANEL_MARGIN),
        vec2(editor_width, pane_height),
    );
    [nav, list, editor]
}

fn editor_body_rows(inner_height: f32, body_font: f32) -> usize {
    let line = (body_font * 1.28).ceil().max(1.0);
    (((inner_height - EDITOR_CHROME).max(line)) / line)
        .floor()
        .max(8.0) as usize
}

fn filter_caption(filter: NoteFilter) -> &'static str {
    match filter {
        NoteFilter::All => "All notes, newest first",
        NoteFilter::Pinned => "Pinned notes, newest first",
        NoteFilter::Archived => "Archived notes, newest first",
    }
}

fn relative_time(updated_at: i64, now: i64) -> String {
    let delta = now.saturating_sub(updated_at).max(0);
    let minutes = delta / 60_000;
    if minutes < 1 {
        "Just now".to_string()
    } else if minutes < 60 {
        format!("{minutes}m ago")
    } else if minutes < 24 * 60 {
        format!("{}h ago", minutes / 60)
    } else {
        format!("{}d ago", minutes / (24 * 60))
    }
}

fn card_preview(note: &Note) -> String {
    let full = note.preview(120);
    if full.chars().count() <= 62 {
        return full;
    }

    let mut short = full.chars().take(62).collect::<String>();
    if let Some(index) = short.rfind(' ') {
        short.truncate(index);
    }
    short.push('…');
    short
}

fn word_label(words: usize) -> String {
    if words == 1 {
        "1 word".to_string()
    } else {
        format!("{words} words")
    }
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

        assert_eq!(nav.min.x, PANEL_MARGIN);
        assert_eq!(nav.min.y, PANEL_MARGIN);
        assert!(nav.max.x < list.min.x);
        assert!(list.max.x < editor.min.x);
        assert!(editor.max.x <= 860.0);
        assert!(editor.max.y <= 620.0);
        assert!(editor.width() >= 400.0);
    }

    #[test]
    fn editor_body_uses_the_available_height() {
        assert!(editor_body_rows(688.0, 15.0) >= 20);
        assert!(editor_body_rows(548.0, 15.0) >= 15);
        assert!(editor_body_rows(10.0, 15.0) >= 8);
    }

    #[test]
    fn relative_time_and_word_labels_are_readable() {
        assert_eq!(relative_time(1_000, 1_000), "Just now");
        assert_eq!(relative_time(1_000, 61_000), "1m ago");
        assert_eq!(relative_time(1_000, 3_601_000), "1h ago");
        assert_eq!(relative_time(1_000, 86_401_000), "1d ago");
        assert_eq!(word_label(0), "0 words");
        assert_eq!(word_label(1), "1 word");
        assert_eq!(word_label(2), "2 words");
    }

    #[test]
    fn card_preview_stops_on_a_word_boundary() {
        let mut note = Note::new("preview".into(), 0);
        note.body = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty".into();
        let preview = card_preview(&note);

        assert!(preview.ends_with('…'));
        assert!(preview.chars().count() <= 63);
        let last = preview
            .trim_end_matches('…')
            .rsplit(' ')
            .next()
            .expect("preview has a last word");
        assert!(note.body.split_whitespace().any(|word| word == last));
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
