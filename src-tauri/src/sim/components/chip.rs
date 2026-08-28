use crate::sim::{
  components::{pin::Pin, wire::Wire},
  types::id::ChipId,
};

#[derive(Debug, Clone)]
pub struct Chip {
  id: ChipId,
  inputs: Vec<Pin>,
  outputs: Vec<Pin>,
  children: Vec<Chip>,
  wires: Vec<Wire>,
}
