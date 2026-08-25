use crate::setup::{
  project::{create_new_project, delete_project, get_all_projects},
  setup::setup_project,
};

mod data;
mod setup;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_store::Builder::new().build())
    .plugin(tauri_plugin_opener::init())
    .setup(|app| {
      let handle = app.handle();
      setup_project(handle.clone())?;
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      create_new_project,
      get_all_projects,
      delete_project
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
