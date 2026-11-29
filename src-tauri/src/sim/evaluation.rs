use std::{
  collections::{hash_map::DefaultHasher, HashMap, HashSet},
  hash::{Hash, Hasher},
};

use crate::sim::{
  compiled::CompiledChip,
  components::{chip_def::ChipDefLogic, circuit::Circuit},
  primitives::{
    chip_kind::ChipKind,
    id::{ChipDefId, ChipInstId, NetId, PinId},
    logic,
    pin_kind::PinDir,
    value::LogicValue,
  },
};

pub const MAX_SETTLE_ITERATIONS: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum ValueChange {
  Pin { pin_id: PinId, value: LogicValue },
  Net { net_id: NetId, value: LogicValue },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettleStatus {
  Stable,
  Oscillating,
  Unsettled,
}

impl SettleStatus {
  pub fn is_stable(self) -> bool {
    matches!(self, Self::Stable)
  }

  fn combine(self, other: Self) -> Self {
    match (self, other) {
      (Self::Oscillating, _) | (_, Self::Oscillating) => Self::Oscillating,
      (Self::Unsettled, _) | (_, Self::Unsettled) => Self::Unsettled,
      _ => Self::Stable,
    }
  }
}

#[derive(Debug, Clone)]
pub struct SettleOutcome {
  pub changes: Vec<ValueChange>,
  pub status: SettleStatus,
}

impl SettleOutcome {
  pub fn is_stable(&self) -> bool {
    self.status.is_stable()
  }
}

pub fn evaluate_kind(kind: &ChipKind, inputs: &[LogicValue]) -> Option<LogicValue> {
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
    ChipKind::Clock => None,
    _ => None,
  }
}

pub fn settle(
  circuit: &mut Circuit,
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
) -> Vec<ValueChange> {
  settle_with_status(circuit, defs, source_values, max_iterations).changes
}

pub fn settle_with_status(
  circuit: &mut Circuit,
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
) -> SettleOutcome {
  settle_inner(circuit, defs, source_values, max_iterations, 0)
}

fn settle_inner(
  circuit: &mut Circuit,
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
  depth: usize,
) -> SettleOutcome {
  if depth > defs.len() {
    return SettleOutcome {
      changes: Vec::new(),
      status: SettleStatus::Unsettled,
    };
  }

  let mut changes = Vec::new();

  for (pin_id, value) in source_values {
    let Some(pin) = circuit.pins.get_mut(pin_id) else {
      continue;
    };

    if pin.value != *value {
      pin.value = value.clone();
      changes.push(ValueChange::Pin {
        pin_id: *pin_id,
        value: value.clone(),
      });
    }
  }

  let mut status = SettleStatus::Unsettled;
  let mut seen = HashSet::new();
  seen.insert(circuit_signature(circuit));

  for _ in 0..max_iterations {
    let mut changed = false;
    let mut iteration_status = SettleStatus::Stable;

    let pin_values: HashMap<PinId, LogicValue> = circuit
      .pins
      .iter()
      .map(|(id, pin)| (*id, pin.value.clone()))
      .collect();

    for net in circuit.nets.values_mut() {
      let previous = net.value.clone();
      let value = if net.output_pins.is_empty() {
        LogicValue::Bit(false)
      } else {
        net.resolve(&pin_values)
      };

      if value != previous {
        net.value = value.clone();
        changes.push(ValueChange::Net {
          net_id: net.id,
          value,
        });
        changed = true;
      }
    }

    let net_values: Vec<(NetId, LogicValue)> = circuit
      .nets
      .values()
      .map(|net| (net.id, net.value.clone()))
      .collect();

    for (net_id, value) in net_values {
      let input_pins = circuit.nets[&net_id].input_pins.clone();

      for pin_id in input_pins {
        let Some(pin) = circuit.pins.get_mut(&pin_id) else {
          continue;
        };

        if pin.value != value {
          pin.value = value.clone();
          changes.push(ValueChange::Pin {
            pin_id,
            value: value.clone(),
          });
          changed = true;
        }
      }
    }

    let chip_ids: Vec<ChipInstId> = circuit.chips.keys().copied().collect();

    for chip_id in chip_ids {
      let kind = circuit.chips[&chip_id].kind.clone();
      let pin_order = circuit
        .chips
        .get(&chip_id)
        .map(|chip| chip.pin_order.clone())
        .unwrap_or_default();

      let inputs: Vec<_> = ordered_inputs(circuit, chip_id, &pin_order);

      let input_values: Vec<LogicValue> = inputs.iter().map(|pin| pin.value.clone()).collect();

      let (outputs, chip_status) = match &kind {
        ChipKind::Custom(def_id) => evaluate_custom(circuit, defs, chip_id, *def_id, depth),
        ChipKind::Splitter => (
          evaluate_splitter(circuit, chip_id, &pin_order, &input_values),
          SettleStatus::Stable,
        ),
        ChipKind::Merger => (
          evaluate_merger(circuit, chip_id, &pin_order, &input_values),
          SettleStatus::Stable,
        ),
        _ => (
          evaluate_kind(&kind, &input_values).map(|output| {
            output_pin_ids(circuit, chip_id, &pin_order)
              .into_iter()
              .map(|pin_id| (pin_id, output.clone()))
              .collect()
          }),
          SettleStatus::Stable,
        ),
      };

      iteration_status = iteration_status.combine(chip_status);

      let Some(outputs) = outputs else {
        continue;
      };

      for (pin_id, output) in outputs {
        let Some(pin) = circuit.pins.get_mut(&pin_id) else {
          continue;
        };

        if pin.value != output {
          pin.value = output.clone();
          changes.push(ValueChange::Pin {
            pin_id,
            value: output.clone(),
          });
          changed = true;
        }
      }
    }

    if !iteration_status.is_stable() {
      status = iteration_status;
      break;
    }

    if !changed {
      status = SettleStatus::Stable;
      break;
    }

    if !seen.insert(circuit_signature(circuit)) {
      status = SettleStatus::Oscillating;
      break;
    }
  }

  SettleOutcome { changes, status }
}

fn circuit_signature(circuit: &Circuit) -> u64 {
  let mut hasher = DefaultHasher::new();

  for (pin_id, pin) in &circuit.pins {
    pin_id.hash(&mut hasher);
    pin.value.hash(&mut hasher);
  }

  for (net_id, net) in &circuit.nets {
    net_id.hash(&mut hasher);
    net.value.hash(&mut hasher);
  }

  hasher.finish()
}

fn ordered_inputs(
  circuit: &Circuit,
  chip_id: ChipInstId,
  pin_order: &[PinId],
) -> Vec<crate::sim::components::pin::Pin> {
  if !pin_order.is_empty() {
    return pin_order
      .iter()
      .filter_map(|pin_id| circuit.pins.get(pin_id))
      .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::In))
      .cloned()
      .collect();
  }

  let mut inputs: Vec<_> = circuit
    .pins
    .values()
    .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::In))
    .cloned()
    .collect();

  inputs.sort_by_key(|pin| pin.id.0);
  inputs
}

fn output_pin_ids(circuit: &Circuit, chip_id: ChipInstId, pin_order: &[PinId]) -> Vec<PinId> {
  if pin_order.is_empty() {
    let mut pins: Vec<_> = circuit
      .pins
      .values()
      .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::Out | PinDir::InOut))
      .map(|pin| (pin.id.0, pin.id))
      .collect();
    pins.sort_by_key(|(uuid, _)| *uuid);
    return pins.into_iter().map(|(_, pin_id)| pin_id).collect();
  }

  pin_order
    .iter()
    .copied()
    .filter(|pin_id| {
      circuit
        .pins
        .get(pin_id)
        .map(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::Out | PinDir::InOut))
        .unwrap_or(false)
    })
    .collect()
}

fn evaluate_splitter(
  circuit: &Circuit,
  chip_id: ChipInstId,
  pin_order: &[PinId],
  inputs: &[LogicValue],
) -> Option<Vec<(PinId, LogicValue)>> {
  let input = inputs.first()?;
  let outputs = output_pin_ids(circuit, chip_id, pin_order);
  let bits = logic::split_bus(input, outputs.len() as u32);

  Some(
    outputs
      .into_iter()
      .enumerate()
      .map(|(index, pin_id)| {
        let value = bits
          .as_ref()
          .map(|bits| LogicValue::Bit(bits[index]))
          .unwrap_or(LogicValue::Unknown);
        (pin_id, value)
      })
      .collect(),
  )
}

fn evaluate_merger(
  circuit: &Circuit,
  chip_id: ChipInstId,
  pin_order: &[PinId],
  inputs: &[LogicValue],
) -> Option<Vec<(PinId, LogicValue)>> {
  let output = output_pin_ids(circuit, chip_id, pin_order)
    .into_iter()
    .next()?;
  let bits = inputs
    .iter()
    .map(|value| match value {
      LogicValue::Bit(bit) => Some(*bit),
      LogicValue::Bus(bits) if bits.len() == 1 => Some(bits[0]),
      _ => None,
    })
    .collect::<Option<Vec<_>>>();

  let value = bits
    .map(|bits| logic::merge_bits(&bits))
    .unwrap_or(LogicValue::Unknown);

  Some(vec![(output, value)])
}

fn evaluate_custom(
  circuit: &mut Circuit,
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  chip_id: ChipInstId,
  def_id: ChipDefId,
  _depth: usize,
) -> (Option<Vec<(PinId, LogicValue)>>, SettleStatus) {
  let Some(def) = defs.get(&def_id) else {
    return (None, SettleStatus::Stable);
  };
  let Some(pin_order) = circuit
    .chips
    .get(&chip_id)
    .map(|chip| chip.pin_order.clone())
  else {
    return (None, SettleStatus::Stable);
  };

  if pin_order.len() != def.pins.len() {
    return (None, SettleStatus::Stable);
  }

  let sources: HashMap<PinId, LogicValue> = def
    .pins
    .iter()
    .zip(pin_order.iter())
    .filter(|(def_pin, _)| matches!(def_pin.dir, PinDir::In | PinDir::InOut))
    .filter_map(|(def_pin, parent_pin)| {
      circuit
        .pins
        .get(parent_pin)
        .map(|pin| (def_pin.id, pin.value.clone()))
    })
    .collect();

  let (compiled, status) = {
    let Some(chip) = circuit.chips.get_mut(&chip_id) else {
      return (None, SettleStatus::Stable);
    };
    let compiled = chip
      .compiled
      .get_or_insert_with(|| CompiledChip::compile(def, defs));
    let status = compiled.settle(&sources);
    (compiled, status)
  };

  let mut outputs = Vec::new();
  for (def_pin, parent_pin) in def.pins.iter().zip(pin_order.iter()) {
    if !matches!(def_pin.dir, PinDir::Out | PinDir::InOut) {
      continue;
    }

    if let Some(value) = compiled.output(def_pin.id) {
      outputs.push((*parent_pin, value.clone()));
    }
  }

  (Some(outputs), status)
}
