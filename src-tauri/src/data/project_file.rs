use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::{
  bridge::BridgeState,
  data::storage::{file_exists, read_file, save_file},
  protocol::Scope,
  sim::{
    components::{chip_def::ChipDefLogic, circuit::Circuit},
    evaluation::{settle_with_status, MAX_SETTLE_ITERATIONS},
    primitives::{
      id::{NetId, PinId},
      value::LogicValue,
    },
    simulator::Simulator,
  },
  subscription::SubscriptionManager,
};

pub const PROJECT_FILE_VERSION: u32 = 1;

const PROJECT_FILE_ERROR: &str = "project storage lock poisoned";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLogic {
  pub defs: Vec<ChipDefLogic>,
  pub circuit: Circuit,
  pub tick: u64,
  pub ticks_per_second: u32,
  pub running: bool,
}

impl ProjectLogic {
  pub fn from_simulator(simulator: &Simulator) -> Self {
    let mut defs: Vec<ChipDefLogic> = simulator.defs.values().cloned().collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.0.cmp(&b.id.0)));

    Self {
      defs,
      circuit: simulator.circuit.clone(),
      tick: simulator.tick,
      ticks_per_second: simulator.ticks_per_second,
      running: simulator.running,
    }
  }

  pub fn apply_to(self, simulator: &mut Simulator) {
    simulator.circuit = self.circuit;
    simulator.defs = self.defs.into_iter().map(|def| (def.id, def)).collect();
    simulator.tick = self.tick;
    simulator.ticks_per_second = self.ticks_per_second;
    simulator.running = self.running;
    simulator.evaluation_queue.clear();

    for chip in simulator.circuit.chips.values_mut() {
      chip.circuit = None;
      chip.compiled = None;
    }
    simulator.circuit.rebuild_nets();

    let defs = simulator.defs.clone();
    let mut stable = true;

    for def in simulator.defs.values_mut() {
      for chip in def.circuit.chips.values_mut() {
        chip.circuit = None;
        chip.compiled = None;
      }
      def.circuit.rebuild_nets();
      stable &= settle_with_status(
        &mut def.circuit,
        &defs,
        &HashMap::new(),
        MAX_SETTLE_ITERATIONS,
      )
      .is_stable();
    }

    stable &= settle_with_status(
      &mut simulator.circuit,
      &defs,
      &HashMap::new(),
      MAX_SETTLE_ITERATIONS,
    )
    .is_stable();

    simulator.stable = stable;
    if !stable {
      simulator.running = false;
    }
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
  pub version: u32,
  pub logic: ProjectLogic,
  pub view: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinValue {
  pub id: PinId,
  pub value: LogicValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetValue {
  pub id: NetId,
  pub value: LogicValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopeValues {
  pub scope: Scope,
  pub pins: Vec<PinValue>,
  pub nets: Vec<NetValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProject {
  pub view: serde_json::Value,
  pub values: Vec<ScopeValues>,
  pub tick: u64,
  pub ticks_per_second: u32,
  pub running: bool,
  pub stable: bool,
}

fn project_path(project_id: &str) -> String {
  format!("{project_id}/project.json")
}

fn scope_values(scope: Scope, circuit: &Circuit) -> ScopeValues {
  ScopeValues {
    scope,
    pins: circuit
      .pins
      .iter()
      .map(|(id, pin)| PinValue {
        id: *id,
        value: pin.value.clone(),
      })
      .collect(),
    nets: circuit
      .nets
      .iter()
      .map(|(id, net)| NetValue {
        id: *id,
        value: net.value.clone(),
      })
      .collect(),
  }
}

fn collect_values(simulator: &Simulator) -> Vec<ScopeValues> {
  let mut values = vec![scope_values(Scope::Root, &simulator.circuit)];

  let mut defs: Vec<_> = simulator.defs.values().collect();
  defs.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.0.cmp(&b.id.0)));

  for def in defs {
    values.push(scope_values(Scope::Chip { def_id: def.id }, &def.circuit));
  }

  values
}

#[tauri::command]
pub fn save_project(
  app: AppHandle,
  state: State<'_, BridgeState>,
  project_id: String,
  view: serde_json::Value,
) -> Result<(), String> {
  let simulator = state.simulator.lock().map_err(|_| PROJECT_FILE_ERROR)?;

  let project = ProjectFile {
    version: PROJECT_FILE_VERSION,
    logic: ProjectLogic::from_simulator(&simulator),
    view,
  };

  let component_count = simulator.circuit.chips.len() as u32;
  drop(simulator);

  let contents =
    serde_json::to_vec_pretty(&project).map_err(|e| format!("Failed to serialize project: {e}"))?;

  save_file(app.clone(), project_path(&project_id), contents)?;
  crate::setup::project::touch_project(&app, &project_id, component_count)
}

#[tauri::command]
pub fn load_project(
  app: AppHandle,
  state: State<'_, BridgeState>,
  project_id: String,
) -> Result<Option<LoadedProject>, String> {
  let file_name = project_path(&project_id);
  let project = if file_exists(app.clone(), file_name.clone())? {
    let contents = read_file(app, file_name)?;
    let project: ProjectFile =
      serde_json::from_slice(&contents).map_err(|e| format!("Failed to read project: {e}"))?;

    if project.version != PROJECT_FILE_VERSION {
      return Err(format!(
        "Unsupported project version {}, expected {}",
        project.version, PROJECT_FILE_VERSION
      ));
    }

    Some(project)
  } else {
    None
  };

  let mut subscriptions = state.subscriptions.lock().map_err(|_| PROJECT_FILE_ERROR)?;
  *subscriptions = SubscriptionManager::new();

  let mut simulator = state.simulator.lock().map_err(|_| PROJECT_FILE_ERROR)?;
  *simulator = Simulator::new();

  let Some(project) = project else {
    return Ok(None);
  };

  project.logic.apply_to(&mut simulator);

  let loaded = LoadedProject {
    view: project.view,
    values: collect_values(&simulator),
    tick: simulator.tick,
    ticks_per_second: simulator.ticks_per_second,
    running: simulator.running,
    stable: simulator.stable,
  };

  Ok(Some(loaded))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::{
    components::{chip::Chip, pin::Pin},
    primitives::{
      chip_kind::ChipKind,
      id::{ChipDefId, ChipInstId},
      pin_kind::PinDir,
    },
  };
  use uuid::Uuid;

  #[test]
  fn project_logic_round_trips_through_json() {
    let mut simulator = Simulator::new();
    simulator.tick = 12;
    simulator.ticks_per_second = 20;
    simulator.running = true;

    let chip_id = ChipInstId(Uuid::new_v4());
    simulator
      .circuit
      .add_chip(Chip::new(chip_id, ChipKind::Not));

    let input_pin = PinId(Uuid::new_v4());
    let output_pin = PinId(Uuid::new_v4());
    simulator
      .circuit
      .add_pin(Pin::new(input_pin, PinDir::In, chip_id));
    simulator
      .circuit
      .add_pin(Pin::new(output_pin, PinDir::Out, chip_id));
    simulator.circuit.rebuild_nets();

    let def_id = ChipDefId(Uuid::new_v4());
    let mut def = ChipDefLogic {
      id: def_id,
      name: "inverter".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: Vec::new(),
      circuit: Circuit::new(),
    };
    def
      .circuit
      .add_chip(Chip::new(ChipInstId(Uuid::new_v4()), ChipKind::Not));
    simulator.add_def(def);

    let logic = ProjectLogic::from_simulator(&simulator);
    let json = serde_json::to_string(&logic).expect("project logic serializes");
    let restored: ProjectLogic = serde_json::from_str(&json).expect("project logic deserializes");

    let mut loaded = Simulator::new();
    restored.apply_to(&mut loaded);

    assert_eq!(loaded.tick, 12);
    assert_eq!(loaded.ticks_per_second, 20);
    assert!(loaded.running);
    assert!(loaded.circuit.chips.contains_key(&chip_id));
    assert_eq!(loaded.circuit.pins[&input_pin].dir, PinDir::In);
    assert_eq!(loaded.circuit.pins[&output_pin].dir, PinDir::Out);
    assert!(loaded.defs.contains_key(&def_id));
    assert_eq!(loaded.defs[&def_id].circuit.chips.len(), 1);
  }

  #[test]
  fn runtime_chip_circuits_are_not_persisted() {
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let mut chip = Chip::new(chip_id, ChipKind::Custom(ChipDefId(Uuid::new_v4())));
    chip.circuit = Some(Circuit::new());
    simulator.circuit.add_chip(chip);

    let logic = ProjectLogic::from_simulator(&simulator);
    let json = serde_json::to_string(&logic).expect("project logic serializes");
    let restored: ProjectLogic = serde_json::from_str(&json).expect("project logic deserializes");

    assert!(restored.circuit.chips[&chip_id].circuit.is_none());
  }
}
