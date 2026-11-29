use serde::{Deserialize, Serialize};

use crate::sim::primitives::id::{PinId, WireId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wire {
  pub id: WireId,
  pub from_pin: PinId,
  pub to_pin: PinId,
}

impl Wire {
  pub fn new(id: WireId, from_pin: PinId, to_pin: PinId) -> Self {
    Self {
      id,
      from_pin,
      to_pin,
    }
  }
}
