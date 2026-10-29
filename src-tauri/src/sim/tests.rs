use std::collections::HashMap;

use uuid::Uuid;

use crate::sim::{
  components::{chip::Chip, circuit::Circuit, net::Net, pin::Pin},
  primitives::{
    chip_kind::ChipKind,
    id::{ChipInstId, NetId, PinId},
    logic,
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

fn eval_kind(kind: &ChipKind, inputs: &[LogicValue]) -> Option<LogicValue> {
  let a = || inputs.first().cloned().unwrap_or(LogicValue::Unknown);
  let b = || inputs.get(1).cloned().unwrap_or(LogicValue::Unknown);
  match kind {
    ChipKind::Nand => Some(logic::nand(&a(), &b())),
    ChipKind::And => Some(logic::and(&a(), &b())),
    ChipKind::Or => Some(logic::or(&a(), &b())),
    ChipKind::Not => Some(logic::not(&a())),
    ChipKind::Nor => Some(logic::nor(&a(), &b())),
    ChipKind::Xor => Some(logic::xor(&a(), &b())),
    ChipKind::Xnor => Some(logic::xnor(&a(), &b())),
    _ => None,
  }
}

fn settle(
  circuit: &mut Circuit,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
) -> HashMap<PinId, LogicValue> {
  let mut pin_net: HashMap<PinId, NetId> = HashMap::new();
  for (net_id, net) in &circuit.nets {
    for pin in net
      .members
      .iter()
      .chain(net.output_pins.iter())
      .chain(net.input_pins.iter())
    {
      pin_net.insert(*pin, *net_id);
    }
  }

  let mut pin_values: HashMap<PinId, LogicValue> = circuit
    .pins
    .iter()
    .map(|(&id, pin)| (id, pin.value.clone()))
    .collect();

  for _ in 0..max_iterations {
    for (pin, value) in source_values {
      pin_values.insert(*pin, value.clone());
    }

    for net in circuit.nets.values_mut() {
      net.resolve(&pin_values);
    }
    let net_values: HashMap<NetId, LogicValue> = circuit
      .nets
      .iter()
      .map(|(&id, net)| (id, net.value.clone()))
      .collect();

    let mut changed = false;
    let chip_ids: Vec<ChipInstId> = circuit.chips.keys().copied().collect();
    for chip_id in chip_ids {
      let kind = circuit.chips[&chip_id].kind.clone();
      let mut inputs: Vec<Pin> = circuit
        .pins
        .values()
        .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::In))
        .cloned()
        .collect();
      inputs.sort_by_key(|pin| pin.id.0);

      let input_values: Vec<LogicValue> = inputs
        .iter()
        .map(|pin| {
          if let Some(net_id) = pin_net.get(&pin.id) {
            net_values
              .get(net_id)
              .cloned()
              .unwrap_or(LogicValue::Unknown)
          } else {
            pin_values
              .get(&pin.id)
              .cloned()
              .unwrap_or(LogicValue::Unknown)
          }
        })
        .collect();

      let Some(output) = eval_kind(&kind, &input_values) else {
        continue;
      };

      let outputs: Vec<Pin> = circuit
        .pins
        .values()
        .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::Out))
        .cloned()
        .collect();
      for pin in outputs {
        let current = pin_values
          .get(&pin.id)
          .cloned()
          .unwrap_or(LogicValue::Unknown);
        if current != output {
          pin_values.insert(pin.id, output.clone());
          changed = true;
        }
      }
    }

    if !changed {
      break;
    }
  }

  for (id, value) in &pin_values {
    if let Some(pin) = circuit.pins.get_mut(id) {
      pin.value = value.clone();
    }
  }

  pin_values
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

  let set = HashMap::from([
    (s, LogicValue::Bit(false)),
    (r, LogicValue::Bit(true)),
  ]);
  let values = settle(&mut circuit, &set, 64);
  assert_eq!(values.get(&q), Some(&LogicValue::Bit(true)));
  assert_eq!(values.get(&q_bar), Some(&LogicValue::Bit(false)));

  let hold = HashMap::from([
    (s, LogicValue::Bit(true)),
    (r, LogicValue::Bit(true)),
  ]);
  let values = settle(&mut circuit, &hold, 64);
  assert_eq!(values.get(&q), Some(&LogicValue::Bit(true)));
  assert_eq!(values.get(&q_bar), Some(&LogicValue::Bit(false)));

  let reset = HashMap::from([
    (s, LogicValue::Bit(true)),
    (r, LogicValue::Bit(false)),
  ]);
  let values = settle(&mut circuit, &reset, 64);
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
      let inputs = HashMap::from([
        (a, LogicValue::Bit(a_bit)),
        (b, LogicValue::Bit(b_bit)),
      ]);
      let values = settle(&mut circuit, &inputs, 64);
      assert_eq!(values.get(&sum), Some(&LogicValue::Bit(a_bit ^ b_bit)));
      assert_eq!(
        values.get(&carry),
        Some(&LogicValue::Bit(a_bit && b_bit))
      );
    }
  }
}
