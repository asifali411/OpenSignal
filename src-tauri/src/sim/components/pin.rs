use crate::sim::signal::Signal;

#[derive(Debug, Clone)]
pub struct Pin {
  id: String,
  value: Signal,
}
