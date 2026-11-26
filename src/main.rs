#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

use kb_notes::storage::Storage;
use kb_notes::ui;

fn main() -> Result<(), String> {
    let storage = Storage::default().map_err(|error| error.to_string())?;
    ui::run(storage).map_err(|error| error.to_string())
}
