use crate::sim::primitives::{
  id::{ChipInstId, PinId},
  pin_kind::PinDir,
};

#[derive(Debug, Clone)]
pub struct Pin {
  pub id: PinId,
  pub dir: PinDir,
  pub chip: ChipInstId,
}
