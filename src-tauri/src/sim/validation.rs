use std::collections::HashMap;

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::sim::{
  components::circuit::Circuit,
  primitives::{
    color::Color,
    id::{ChipInstId, NetId, PinId},
    pin_kind::PinDir,
  },
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationError {
  UnknownPin(PinId),
  WidthMismatch {
    net: NetId,
    pin: PinId,
    expected: u32,
    found: u32,
  },
  ValueWidthMismatch {
    pin: PinId,
    expected: u32,
    found: u32,
  },
  MultipleDrivers {
    net: NetId,
    drivers: usize,
  },
  DirectionMismatch {
    net: NetId,
    pin: PinId,
  },
  Cycle(Vec<ChipInstId>),
}

fn net_pins(net: &crate::sim::components::net::Net) -> IndexSet<PinId> {
  let mut pins = net.members.clone();
  pins.extend(net.output_pins.iter().copied());
  pins.extend(net.input_pins.iter().copied());
  pins
}

pub fn validate_net_widths(
  circuit: &Circuit,
  net: &crate::sim::components::net::Net,
) -> Vec<ValidationError> {
  let mut errors = Vec::new();
  let mut expected: Option<u32> = None;

  for pin_id in net_pins(net) {
    let Some(pin) = circuit.pins.get(&pin_id) else {
      errors.push(ValidationError::UnknownPin(pin_id));
      continue;
    };
    match expected {
      None => expected = Some(pin.width),
      Some(width) if width != pin.width => {
        errors.push(ValidationError::WidthMismatch {
          net: net.id,
          pin: pin_id,
          expected: width,
          found: pin.width,
        });
      }
      _ => {}
    }
  }

  errors
}

pub fn validate_widths(circuit: &Circuit) -> Vec<ValidationError> {
  let mut errors = Vec::new();
  for net in circuit.nets.values() {
    errors.extend(validate_net_widths(circuit, net));
  }
  errors
}

pub fn validate_directions(circuit: &Circuit) -> Vec<ValidationError> {
  let mut errors = Vec::new();
  for net in circuit.nets.values() {
    if net.output_pins.len() > 1 {
      errors.push(ValidationError::MultipleDrivers {
        net: net.id,
        drivers: net.output_pins.len(),
      });
    }
    for &pin_id in &net.output_pins {
      match circuit.pins.get(&pin_id) {
        None => errors.push(ValidationError::UnknownPin(pin_id)),
        Some(pin) if !matches!(pin.dir, PinDir::Out | PinDir::InOut) => {
          errors.push(ValidationError::DirectionMismatch {
            net: net.id,
            pin: pin_id,
          });
        }
        _ => {}
      }
    }
    for &pin_id in &net.input_pins {
      match circuit.pins.get(&pin_id) {
        None => errors.push(ValidationError::UnknownPin(pin_id)),
        Some(pin) if !matches!(pin.dir, PinDir::In | PinDir::InOut) => {
          errors.push(ValidationError::DirectionMismatch {
            net: net.id,
            pin: pin_id,
          });
        }
        _ => {}
      }
    }
  }
  errors
}

pub fn detect_cycles(circuit: &Circuit) -> Vec<Vec<ChipInstId>> {
  let mut adjacency: HashMap<ChipInstId, Vec<ChipInstId>> = HashMap::new();
  for net in circuit.nets.values() {
    let drivers: Vec<ChipInstId> = net
      .output_pins
      .iter()
      .filter_map(|pin_id| circuit.pins.get(pin_id).map(|pin| pin.chip))
      .collect();
    let consumers: Vec<ChipInstId> = net
      .input_pins
      .iter()
      .filter_map(|pin_id| circuit.pins.get(pin_id).map(|pin| pin.chip))
      .collect();
    for &from in &drivers {
      for &to in &consumers {
        if from != to {
          adjacency.entry(from).or_default().push(to);
        }
      }
    }
  }

  let mut color: HashMap<ChipInstId, Color> =
    circuit.chips.keys().map(|&id| (id, Color::White)).collect();
  let mut stack = Vec::new();
  let mut cycles = Vec::new();

  let nodes: Vec<ChipInstId> = circuit.chips.keys().copied().collect();
  for node in nodes {
    if color.get(&node).copied() == Some(Color::White) {
      dfs(node, &adjacency, &mut color, &mut stack, &mut cycles);
    }
  }
  cycles
}

fn dfs(
  node: ChipInstId,
  adjacency: &HashMap<ChipInstId, Vec<ChipInstId>>,
  color: &mut HashMap<ChipInstId, Color>,
  stack: &mut Vec<ChipInstId>,
  cycles: &mut Vec<Vec<ChipInstId>>,
) {
  color.insert(node, Color::Gray);
  stack.push(node);

  if let Some(neighbors) = adjacency.get(&node) {
    for &next in neighbors {
      match color.get(&next).copied().unwrap_or(Color::White) {
        Color::White => dfs(next, adjacency, color, stack, cycles),
        Color::Gray => {
          if let Some(position) = stack.iter().position(|&n| n == next) {
            cycles.push(stack[position..].to_vec());
          }
        }
        Color::Black => {}
      }
    }
  }

  stack.pop();
  color.insert(node, Color::Black);
}

pub fn validate(circuit: &Circuit) -> Vec<ValidationError> {
  let mut errors = validate_widths(circuit);
  errors.extend(validate_directions(circuit));
  for cycle in detect_cycles(circuit) {
    errors.push(ValidationError::Cycle(cycle));
  }
  errors
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::{
    components::{chip::Chip, net::Net, pin::Pin},
    primitives::{
      chip_kind::ChipKind,
      id::{ChipInstId, NetId, PinId},
    },
  };
  use uuid::Uuid;

  fn circuit() -> Circuit {
    Circuit::new()
  }

  fn add_chip(circuit: &mut Circuit) -> ChipInstId {
    let id = ChipInstId(Uuid::new_v4());
    circuit.add_chip(Chip::new(id, ChipKind::And));
    id
  }

  fn add_pin(circuit: &mut Circuit, dir: PinDir, chip: ChipInstId, width: u32) -> PinId {
    let id = PinId(Uuid::new_v4());
    let mut pin = Pin::new(id, dir, chip);
    pin.width = width;
    circuit.add_pin(pin);
    id
  }

  #[test]
  fn width_mismatch_is_reported() {
    let mut circuit = circuit();
    let chip = add_chip(&mut circuit);
    let a = add_pin(&mut circuit, PinDir::Out, chip, 1);
    let b = add_pin(&mut circuit, PinDir::In, chip, 4);
    let mut net = Net::new(NetId(Uuid::new_v4()));
    net.add_output(a);
    net.add_input(b);
    circuit.add_net(net);
    let errors = validate_widths(&circuit);
    assert!(errors
      .iter()
      .any(|e| matches!(e, ValidationError::WidthMismatch { .. })));
  }

  #[test]
  fn direction_mismatch_is_reported() {
    let mut circuit = circuit();
    let chip = add_chip(&mut circuit);
    let input = add_pin(&mut circuit, PinDir::In, chip, 1);
    let mut net = Net::new(NetId(Uuid::new_v4()));
    net.add_output(input);
    circuit.add_net(net);
    let errors = validate_directions(&circuit);
    assert!(errors
      .iter()
      .any(|e| matches!(e, ValidationError::DirectionMismatch { .. })));
  }

  #[test]
  fn multiple_drivers_are_reported() {
    let mut circuit = circuit();
    let chip = add_chip(&mut circuit);
    let a = add_pin(&mut circuit, PinDir::Out, chip, 1);
    let b = add_pin(&mut circuit, PinDir::Out, chip, 1);
    let mut net = Net::new(NetId(Uuid::new_v4()));
    net.add_output(a);
    net.add_output(b);
    circuit.add_net(net);
    let errors = validate_directions(&circuit);
    assert!(errors
      .iter()
      .any(|e| matches!(e, ValidationError::MultipleDrivers { drivers: 2, .. })));
  }

  #[test]
  fn cycle_between_two_chips_is_detected() {
    let mut circuit = circuit();
    let chip_a = add_chip(&mut circuit);
    let chip_b = add_chip(&mut circuit);

    let a_out = add_pin(&mut circuit, PinDir::Out, chip_a, 1);
    let b_in = add_pin(&mut circuit, PinDir::In, chip_b, 1);
    let mut net1 = Net::new(NetId(Uuid::new_v4()));
    net1.add_output(a_out);
    net1.add_input(b_in);
    circuit.add_net(net1);

    let b_out = add_pin(&mut circuit, PinDir::Out, chip_b, 1);
    let a_in = add_pin(&mut circuit, PinDir::In, chip_a, 1);
    let mut net2 = Net::new(NetId(Uuid::new_v4()));
    net2.add_output(b_out);
    net2.add_input(a_in);
    circuit.add_net(net2);

    let cycles = detect_cycles(&circuit);
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].len(), 2);
  }

  #[test]
  fn acyclic_circuit_has_no_cycles() {
    let mut circuit = circuit();
    let chip_a = add_chip(&mut circuit);
    let chip_b = add_chip(&mut circuit);
    let a_out = add_pin(&mut circuit, PinDir::Out, chip_a, 1);
    let b_in = add_pin(&mut circuit, PinDir::In, chip_b, 1);
    let mut net = Net::new(NetId(Uuid::new_v4()));
    net.add_output(a_out);
    net.add_input(b_in);
    circuit.add_net(net);
    assert!(detect_cycles(&circuit).is_empty());
  }
}
