use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const APP_FOLDER: &str = "OpenSignal";

pub fn get_storage_dir(app: AppHandle) -> Result<PathBuf, String> {
  let dir = app
    .path()
    .app_data_dir()
    .map_err(|e| e.to_string())?
    .join(APP_FOLDER);

  fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

  Ok(dir)
}

pub fn save_file(app: AppHandle, file_name: String, contents: Vec<u8>) -> Result<(), String> {
  let path = get_storage_dir(app)?.join(file_name);

  fs::write(path, contents).map_err(|e| e.to_string())?;

  Ok(())
}

pub fn read_file(app: AppHandle, file_name: String) -> Result<Vec<u8>, String> {
  let path = get_storage_dir(app)?.join(file_name);

  fs::read(path).map_err(|e| e.to_string())
}

pub fn file_exists(app: AppHandle, file_name: String) -> Result<bool, String> {
  let path = get_storage_dir(app)?.join(file_name);

  Ok(path.exists())
}

// pub fn delete_file(app: AppHandle, file_name: String) -> Result<(), String> {
//   let path = get_storage_dir(app)?.join(file_name);
//   fs::remove_file(path).map_err(|e| e.to_string())?;
//   Ok(())
// }

pub fn make_dir(app: AppHandle, dir_name: String) -> Result<(), String> {
  let path = get_storage_dir(app)?.join(dir_name);

  fs::create_dir_all(path).map_err(|e| e.to_string())?;

  Ok(())
}

pub fn delete_dir(app: AppHandle, dir_name: String) -> Result<(), String> {
  let path = get_storage_dir(app)?.join(dir_name);

  fs::remove_dir_all(path).map_err(|e| e.to_string())?;

  Ok(())
}
