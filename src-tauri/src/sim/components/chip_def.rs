use serde::{Deserialize, Serialize};

use crate::sim::{
  components::circuit::Circuit,
  primitives::{
    id::{ChipDefId, PinId},
    pin_kind::PinDir,
  },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinDefLogic {
  pub id: PinId,
  pub name: Option<String>,
  pub dir: PinDir,
  pub width: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipDefLogic {
  pub id: ChipDefId,
  pub name: String,
  pub is_primitive: bool,
  #[serde(default = "default_def_version")]
  pub version: u32,
  pub delay_ticks: u32,
  pub pins: Vec<PinDefLogic>,
  pub circuit: Circuit,
}

fn default_def_version() -> u32 {
  1
}

impl ChipDefLogic {
  pub fn bump_version(&mut self) -> u32 {
    self.version = self.version.saturating_add(1);
    self.version
  }

  pub fn pin(&self, id: PinId) -> Option<&PinDefLogic> {
    self.pins.iter().find(|pin| pin.id == id)
  }
}
