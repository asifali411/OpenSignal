use crate::{
  bridge::{get_subscriptions, set_visible_scopes, submit_commands, BridgeState},
  data::{
    chip_package::{export_chip, import_chip},
    project_file::{load_project, save_project},
  },
  setup::{
    project::{create_new_project, delete_project, get_all_projects, get_project_config},
    setup::setup_project,
  },
};

mod bridge;
mod data;
pub mod protocol;
mod setup;
pub mod sim;
pub mod subscription;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .manage(BridgeState::new())
    .plugin(tauri_plugin_store::Builder::new().build())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .setup(|app| {
      let handle = app.handle();
      setup_project(handle.clone())?;
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      create_new_project,
      get_all_projects,
      delete_project,
      get_project_config,
      submit_commands,
      set_visible_scopes,
      get_subscriptions,
      save_project,
      load_project,
      export_chip,
      import_chip,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
