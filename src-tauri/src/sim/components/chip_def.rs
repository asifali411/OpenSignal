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
  pub delay_ticks: u32,
  pub pins: Vec<PinDefLogic>,
  pub circuit: Circuit,
}

impl ChipDefLogic {
  pub fn pin(&self, id: PinId) -> Option<&PinDefLogic> {
    self.pins.iter().find(|pin| pin.id == id)
  }
}
