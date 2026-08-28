use crate::sim::types::id::{NetId, PinId};

#[derive(Debug, Clone)]
pub struct Wire {
  pub id: NetId,
  pub pins: Vec<PinId>,
}
