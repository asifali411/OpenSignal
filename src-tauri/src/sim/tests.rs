use std::collections::HashMap;

use uuid::Uuid;

use crate::sim::{
  components::{chip::Chip, circuit::Circuit, net::Net, pin::Pin},
  evaluation::{settle, settle_with_status, SettleStatus, MAX_SETTLE_ITERATIONS},
  primitives::{
    chip_kind::ChipKind,
    id::{ChipInstId, NetId, PinId},
    pin_kind::PinDir,
    value::LogicValue,
  },
};

fn new_chip(circuit: &mut Circuit, kind: ChipKind) -> ChipInstId {
  let id = ChipInstId(Uuid::new_v4());
  circuit.add_chip(Chip::new(id, kind));
  id
}

fn add_pin(circuit: &mut Circuit, chip: ChipInstId, dir: PinDir) -> PinId {
  let id = PinId(Uuid::new_v4());
  circuit.add_pin(Pin::new(id, dir, chip));
  id
}

fn source(circuit: &mut Circuit) -> PinId {
  let chip = new_chip(circuit, ChipKind::In1);
  add_pin(circuit, chip, PinDir::Out)
}

fn gate(circuit: &mut Circuit, kind: ChipKind, input_count: usize) -> (Vec<PinId>, PinId) {
  let chip = new_chip(circuit, kind);
  let inputs = (0..input_count)
    .map(|_| add_pin(circuit, chip, PinDir::In))
    .collect();
  let output = add_pin(circuit, chip, PinDir::Out);
  (inputs, output)
}

fn connect(circuit: &mut Circuit, driver: PinId, sink: PinId) {
  let mut net = Net::new(NetId(Uuid::new_v4()));
  net.add_output(driver);
  net.add_input(sink);
  circuit.add_net(net);
}

fn settle_values(
  circuit: &mut Circuit,
  source_values: &HashMap<PinId, LogicValue>,
) -> HashMap<PinId, LogicValue> {
  settle(
    circuit,
    &HashMap::new(),
    source_values,
    MAX_SETTLE_ITERATIONS,
  );
  circuit
    .pins
    .iter()
    .map(|(&id, pin)| (id, pin.value.clone()))
    .collect()
}

#[test]
fn not_feedback_oscillates() {
  let mut circuit = Circuit::new();
  let (input, output) = gate(&mut circuit, ChipKind::Not, 1);
  connect(&mut circuit, output, input[0]);

  circuit.pins.get_mut(&output).unwrap().value = LogicValue::Bit(false);

  let outcome = settle_with_status(
    &mut circuit,
    &HashMap::new(),
    &HashMap::new(),
    MAX_SETTLE_ITERATIONS,
  );

  assert_eq!(outcome.status, SettleStatus::Oscillating);
}

#[test]
fn stable_gate_chain_reports_stable() {
  let mut circuit = Circuit::new();
  let source = source(&mut circuit);
  let (input, output) = gate(&mut circuit, ChipKind::Not, 1);
  connect(&mut circuit, source, input[0]);

  let sources = HashMap::from([(source, LogicValue::Bit(false))]);
  let outcome = settle_with_status(
    &mut circuit,
    &HashMap::new(),
    &sources,
    MAX_SETTLE_ITERATIONS,
  );

  assert_eq!(outcome.status, SettleStatus::Stable);
  assert_eq!(
    circuit.pins.get(&output).map(|pin| pin.value.clone()),
    Some(LogicValue::Bit(true))
  );
}

#[test]
fn nand_sr_latch_sets_holds_and_resets() {
  let mut circuit = Circuit::new();
  let s = source(&mut circuit);
  let r = source(&mut circuit);
  let (n1_in, q) = gate(&mut circuit, ChipKind::Nand, 2);
  let (n2_in, q_bar) = gate(&mut circuit, ChipKind::Nand, 2);

  connect(&mut circuit, s, n1_in[0]);
  connect(&mut circuit, r, n2_in[0]);
  connect(&mut circuit, q_bar, n1_in[1]);
  connect(&mut circuit, q, n2_in[1]);

  let set = HashMap::from([(s, LogicValue::Bit(false)), (r, LogicValue::Bit(true))]);
  let values = settle_values(&mut circuit, &set);
  assert_eq!(values.get(&q), Some(&LogicValue::Bit(true)));
  assert_eq!(values.get(&q_bar), Some(&LogicValue::Bit(false)));

  let hold = HashMap::from([(s, LogicValue::Bit(true)), (r, LogicValue::Bit(true))]);
  let values = settle_values(&mut circuit, &hold);
  assert_eq!(values.get(&q), Some(&LogicValue::Bit(true)));
  assert_eq!(values.get(&q_bar), Some(&LogicValue::Bit(false)));

  let reset = HashMap::from([(s, LogicValue::Bit(true)), (r, LogicValue::Bit(false))]);
  let values = settle_values(&mut circuit, &reset);
  assert_eq!(values.get(&q), Some(&LogicValue::Bit(false)));
  assert_eq!(values.get(&q_bar), Some(&LogicValue::Bit(true)));
}

#[test]
fn nand_half_adder_truth_table() {
  let mut circuit = Circuit::new();
  let a = source(&mut circuit);
  let b = source(&mut circuit);

  let (n1_in, n1_out) = gate(&mut circuit, ChipKind::Nand, 2);
  connect(&mut circuit, a, n1_in[0]);
  connect(&mut circuit, b, n1_in[1]);

  let (x1_in, x1_out) = gate(&mut circuit, ChipKind::Nand, 2);
  connect(&mut circuit, a, x1_in[0]);
  connect(&mut circuit, n1_out, x1_in[1]);

  let (x2_in, x2_out) = gate(&mut circuit, ChipKind::Nand, 2);
  connect(&mut circuit, b, x2_in[0]);
  connect(&mut circuit, n1_out, x2_in[1]);

  let (sum_in, sum) = gate(&mut circuit, ChipKind::Nand, 2);
  connect(&mut circuit, x1_out, sum_in[0]);
  connect(&mut circuit, x2_out, sum_in[1]);

  let (carry_in, carry) = gate(&mut circuit, ChipKind::Nand, 2);
  connect(&mut circuit, n1_out, carry_in[0]);
  connect(&mut circuit, n1_out, carry_in[1]);

  for a_bit in [false, true] {
    for b_bit in [false, true] {
      let inputs = HashMap::from([(a, LogicValue::Bit(a_bit)), (b, LogicValue::Bit(b_bit))]);
      let values = settle_values(&mut circuit, &inputs);
      assert_eq!(values.get(&sum), Some(&LogicValue::Bit(a_bit ^ b_bit)));
      assert_eq!(values.get(&carry), Some(&LogicValue::Bit(a_bit && b_bit)));
    }
  }
}
