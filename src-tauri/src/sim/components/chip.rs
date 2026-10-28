use crate::sim::{
  components::circuit::Circuit,
  primitives::{chip_kind::ChipKind, id::ChipInstId},
};

#[derive(Debug, Clone)]
pub struct Chip {
  pub id: ChipInstId,
  pub kind: ChipKind,
  pub circuit: Option<Circuit>,
}
