use std::collections::HashMap;

use crate::sim::{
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
  settle_inner(circuit, defs, source_values, max_iterations, 0)
}

fn settle_inner(
  circuit: &mut Circuit,
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
  depth: usize,
) -> Vec<ValueChange> {
  if depth > defs.len() {
    return Vec::new();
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

  for _ in 0..max_iterations {
    let mut changed = false;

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

      let outputs = match &kind {
        ChipKind::Custom(def_id) => evaluate_custom(circuit, defs, chip_id, *def_id, depth),
        ChipKind::Splitter => evaluate_splitter(circuit, chip_id, &pin_order, &input_values),
        ChipKind::Merger => evaluate_merger(circuit, chip_id, &pin_order, &input_values),
        _ => evaluate_kind(&kind, &input_values).map(|output| {
          circuit
            .pins
            .values()
            .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::Out | PinDir::InOut))
            .map(|pin| (pin.id, output.clone()))
            .collect()
        }),
      };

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

    if !changed {
      break;
    }
  }

  changes
}

fn ordered_inputs(
  circuit: &Circuit,
  chip_id: ChipInstId,
  pin_order: &[PinId],
) -> Vec<crate::sim::components::pin::Pin> {
  let mut inputs: Vec<_> = circuit
    .pins
    .values()
    .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::In))
    .cloned()
    .collect();

  if pin_order.is_empty() {
    inputs.sort_by_key(|pin| pin.id.0);
  } else {
    inputs.sort_by_key(|pin| {
      pin_order
        .iter()
        .position(|id| *id == pin.id)
        .unwrap_or(usize::MAX)
    });
  }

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
  depth: usize,
) -> Option<Vec<(PinId, LogicValue)>> {
  let def = defs.get(&def_id)?;
  let pin_order = circuit.chips.get(&chip_id)?.pin_order.clone();

  if pin_order.len() != def.pins.len() {
    return None;
  }

  let child_sources: HashMap<PinId, LogicValue> = def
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

  if circuit
    .chips
    .get(&chip_id)
    .map(|chip| chip.circuit.is_none())
    .unwrap_or(false)
  {
    let runtime = def.circuit.clone();
    circuit.chips.get_mut(&chip_id)?.circuit = Some(runtime);
  }

  let child = circuit.chips.get_mut(&chip_id)?.circuit.as_mut()?;
  settle_inner(
    child,
    defs,
    &child_sources,
    MAX_SETTLE_ITERATIONS,
    depth + 1,
  );

  let mut outputs = Vec::new();
  for (def_pin, parent_pin) in def.pins.iter().zip(pin_order.iter()) {
    if !matches!(def_pin.dir, PinDir::Out | PinDir::InOut) {
      continue;
    }

    if let Some(child_pin) = child.pins.get(&def_pin.id) {
      outputs.push((*parent_pin, child_pin.value.clone()));
    }
  }

  Some(outputs)
}
