use crate::data::storage::{file_exists, read_file, save_file};

pub fn setup_project(app: tauri::AppHandle) -> Result<Vec<u8>, String> {
  let file_exist = file_exists(app.clone(), "projects.json".to_string())?;

  if !file_exist {
    save_file(app, "projects.json".to_string(), b"{}".to_vec())?;
    return Ok(b"{}".to_vec());
  }

  Ok(read_file(app, "projects.json".to_string())?)
}

