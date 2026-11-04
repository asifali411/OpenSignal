use std::collections::HashMap;

use crate::sim::{
  components::circuit::Circuit,
  primitives::{
    chip_kind::ChipKind,
    id::{ChipInstId, NetId, PinId},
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
    _ => None,
  }
}

pub fn settle(
  circuit: &mut Circuit,
  source_values: &HashMap<PinId, LogicValue>,
  max_iterations: usize,
) -> Vec<ValueChange> {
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

      let mut inputs: Vec<_> = circuit
        .pins
        .values()
        .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::In))
        .cloned()
        .collect();
      inputs.sort_by_key(|pin| pin.id.0);

      let input_values: Vec<LogicValue> = inputs.iter().map(|pin| pin.value.clone()).collect();

      let Some(output) = evaluate_kind(&kind, &input_values) else {
        continue;
      };

      let output_pins: Vec<PinId> = circuit
        .pins
        .values()
        .filter(|pin| pin.chip == chip_id && matches!(pin.dir, PinDir::Out | PinDir::InOut))
        .map(|pin| pin.id)
        .collect();

      for pin_id in output_pins {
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
