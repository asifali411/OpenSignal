use crate::sim::{components::circuit::Circuit, evaluation_queue::EvaluationQueue};

#[derive(Debug)]
pub struct Simulator {
  pub evaluation_queue: EvaluationQueue,
  pub circuit: Circuit,
}

impl Simulator {
  pub fn new() -> Self {
    Self {
      evaluation_queue: EvaluationQueue::new(),
      circuit: Circuit::new(),
    }
  }

  pub fn load_circuit(&mut self, circuit: Circuit) {
    self.circuit = circuit;
  }
}
