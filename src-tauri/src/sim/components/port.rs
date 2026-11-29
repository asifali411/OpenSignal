use serde::{Deserialize, Serialize};

use crate::sim::primitives::id::{PinId, PortId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Port {
  pub id: PortId,
  pub name: Option<String>,
  pub pin: PinId,
}

impl Port {
  pub fn new(id: PortId, pin: PinId) -> Self {
    Self {
      id,
      name: None,
      pin,
    }
  }
}
