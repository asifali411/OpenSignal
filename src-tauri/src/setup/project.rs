use serde::{Deserialize, Serialize};

use crate::data::storage::read_file;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalProject {
  name: String,
  version: String,
  created_at: String,
  last_saved_at: String,
  no_of_components: u32,
}

#[tauri::command]
pub fn get_all_projects(app: tauri::AppHandle) -> Result<Vec<GlobalProject>, String> {
  let contents = read_file(app, "projects.json".to_string())?;
  let contents = String::from_utf8(contents).expect("Invalid characters");

  let projects : Result<Vec<GlobalProject>, serde_json::Error> = serde_json::from_str(&contents);

  match projects {
    Ok(projects) => Ok(projects),
    Err(e) => Err(format!("{:?}", e)),
  }
}