use std::{
  collections::{HashMap, HashSet},
  fs,
  path::PathBuf,
};

use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::{
  bridge::BridgeState,
  protocol::PinSpec,
  sim::{
    components::chip_def::ChipDefLogic,
    primitives::{chip_kind::ChipKind, id::ChipDefId, pin_kind::PinDir},
    simulator::Simulator,
    validation::{validate_directions, validate_widths},
  },
};

pub const CHIP_PACKAGE_VERSION: u32 = 1;

const LOCK_ERROR: &str = "simulation bridge lock poisoned";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipPackageDef {
  pub logic: ChipDefLogic,
  pub view: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipPackage {
  pub version: u32,
  pub root_def_id: ChipDefId,
  pub defs: Vec<ChipPackageDef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedChipDef {
  pub def_id: ChipDefId,
  pub name: String,
  pub version: u32,
  pub pins: Vec<PinSpec>,
  pub view: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedChip {
  pub root_def_id: ChipDefId,
  pub defs: Vec<ImportedChipDef>,
}

#[tauri::command]
pub fn export_chip(
  state: State<'_, BridgeState>,
  def_id: ChipDefId,
  views: Vec<serde_json::Value>,
  path: String,
) -> Result<(), String> {
  let simulator = state.simulator.lock().map_err(|_| LOCK_ERROR)?;
  let package = build_export_package(&simulator, def_id, views)?;
  drop(simulator);

  let contents =
    serde_json::to_vec_pretty(&package).map_err(|e| format!("Failed to serialize chip: {e}"))?;

  write_file(&path, contents)
}

#[tauri::command]
pub fn import_chip(state: State<'_, BridgeState>, path: String) -> Result<ImportedChip, String> {
  let contents = fs::read(&path).map_err(|e| format!("Failed to read chip file: {e}"))?;
  let package: ChipPackage =
    serde_json::from_slice(&contents).map_err(|e| format!("Failed to parse chip file: {e}"))?;

  let mut simulator = state.simulator.lock().map_err(|_| LOCK_ERROR)?;

  apply_import(&mut simulator, package)
}

fn write_file(path: &str, contents: Vec<u8>) -> Result<(), String> {
  let path = PathBuf::from(path);

  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent).map_err(|e| format!("Failed to create chip folder: {e}"))?;
  }

  fs::write(path, contents).map_err(|e| format!("Failed to write chip file: {e}"))
}

pub fn build_export_package(
  simulator: &Simulator,
  def_id: ChipDefId,
  views: Vec<serde_json::Value>,
) -> Result<ChipPackage, String> {
  let defs = collect_def_closure(&simulator.defs, def_id)
    .ok_or_else(|| format!("Chip definition {} does not exist", def_id.0))?;

  let mut views_by_id = HashMap::new();

  for view in views {
    let id = view_id(&view).ok_or_else(|| "Chip view is missing a valid id".to_string())?;

    if views_by_id.insert(id, view).is_some() {
      return Err("Chip export contains duplicate views".to_string());
    }
  }

  let mut package_defs = Vec::with_capacity(defs.len());

  for def in defs {
    let view = views_by_id
      .remove(&def.id)
      .ok_or_else(|| format!("Missing view data for chip definition '{}'", def.name))?;

    validate_view(&def, &view)?;

    package_defs.push(ChipPackageDef { logic: def, view });
  }

  if !views_by_id.is_empty() {
    return Err("Chip export contains views without matching definitions".to_string());
  }

  Ok(ChipPackage {
    version: CHIP_PACKAGE_VERSION,
    root_def_id: def_id,
    defs: package_defs,
  })
}

pub fn apply_import(
  simulator: &mut Simulator,
  package: ChipPackage,
) -> Result<ImportedChip, String> {
  if package.version != CHIP_PACKAGE_VERSION {
    return Err(format!(
      "Unsupported chip file version {}, expected {}",
      package.version, CHIP_PACKAGE_VERSION
    ));
  }

  let mut incoming = HashMap::new();

  for entry in &package.defs {
    if incoming.insert(entry.logic.id, entry).is_some() {
      return Err(format!(
        "Chip file contains duplicate definition '{}'",
        entry.logic.name
      ));
    }

    validate_view(&entry.logic, &entry.view)?;
  }

  if !incoming.contains_key(&package.root_def_id) {
    return Err("Chip file is missing its root definition".to_string());
  }

  let remap: HashMap<ChipDefId, ChipDefId> = incoming
    .keys()
    .map(|id| (*id, ChipDefId(Uuid::new_v4())))
    .collect();

  let mut new_defs = Vec::with_capacity(incoming.len());

  for entry in &package.defs {
    let mut def = entry.logic.clone();
    def.id = remap[&def.id];

    for chip in def.circuit.chips.values_mut() {
      if let ChipKind::Custom(dependency) = &chip.kind {
        if let Some(mapped) = remap.get(dependency) {
          chip.kind = ChipKind::Custom(*mapped);
        }
      }
    }

    def.circuit.rebuild_nets();
    validate_imported_def(&def)?;
    new_defs.push(def);
  }

  let new_ids: HashSet<ChipDefId> = new_defs.iter().map(|def| def.id).collect();

  for def in &new_defs {
    for chip in def.circuit.chips.values() {
      if let ChipKind::Custom(dependency) = &chip.kind {
        if !new_ids.contains(dependency) && !simulator.defs.contains_key(dependency) {
          return Err(format!(
            "Chip '{}' depends on a chip definition that is missing",
            def.name
          ));
        }
      }
    }
  }

  detect_def_cycles(&new_defs, &simulator.defs)?;

  let mut imported_defs = Vec::with_capacity(package.defs.len());

  for entry in &package.defs {
    let def_id = remap[&entry.logic.id];

    imported_defs.push(ImportedChipDef {
      def_id,
      name: entry.logic.name.clone(),
      version: entry.logic.version,
      pins: entry
        .logic
        .pins
        .iter()
        .map(|pin| PinSpec {
          id: pin.id,
          dir: pin.dir.clone(),
        })
        .collect(),
      view: remap_view(&entry.view, &remap)?,
    });
  }

  for def in new_defs {
    simulator.add_def(def);
  }

  Ok(ImportedChip {
    root_def_id: remap[&package.root_def_id],
    defs: imported_defs,
  })
}

fn collect_def_closure(
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  root: ChipDefId,
) -> Option<Vec<ChipDefLogic>> {
  let mut visited = HashSet::new();
  let mut ordered = Vec::new();

  collect_def(defs, root, &mut visited, &mut ordered)?;

  Some(ordered)
}

fn collect_def(
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  id: ChipDefId,
  visited: &mut HashSet<ChipDefId>,
  ordered: &mut Vec<ChipDefLogic>,
) -> Option<()> {
  if !visited.insert(id) {
    return Some(());
  }

  let def = defs.get(&id)?;

  for chip in def.circuit.chips.values() {
    if let ChipKind::Custom(dependency) = &chip.kind {
      collect_def(defs, *dependency, visited, ordered)?;
    }
  }

  ordered.push(def.clone());

  Some(())
}

fn detect_def_cycles(
  new_defs: &[ChipDefLogic],
  existing: &HashMap<ChipDefId, ChipDefLogic>,
) -> Result<(), String> {
  let mut defs: HashMap<ChipDefId, &ChipDefLogic> =
    existing.iter().map(|(id, def)| (*id, def)).collect();

  for def in new_defs {
    defs.insert(def.id, def);
  }

  let mut visiting = HashSet::new();
  let mut visited = HashSet::new();

  for id in defs.keys() {
    if has_def_cycle(&defs, *id, &mut visiting, &mut visited) {
      return Err("Chip file would create a circular chip definition".to_string());
    }
  }

  Ok(())
}

fn has_def_cycle(
  defs: &HashMap<ChipDefId, &ChipDefLogic>,
  id: ChipDefId,
  visiting: &mut HashSet<ChipDefId>,
  visited: &mut HashSet<ChipDefId>,
) -> bool {
  if visited.contains(&id) {
    return false;
  }

  if !visiting.insert(id) {
    return true;
  }

  if let Some(def) = defs.get(&id) {
    for chip in def.circuit.chips.values() {
      if let ChipKind::Custom(dependency) = &chip.kind {
        if has_def_cycle(defs, *dependency, visiting, visited) {
          return true;
        }
      }
    }
  }

  visiting.remove(&id);
  visited.insert(id);

  false
}

fn validate_imported_def(def: &ChipDefLogic) -> Result<(), String> {
  if def.is_primitive {
    return Err(format!(
      "Chip '{}' is a built-in primitive and cannot be imported",
      def.name
    ));
  }

  for pin in &def.pins {
    let Some(circuit_pin) = def.circuit.pins.get(&pin.id) else {
      return Err(format!(
        "Chip '{}' declares a pin that is missing from its circuit",
        def.name
      ));
    };

    if circuit_pin.dir != pin.dir || circuit_pin.width != pin.width {
      return Err(format!(
        "Chip '{}' has mismatched boundary pin data",
        def.name
      ));
    }
  }

  let mut errors = validate_widths(&def.circuit);
  errors.extend(validate_directions(&def.circuit));

  if !errors.is_empty() {
    return Err(format!("Chip '{}' contains an invalid circuit", def.name));
  }

  Ok(())
}

fn validate_view(def: &ChipDefLogic, view: &serde_json::Value) -> Result<(), String> {
  if view_id(view) != Some(def.id) {
    return Err(format!(
      "View id does not match chip definition '{}'",
      def.name
    ));
  }

  if !view
    .get("layout")
    .map(serde_json::Value::is_object)
    .unwrap_or(false)
  {
    return Err(format!("Chip '{}' is missing layout data", def.name));
  }

  let pins = view
    .get("pins")
    .and_then(serde_json::Value::as_array)
    .ok_or_else(|| format!("Chip '{}' is missing pin data", def.name))?;

  if pins.len() != def.pins.len() {
    return Err(format!("Chip '{}' has mismatched pin data", def.name));
  }

  for expected in &def.pins {
    let expected_id = expected.id.0.to_string();
    let Some(actual) = pins.iter().find(|pin| {
      pin
        .get("id")
        .and_then(serde_json::Value::as_str)
        .map(|id| id == expected_id)
        .unwrap_or(false)
    }) else {
      return Err(format!("Chip '{}' is missing a pin in its view", def.name));
    };

    let dir = actual
      .get("dir")
      .and_then(serde_json::Value::as_str)
      .unwrap_or_default();

    if dir != pin_dir_name(&expected.dir) {
      return Err(format!("Chip '{}' has mismatched pin directions", def.name));
    }
  }

  Ok(())
}

fn pin_dir_name(dir: &PinDir) -> &'static str {
  match dir {
    PinDir::In => "In",
    PinDir::Out => "Out",
    PinDir::InOut => "InOut",
  }
}

fn view_id(view: &serde_json::Value) -> Option<ChipDefId> {
  let raw = view.get("id")?.as_str()?;

  raw.parse::<Uuid>().ok().map(ChipDefId)
}

fn remap_view(
  view: &serde_json::Value,
  remap: &HashMap<ChipDefId, ChipDefId>,
) -> Result<serde_json::Value, String> {
  let old_id = view_id(view).ok_or_else(|| "Chip view is missing a valid id".to_string())?;
  let new_id = remap
    .get(&old_id)
    .copied()
    .ok_or_else(|| "Chip view does not match an imported definition".to_string())?;

  let mut view = view.clone();
  view["id"] = serde_json::Value::String(new_id.0.to_string());

  if let Some(instances) = view
    .get_mut("layout")
    .and_then(|layout| layout.get_mut("instances"))
    .and_then(serde_json::Value::as_array_mut)
  {
    for instance in instances {
      let Some(kind) = instance.get_mut("kind") else {
        continue;
      };

      let Some(custom) = kind
        .get("custom")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
      else {
        continue;
      };

      let Ok(old_dependency) = custom.parse::<Uuid>() else {
        continue;
      };

      if let Some(new_dependency) = remap.get(&ChipDefId(old_dependency)) {
        kind["custom"] = serde_json::Value::String(new_dependency.0.to_string());
      }
    }
  }

  Ok(view)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::{
    components::{chip::Chip, chip_def::PinDefLogic, circuit::Circuit, pin::Pin},
    primitives::{
      id::{ChipInstId, PinId},
      value::LogicValue,
    },
  };

  fn custom_def(name: &str, dependency: Option<ChipDefId>) -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let kind = dependency.map(ChipKind::Custom).unwrap_or(ChipKind::Not);

    circuit.add_chip(Chip::new(ChipInstId(Uuid::new_v4()), kind));

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: name.to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: Vec::new(),
      circuit,
    }
  }

  fn def_with_pins(name: &str) -> ChipDefLogic {
    let mut def = custom_def(name, None);
    let chip_id = *def.circuit.chips.keys().next().unwrap();
    let pin_id = PinId(Uuid::new_v4());
    let mut pin = Pin::new(pin_id, PinDir::Out, chip_id);
    pin.value = LogicValue::Bit(false);
    def.circuit.add_pin(pin);
    def.pins.push(PinDefLogic {
      id: pin_id,
      name: None,
      dir: PinDir::Out,
      width: 1,
    });
    def.circuit.rebuild_nets();
    def
  }

  fn view_for(def: &ChipDefLogic) -> serde_json::Value {
    serde_json::json!({
      "id": def.id.0.to_string(),
      "name": def.name,
      "isPrimitive": false,
      "color": { "red": 0, "green": 0, "blue": 0, "alpha": 1 },
      "pins": def
        .pins
        .iter()
        .map(|pin| serde_json::json!({
          "id": pin.id.0.to_string(),
          "dir": pin.dir,
        }))
        .collect::<Vec<_>>(),
      "layout": {
        "instances": [],
        "wires": [],
        "bounds": { "x": 0, "y": 0, "width": 0, "height": 0 }
      }
    })
  }

  #[test]
  fn export_includes_dependencies() {
    let mut simulator = Simulator::new();
    let dependency = custom_def("inverter", None);
    let dependency_id = dependency.id;
    let root = custom_def("buffer", Some(dependency_id));
    let root_id = root.id;

    simulator.add_def(dependency.clone());
    simulator.add_def(root.clone());

    let package = build_export_package(
      &simulator,
      root_id,
      vec![view_for(&dependency), view_for(&root)],
    )
    .expect("export builds");

    assert_eq!(package.root_def_id, root_id);
    assert_eq!(package.defs.len(), 2);
    assert!(package.defs.iter().any(|def| def.logic.id == dependency_id));
    assert!(package.defs.iter().any(|def| def.logic.id == root_id));
  }

  #[test]
  fn export_rejects_missing_views() {
    let mut simulator = Simulator::new();
    let def = custom_def("inverter", None);
    let def_id = def.id;
    simulator.add_def(def);

    let error = build_export_package(&simulator, def_id, Vec::new()).unwrap_err();

    assert!(error.contains("Missing view data"));
  }

  #[test]
  fn import_remaps_definition_ids_and_custom_references() {
    let mut simulator = Simulator::new();
    let dependency = custom_def("inverter", None);
    let dependency_id = dependency.id;
    let root = custom_def("buffer", Some(dependency_id));
    let root_id = root.id;

    simulator.add_def(dependency.clone());
    simulator.add_def(root.clone());

    let package = build_export_package(
      &simulator,
      root_id,
      vec![view_for(&dependency), view_for(&root)],
    )
    .expect("export builds");

    let mut target = Simulator::new();
    let imported = apply_import(&mut target, package).expect("import applies");

    assert_ne!(imported.root_def_id, root_id);
    assert_eq!(imported.defs.len(), 2);
    assert_eq!(target.defs.len(), 2);

    let imported_root = target.defs.get(&imported.root_def_id).expect("root exists");

    let remapped_dependency = imported_root
      .circuit
      .chips
      .values()
      .find_map(|chip| match &chip.kind {
        ChipKind::Custom(id) => Some(*id),
        _ => None,
      })
      .expect("dependency reference exists");

    assert!(target.defs.contains_key(&remapped_dependency));
    assert_ne!(remapped_dependency, dependency_id);
  }

  #[test]
  fn import_remaps_view_custom_references() {
    let mut simulator = Simulator::new();
    let dependency = custom_def("inverter", None);
    let dependency_id = dependency.id;
    let root = custom_def("buffer", Some(dependency_id));
    let root_id = root.id;

    simulator.add_def(dependency.clone());
    simulator.add_def(root.clone());

    let mut root_view = view_for(&root);
    root_view["layout"]["instances"] = serde_json::json!([{
      "id": Uuid::new_v4().to_string(),
      "kind": { "custom": dependency_id.0.to_string() },
      "x": 0,
      "y": 0,
      "color": { "red": 0, "green": 0, "blue": 0, "alpha": 1 },
      "pins": []
    }]);

    let package = build_export_package(&simulator, root_id, vec![view_for(&dependency), root_view])
      .expect("export builds");

    let mut target = Simulator::new();
    let imported = apply_import(&mut target, package).expect("import applies");

    let imported_root = imported
      .defs
      .iter()
      .find(|def| def.def_id == imported.root_def_id)
      .expect("root view exists");

    let remapped_dependency = imported
      .defs
      .iter()
      .find(|def| def.name == "inverter")
      .expect("dependency view exists")
      .def_id;

    assert_eq!(
      imported_root.view["layout"]["instances"][0]["kind"]["custom"],
      serde_json::Value::String(remapped_dependency.0.to_string())
    );
  }

  #[test]
  fn package_round_trips_through_json() {
    let mut simulator = Simulator::new();
    let def = def_with_pins("inverter");
    let def_id = def.id;
    simulator.add_def(def.clone());

    let package =
      build_export_package(&simulator, def_id, vec![view_for(&def)]).expect("export builds");
    let json = serde_json::to_string_pretty(&package).expect("package serializes");
    let restored: ChipPackage = serde_json::from_str(&json).expect("package deserializes");

    assert_eq!(restored.version, CHIP_PACKAGE_VERSION);
    assert_eq!(restored.root_def_id, def_id);
    assert_eq!(restored.defs.len(), 1);
    assert_eq!(restored.defs[0].logic.pins.len(), 1);
  }

  #[test]
  fn importing_the_same_package_twice_creates_new_ids() {
    let mut simulator = Simulator::new();
    let def = def_with_pins("inverter");
    let def_id = def.id;
    simulator.add_def(def.clone());

    let package =
      build_export_package(&simulator, def_id, vec![view_for(&def)]).expect("export builds");

    let first = apply_import(&mut simulator, package.clone()).expect("first import applies");
    let second = apply_import(&mut simulator, package).expect("second import applies");

    assert_ne!(first.root_def_id, second.root_def_id);
    assert!(simulator.defs.contains_key(&first.root_def_id));
    assert!(simulator.defs.contains_key(&second.root_def_id));
  }

  #[test]
  fn import_rejects_missing_dependencies() {
    let mut simulator = Simulator::new();
    let missing = ChipDefId(Uuid::new_v4());
    let root = custom_def("broken", Some(missing));

    let package = ChipPackage {
      version: CHIP_PACKAGE_VERSION,
      root_def_id: root.id,
      defs: vec![ChipPackageDef {
        view: view_for(&root),
        logic: root,
      }],
    };

    let error = apply_import(&mut simulator, package).unwrap_err();

    assert!(error.contains("missing"));
  }

  #[test]
  fn import_rejects_definition_cycles() {
    let mut simulator = Simulator::new();
    let mut first = custom_def("first", None);
    let second = custom_def("second", Some(first.id));
    let second_id = second.id;

    first.circuit.chips.values_mut().for_each(|chip| {
      chip.kind = ChipKind::Custom(second_id);
    });

    let package = ChipPackage {
      version: CHIP_PACKAGE_VERSION,
      root_def_id: first.id,
      defs: vec![
        ChipPackageDef {
          view: view_for(&first),
          logic: first,
        },
        ChipPackageDef {
          view: view_for(&second),
          logic: second,
        },
      ],
    };

    let error = apply_import(&mut simulator, package).unwrap_err();

    assert!(error.contains("circular"));
  }
}
