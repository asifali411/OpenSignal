use crate::sim::types::{
  id::{ChipId, NetId},
  signal::Signal,
};

#[derive(Debug, Clone)]
pub struct Net {
  pub id: NetId,
  pub signal: Signal,
  pub drivers: Vec<ChipId>,
  pub consumers: Vec<ChipId>,
}
