use crate::sim::{
  components::circuit::Circuit,
  primitives::{chip_kind::ChipKind, id::ChipId},
};

#[derive(Debug, Clone)]
pub struct Chip {
  pub id: ChipId,
  pub kind: ChipKind,
  pub circuit: Option<Circuit>,
}
