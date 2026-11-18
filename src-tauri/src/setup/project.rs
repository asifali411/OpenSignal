use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::data::storage::{delete_dir, make_dir, read_file, save_file};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalProject {
  id: String,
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

  let projects: Result<Vec<GlobalProject>, serde_json::Error> = serde_json::from_str(&contents);

  match projects {
    Ok(projects) => Ok(projects),
    Err(e) => Err(format!("{:?}", e)),
  }
}

#[tauri::command]
pub fn create_new_project(app: tauri::AppHandle, name: String) -> Result<String, String> {
  let mut projects = get_all_projects(app.clone())?;

  if projects.iter().any(|p| p.name == name) {
    return Err(format!("Project with the name '{}' already exists", name));
  }

  let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
  let id = Uuid::new_v4().to_string();

  make_dir(app.clone(), id.clone())?;

  let default_project_config = format!(
    r#"{{
"id": "{}",
"name": "{}",
"createdAt": "{}",
"lastSavedAt": "{}",
"pref": {{
  "grid": "line"
}},

"collections": [],
"pinned": []
}}"#,
    id, name, now, now,
  );

  save_file(
    app.clone(),
    format!("{id}/config.json"),
    default_project_config.into(),
  )?;

  projects.push(GlobalProject {
    id: id.clone(),
    name,
    // TODO: handle version currectly rather than assuming it is `v1.0.0`
    version: "v1.0.0".to_string(),
    created_at: now.clone(),
    last_saved_at: now.clone(),
    no_of_components: 0,
  });

  let json = serde_json::to_string(&projects)
    .expect("Failed to Create new Project")
    .into_bytes();
  let _ = save_file(app, "projects.json".to_string(), json)?;

  Ok(id)
}

pub fn touch_project(
  app: &tauri::AppHandle,
  id: &str,
  no_of_components: u32,
) -> Result<(), String> {
  let mut projects = get_all_projects(app.clone())?;

  let Some(project) = projects.iter_mut().find(|project| project.id == id) else {
    return Ok(());
  };

  project.last_saved_at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
  project.no_of_components = no_of_components;

  let json = serde_json::to_string(&projects)
    .map_err(|e| format!("Failed to serialize projects: {}", e))?
    .into_bytes();

  save_file(app.clone(), "projects.json".to_string(), json)
}

#[tauri::command]
pub fn delete_project(app: tauri::AppHandle, id: String) -> Result<(), String> {
  let mut projects = get_all_projects(app.clone())?;

  let original_len = projects.len();

  projects.retain(|project| project.id != id);

  if projects.len() == original_len {
    return Err(format!("Project with the id '{}' does not exist", id));
  }

  delete_dir(app.clone(), id)?;

  let json = serde_json::to_string(&projects)
    .map_err(|e| format!("Failed to serialize projects: {}", e))?
    .into_bytes();

  save_file(app, "projects.json".to_string(), json)
}

#[tauri::command]
pub fn get_project_config(app: tauri::AppHandle, id: String) -> Result<String, String> {
  let config = read_file(app, format!("{id}/config.json"))?;
  let config = String::from_utf8(config).expect("Invalid characters");
  Ok(config)
}
