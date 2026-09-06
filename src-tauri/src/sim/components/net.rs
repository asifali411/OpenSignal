use indexmap::IndexSet;

use crate::sim::primitives::{
  id::{NetId, PinId},
  value::Value,
};

#[derive(Debug, Clone)]
pub struct Net {
  pub id: NetId,
  pub output_pins: IndexSet<PinId>,
  pub input_pins: IndexSet<PinId>,
  pub value: Value,
}
