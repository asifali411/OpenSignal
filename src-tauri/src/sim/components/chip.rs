use crate::sim::components::{pin::Pin, wire::Wire};

#[derive(Debug, Clone)]
pub struct Chip {
  id: String,
  inputs: Vec<Pin>,
  outputs: Vec<Pin>,
  children: Vec<Chip>,
  wires: Vec<Wire>,
}
