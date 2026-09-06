use crate::sim::primitives::id::{PinId, PortId};

#[derive(Debug, Clone)]
pub struct Port {
  pub id: PortId,
  pub pin: PinId,
}
