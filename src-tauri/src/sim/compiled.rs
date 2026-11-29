use std::{
  collections::{hash_map::DefaultHasher, HashMap, HashSet},
  hash::{Hash, Hasher},
};

use crate::sim::{
  components::{chip::Chip, chip_def::ChipDefLogic, circuit::Circuit},
  evaluation::{evaluate_kind, SettleStatus, MAX_SETTLE_ITERATIONS},
  primitives::{
    chip_kind::ChipKind,
    id::{ChipDefId, PinId},
    logic,
    pin_kind::PinDir,
    value::LogicValue,
  },
};

#[derive(Debug, Clone)]
enum NodeKind {
  Gate(ChipKind),
  Splitter,
  Merger,
}

#[derive(Debug, Clone)]
struct CompiledNode {
  kind: NodeKind,
  inputs: Vec<usize>,
  outputs: Vec<usize>,
}

#[derive(Debug, Clone)]
struct CompiledNet {
  drivers: Vec<usize>,
  sinks: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct CompiledChip {
  slots: Vec<LogicValue>,
  net_values: Vec<LogicValue>,
  nets: Vec<CompiledNet>,
  nodes: Vec<CompiledNode>,
  input_slots: HashMap<PinId, usize>,
  output_slots: HashMap<PinId, usize>,
}

impl CompiledChip {
  pub fn compile(def: &ChipDefLogic, defs: &HashMap<ChipDefId, ChipDefLogic>) -> Self {
    let mut builder = Builder {
      defs,
      slots: Vec::new(),
      net_values: Vec::new(),
      nets: Vec::new(),
      nodes: Vec::new(),
    };

    let top_slots = builder.compile_circuit(&def.circuit, &HashMap::new(), 0);
    builder.compiled(def, &top_slots)
  }

  pub fn settle(&mut self, sources: &HashMap<PinId, LogicValue>) -> SettleStatus {
    for (pin_id, slot) in &self.input_slots {
      if let Some(value) = sources.get(pin_id) {
        self.slots[*slot] = value.clone();
      }
    }

    let mut status = SettleStatus::Unsettled;
    let mut seen = HashSet::new();
    seen.insert(self.signature());

    for _ in 0..MAX_SETTLE_ITERATIONS {
      let mut changed = false;

      for index in 0..self.nets.len() {
        let value = resolve(&self.nets[index].drivers, &self.slots);

        if self.net_values[index] != value {
          self.net_values[index] = value;
          changed = true;
        }
      }

      for index in 0..self.nets.len() {
        let value = self.net_values[index].clone();

        for sink in &self.nets[index].sinks {
          if self.slots[*sink] != value {
            self.slots[*sink] = value.clone();
            changed = true;
          }
        }
      }

      for node in &self.nodes {
        let outputs = evaluate_node(node, &self.slots);

        if outputs.is_empty() {
          continue;
        }

        for (slot, value) in node.outputs.iter().zip(outputs) {
          if self.slots[*slot] != value {
            self.slots[*slot] = value;
            changed = true;
          }
        }
      }

      if !changed {
        status = SettleStatus::Stable;
        break;
      }

      if !seen.insert(self.signature()) {
        status = SettleStatus::Oscillating;
        break;
      }
    }

    status
  }

  fn signature(&self) -> u64 {
    let mut hasher = DefaultHasher::new();

    for value in &self.slots {
      value.hash(&mut hasher);
    }

    for value in &self.net_values {
      value.hash(&mut hasher);
    }

    hasher.finish()
  }

  pub fn output(&self, pin_id: PinId) -> Option<&LogicValue> {
    self
      .output_slots
      .get(&pin_id)
      .map(|slot| &self.slots[*slot])
  }
}

struct Builder<'a> {
  defs: &'a HashMap<ChipDefId, ChipDefLogic>,
  slots: Vec<LogicValue>,
  net_values: Vec<LogicValue>,
  nets: Vec<CompiledNet>,
  nodes: Vec<CompiledNode>,
}

impl<'a> Builder<'a> {
  fn compiled(self, def: &ChipDefLogic, top_slots: &HashMap<PinId, usize>) -> CompiledChip {
    let mut input_slots = HashMap::new();
    let mut output_slots = HashMap::new();

    for pin in &def.pins {
      let Some(slot) = top_slots.get(&pin.id).copied() else {
        continue;
      };

      match pin.dir {
        PinDir::In | PinDir::InOut => {
          input_slots.insert(pin.id, slot);
        }
        PinDir::Out => {}
      }

      if matches!(pin.dir, PinDir::Out | PinDir::InOut) {
        output_slots.insert(pin.id, slot);
      }
    }

    CompiledChip {
      slots: self.slots,
      net_values: self.net_values,
      nets: self.nets,
      nodes: self.nodes,
      input_slots,
      output_slots,
    }
  }

  fn compile_circuit(
    &mut self,
    circuit: &Circuit,
    aliases: &HashMap<PinId, usize>,
    depth: usize,
  ) -> HashMap<PinId, usize> {
    if depth > self.defs.len() {
      return HashMap::new();
    }

    let mut slots = HashMap::with_capacity(circuit.pins.len());

    for (pin_id, pin) in &circuit.pins {
      let slot = match aliases.get(pin_id) {
        Some(slot) => *slot,
        None => self.allocate(pin.value.clone()),
      };
      slots.insert(*pin_id, slot);
    }

    for net in circuit.nets.values() {
      let drivers = net
        .output_pins
        .iter()
        .filter_map(|pin_id| slots.get(pin_id).copied())
        .collect();
      let sinks = net
        .input_pins
        .iter()
        .filter_map(|pin_id| slots.get(pin_id).copied())
        .collect();

      self.nets.push(CompiledNet { drivers, sinks });
      self.net_values.push(net.value.clone());
    }

    for chip in circuit.chips.values() {
      match &chip.kind {
        ChipKind::Custom(def_id) => {
          let Some(def) = self.defs.get(def_id) else {
            continue;
          };

          let mut child_aliases = HashMap::with_capacity(def.pins.len());

          for (def_pin, parent_pin) in def.pins.iter().zip(chip.pin_order.iter()) {
            if let Some(slot) = slots.get(parent_pin) {
              child_aliases.insert(def_pin.id, *slot);
            }
          }

          self.compile_circuit(&def.circuit, &child_aliases, depth + 1);
        }
        ChipKind::Splitter => {
          let node = splitter_node(circuit, chip, &slots);
          self.nodes.push(node);
        }
        ChipKind::Merger => {
          let node = merger_node(circuit, chip, &slots);
          self.nodes.push(node);
        }
        kind if is_gate(kind) => {
          let node = gate_node(circuit, chip, &slots);
          self.nodes.push(node);
        }
        _ => {}
      }
    }

    slots
  }

  fn allocate(&mut self, value: LogicValue) -> usize {
    let index = self.slots.len();
    self.slots.push(value);
    index
  }
}

fn is_gate(kind: &ChipKind) -> bool {
  matches!(
    kind,
    ChipKind::Nand
      | ChipKind::And
      | ChipKind::Or
      | ChipKind::Not
      | ChipKind::Nor
      | ChipKind::Xor
      | ChipKind::Xnor
  )
}

fn gate_node(circuit: &Circuit, chip: &Chip, slots: &HashMap<PinId, usize>) -> CompiledNode {
  let inputs = ordered_pins(circuit, chip, &[PinDir::In])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  let outputs = ordered_pins(circuit, chip, &[PinDir::Out, PinDir::InOut])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  CompiledNode {
    kind: NodeKind::Gate(chip.kind.clone()),
    inputs,
    outputs,
  }
}

fn splitter_node(circuit: &Circuit, chip: &Chip, slots: &HashMap<PinId, usize>) -> CompiledNode {
  let inputs = ordered_pins(circuit, chip, &[PinDir::In])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  let outputs = ordered_pins(circuit, chip, &[PinDir::Out, PinDir::InOut])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  CompiledNode {
    kind: NodeKind::Splitter,
    inputs,
    outputs,
  }
}

fn merger_node(circuit: &Circuit, chip: &Chip, slots: &HashMap<PinId, usize>) -> CompiledNode {
  let inputs = ordered_pins(circuit, chip, &[PinDir::In])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  let outputs = ordered_pins(circuit, chip, &[PinDir::Out, PinDir::InOut])
    .into_iter()
    .filter_map(|pin_id| slots.get(&pin_id).copied())
    .collect();

  CompiledNode {
    kind: NodeKind::Merger,
    inputs,
    outputs,
  }
}

fn ordered_pins(circuit: &Circuit, chip: &Chip, dirs: &[PinDir]) -> Vec<PinId> {
  if !chip.pin_order.is_empty() {
    return chip
      .pin_order
      .iter()
      .copied()
      .filter(|pin_id| {
        circuit
          .pins
          .get(pin_id)
          .map(|pin| pin.chip == chip.id && dirs.contains(&pin.dir))
          .unwrap_or(false)
      })
      .collect();
  }

  let mut pins: Vec<_> = circuit
    .pins
    .values()
    .filter(|pin| pin.chip == chip.id && dirs.contains(&pin.dir))
    .collect();

  pins.sort_by_key(|pin| pin.id.0);
  pins.into_iter().map(|pin| pin.id).collect()
}

fn resolve(drivers: &[usize], slots: &[LogicValue]) -> LogicValue {
  let mut resolved: Option<LogicValue> = None;

  for driver in drivers {
    let value = &slots[*driver];

    match &resolved {
      None => resolved = Some(value.clone()),
      Some(existing) if existing == value => {}
      Some(_) => return LogicValue::Unknown,
    }
  }

  resolved.unwrap_or(LogicValue::Bit(false))
}

fn evaluate_node(node: &CompiledNode, slots: &[LogicValue]) -> Vec<LogicValue> {
  match &node.kind {
    NodeKind::Gate(kind) => {
      let inputs: Vec<LogicValue> = node
        .inputs
        .iter()
        .map(|slot| slots[*slot].clone())
        .collect();
      let value = evaluate_kind(kind, &inputs).unwrap_or(LogicValue::Unknown);
      vec![value; node.outputs.len()]
    }
    NodeKind::Splitter => {
      let Some(input) = node.inputs.first() else {
        return Vec::new();
      };
      let bits = logic::split_bus(&slots[*input], node.outputs.len() as u32);

      node
        .outputs
        .iter()
        .enumerate()
        .map(|(index, _)| match &bits {
          Some(bits) => LogicValue::Bit(bits[index]),
          None => LogicValue::Unknown,
        })
        .collect()
    }
    NodeKind::Merger => {
      if node.outputs.is_empty() {
        return Vec::new();
      }

      let bits = node
        .inputs
        .iter()
        .map(|slot| match &slots[*slot] {
          LogicValue::Bit(bit) => Some(*bit),
          LogicValue::Bus(bits) if bits.len() == 1 => Some(bits[0]),
          _ => None,
        })
        .collect::<Option<Vec<_>>>();

      let value = bits
        .map(|bits| logic::merge_bits(&bits))
        .unwrap_or(LogicValue::Unknown);

      vec![value]
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::{
    components::{chip_def::PinDefLogic, wire::Wire},
    primitives::{
      id::{ChipInstId, WireId},
      value::LogicValue,
    },
  };
  use uuid::Uuid;

  fn add_chip(circuit: &mut Circuit, kind: ChipKind) -> ChipInstId {
    let id = ChipInstId(Uuid::new_v4());
    circuit.add_chip(Chip::new(id, kind));
    id
  }

  fn add_pin(circuit: &mut Circuit, chip: ChipInstId, dir: PinDir) -> PinId {
    let id = PinId(Uuid::new_v4());
    circuit.add_pin(crate::sim::components::pin::Pin::new(id, dir, chip));
    id
  }

  fn wire(circuit: &mut Circuit, from_pin: PinId, to_pin: PinId) {
    circuit.add_wire(Wire::new(WireId(Uuid::new_v4()), from_pin, to_pin));
  }

  fn boundary(circuit: &mut Circuit, kind: ChipKind, dir: PinDir) -> PinId {
    let chip = add_chip(circuit, kind);
    add_pin(circuit, chip, dir)
  }

  fn inverter_def() -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let input = boundary(&mut circuit, ChipKind::In1, PinDir::Out);
    let not_chip = add_chip(&mut circuit, ChipKind::Not);
    let not_in = add_pin(&mut circuit, not_chip, PinDir::In);
    let not_out = add_pin(&mut circuit, not_chip, PinDir::Out);
    let output = boundary(&mut circuit, ChipKind::Out1, PinDir::In);

    wire(&mut circuit, input, not_in);
    wire(&mut circuit, not_out, output);
    circuit.rebuild_nets();

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: "inverter".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: vec![def_pin(input, PinDir::In), def_pin(output, PinDir::Out)],
      circuit,
    }
  }

  fn wrapper_def(inverter: &ChipDefLogic) -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let input = boundary(&mut circuit, ChipKind::In1, PinDir::Out);

    let inner_chip = ChipInstId(Uuid::new_v4());
    let inner_in = PinId(Uuid::new_v4());
    let inner_out = PinId(Uuid::new_v4());
    let mut chip = Chip::new(inner_chip, ChipKind::Custom(inverter.id));
    chip.pin_order = vec![inner_in, inner_out];
    circuit.add_chip(chip);
    circuit.add_pin(crate::sim::components::pin::Pin::new(
      inner_in,
      PinDir::In,
      inner_chip,
    ));
    circuit.add_pin(crate::sim::components::pin::Pin::new(
      inner_out,
      PinDir::Out,
      inner_chip,
    ));

    let output = boundary(&mut circuit, ChipKind::Out1, PinDir::In);

    wire(&mut circuit, input, inner_in);
    wire(&mut circuit, inner_out, output);
    circuit.rebuild_nets();

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: "wrapper".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: vec![def_pin(input, PinDir::In), def_pin(output, PinDir::Out)],
      circuit,
    }
  }

  fn latch_def() -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let set = boundary(&mut circuit, ChipKind::In1, PinDir::Out);
    let reset = boundary(&mut circuit, ChipKind::In1, PinDir::Out);

    let first = add_chip(&mut circuit, ChipKind::Nand);
    let first_a = add_pin(&mut circuit, first, PinDir::In);
    let first_b = add_pin(&mut circuit, first, PinDir::In);
    let q = add_pin(&mut circuit, first, PinDir::Out);

    let second = add_chip(&mut circuit, ChipKind::Nand);
    let second_a = add_pin(&mut circuit, second, PinDir::In);
    let second_b = add_pin(&mut circuit, second, PinDir::In);
    let q_bar = add_pin(&mut circuit, second, PinDir::Out);

    let q_out = boundary(&mut circuit, ChipKind::Out1, PinDir::In);
    let q_bar_out = boundary(&mut circuit, ChipKind::Out1, PinDir::In);

    wire(&mut circuit, set, first_a);
    wire(&mut circuit, reset, second_a);
    wire(&mut circuit, q_bar, first_b);
    wire(&mut circuit, q, second_b);
    wire(&mut circuit, q, q_out);
    wire(&mut circuit, q_bar, q_bar_out);
    circuit.rebuild_nets();

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: "latch".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: vec![
        def_pin(set, PinDir::In),
        def_pin(reset, PinDir::In),
        def_pin(q_out, PinDir::Out),
        def_pin(q_bar_out, PinDir::Out),
      ],
      circuit,
    }
  }

  fn def_pin(id: PinId, dir: PinDir) -> PinDefLogic {
    PinDefLogic {
      id,
      name: None,
      dir,
      width: 1,
    }
  }

  fn compile_and_run(
    def: &ChipDefLogic,
    defs: &HashMap<ChipDefId, ChipDefLogic>,
    inputs: &[LogicValue],
  ) -> Vec<LogicValue> {
    let mut compiled = CompiledChip::compile(def, defs);
    let sources: HashMap<PinId, LogicValue> = def
      .pins
      .iter()
      .filter(|pin| matches!(pin.dir, PinDir::In))
      .zip(inputs.iter())
      .map(|(pin, value)| (pin.id, value.clone()))
      .collect();

    compiled.settle(&sources);

    def
      .pins
      .iter()
      .filter(|pin| matches!(pin.dir, PinDir::Out))
      .filter_map(|pin| compiled.output(pin.id).cloned())
      .collect()
  }

  #[test]
  fn flattened_nested_custom_chip_evaluates() {
    let inverter = inverter_def();
    let wrapper = wrapper_def(&inverter);
    let defs = HashMap::from([
      (inverter.id, inverter.clone()),
      (wrapper.id, wrapper.clone()),
    ]);

    assert_eq!(
      compile_and_run(&inverter, &defs, &[LogicValue::Bit(false)]),
      vec![LogicValue::Bit(true)]
    );
    assert_eq!(
      compile_and_run(&wrapper, &defs, &[LogicValue::Bit(false)]),
      vec![LogicValue::Bit(true)]
    );
    assert_eq!(
      compile_and_run(&wrapper, &defs, &[LogicValue::Bit(true)]),
      vec![LogicValue::Bit(false)]
    );
  }

  #[test]
  fn compiled_latch_retains_state_between_settles() {
    let def = latch_def();
    let defs = HashMap::from([(def.id, def.clone())]);
    let mut compiled = CompiledChip::compile(&def, &defs);

    let run_with = |compiled: &mut CompiledChip, set: bool, reset: bool| {
      let sources = HashMap::from([
        (def.pins[0].id, LogicValue::Bit(set)),
        (def.pins[1].id, LogicValue::Bit(reset)),
      ]);
      compiled.settle(&sources);
      (
        compiled.output(def.pins[2].id).cloned(),
        compiled.output(def.pins[3].id).cloned(),
      )
    };

    assert_eq!(
      run_with(&mut compiled, false, true),
      (Some(LogicValue::Bit(true)), Some(LogicValue::Bit(false)))
    );
    assert_eq!(
      run_with(&mut compiled, true, true),
      (Some(LogicValue::Bit(true)), Some(LogicValue::Bit(false)))
    );
    assert_eq!(
      run_with(&mut compiled, true, false),
      (Some(LogicValue::Bit(false)), Some(LogicValue::Bit(true)))
    );
  }
}
