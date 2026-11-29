use std::{
  collections::{HashMap, HashSet},
  sync::Mutex,
};

use tauri::{AppHandle, Emitter, State};

use crate::{
  protocol::{
    Command, CommandBatch, Event, EventBatch, PinSpec, RejectReason, Scope, PROTOCOL_VERSION,
  },
  sim::{
    components::{
      chip::Chip,
      chip_def::{ChipDefLogic, PinDefLogic},
      circuit::Circuit,
      pin::Pin,
      wire::Wire,
    },
    evaluation::{settle_with_status, ValueChange},
    primitives::{
      chip_kind::ChipKind,
      id::{ChipDefId, ChipInstId, NetId, PinId, WireId},
      pin_kind::PinDir,
      value::LogicValue,
    },
    simulator::{LogicSnapshot, Simulator},
    validation::{validate_directions, validate_net_widths, validate_widths, ValidationError},
  },
  subscription::{SubscriptionManager, SubscriptionSnapshot},
};

pub const EVENT_CHANNEL: &str = "sim://events";
const LOCK_ERROR: &str = "simulation bridge lock poisoned";

pub struct BridgeState {
  pub subscriptions: Mutex<SubscriptionManager>,
  pub simulator: Mutex<Simulator>,
}

impl BridgeState {
  pub fn new() -> Self {
    Self {
      subscriptions: Mutex::new(SubscriptionManager::new()),
      simulator: Mutex::new(Simulator::new()),
    }
  }
}

impl Default for BridgeState {
  fn default() -> Self {
    Self::new()
  }
}

pub fn handle_batch(
  batch: &CommandBatch,
  subscriptions: &mut SubscriptionManager,
  simulator: &mut Simulator,
) -> EventBatch {
  if !batch.is_compatible() {
    let events = vec![Event::Rejected {
      seq: batch.seq_start,
      reason: RejectReason::UnsupportedVersion {
        expected: PROTOCOL_VERSION,
        found: batch.v,
      },
    }];
    return EventBatch::new(batch.batch_id, batch.seq_start, events);
  }

  let commands = coalesce_commands(&batch.cmds);
  let is_history_command = commands
    .iter()
    .any(|(_, command)| matches!(command, Command::Undo | Command::Redo));
  let records_history = !is_history_command
    && commands
      .iter()
      .any(|(_, command)| is_history_mutation(command));
  let before = records_history.then(|| simulator.snapshot());
  let was_running = simulator.running;
  let was_stable = simulator.stable;
  let was_ticks_per_second = simulator.ticks_per_second;

  let mut events = Vec::new();
  let mut applied_mutation = false;

  for (index, command) in &commands {
    let result = apply_command(command, subscriptions, simulator);

    if result.is_ok() && is_history_mutation(command) {
      applied_mutation = true;
    }

    events.extend(
      map_command_result(batch.seq_for(*index), result)
        .into_iter()
        .filter(|event| subscriptions.should_emit(event)),
    );
  }

  if applied_mutation {
    if let Some(before) = before {
      simulator.record_transaction(batch.batch_id, before);
      events.push(history_event(simulator));
    }
  }

  if !simulator.stable {
    simulator.running = false;
  }

  if simulator.running != was_running
    || simulator.stable != was_stable
    || simulator.ticks_per_second != was_ticks_per_second
  {
    events.push(sim_state_event(simulator));
  }

  events.push(Event::Ack);
  EventBatch::new(batch.batch_id, batch.seq_start, coalesce_events(events))
}

fn refresh_root_stability(simulator: &mut Simulator) {
  let defs = simulator.defs.clone();
  let outcome = settle_with_status(
    &mut simulator.circuit,
    &defs,
    &HashMap::new(),
    crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
  );
  simulator.stable = outcome.is_stable();
}

fn sim_state_event(simulator: &Simulator) -> Event {
  Event::SimState {
    running: simulator.running,
    tick: simulator.tick,
    ticks_per_second: simulator.ticks_per_second,
    stable: simulator.stable,
  }
}

fn coalesce_commands(cmds: &[Command]) -> Vec<(usize, Command)> {
  let mut out: Vec<(usize, Command)> = Vec::with_capacity(cmds.len());

  for (index, command) in cmds.iter().enumerate() {
    let merged = out
      .last()
      .and_then(|(_, previous)| merge_command(previous, command));

    if let Some(merged) = merged {
      *out.last_mut().expect("checked above") = (index, merged);
    } else {
      out.push((index, command.clone()));
    }
  }

  out
}

fn merge_command(previous: &Command, next: &Command) -> Option<Command> {
  match (previous, next) {
    (
      Command::SetInput {
        scope: previous_scope,
        pin_id: previous_pin,
        ..
      },
      Command::SetInput {
        scope,
        pin_id,
        value,
      },
    ) if previous_scope == scope && previous_pin == pin_id => Some(Command::SetInput {
      scope: *scope,
      pin_id: *pin_id,
      value: value.clone(),
    }),
    (
      Command::Connect {
        scope: previous_scope,
        wire_id: previous_wire,
        ..
      },
      Command::Connect { scope, wire_id, .. },
    ) if previous_scope == scope && previous_wire == wire_id => Some(next.clone()),
    (Command::Step { ticks: previous }, Command::Step { ticks }) => Some(Command::Step {
      ticks: previous.saturating_add(*ticks),
    }),
    (Command::SetSimSpeed { .. }, Command::SetSimSpeed { ticks_per_second }) => {
      Some(Command::SetSimSpeed {
        ticks_per_second: *ticks_per_second,
      })
    }
    _ => None,
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CoalesceKey {
  Pin(Scope, PinId),
  Net(Scope, NetId),
  Tick,
}

fn coalesce_events(events: Vec<Event>) -> Vec<Event> {
  let mut out = Vec::with_capacity(events.len());
  let mut slots: HashMap<CoalesceKey, usize> = HashMap::new();

  for event in events {
    let key = match &event {
      Event::SetPin { scope, pin_id, .. } => Some(CoalesceKey::Pin(*scope, *pin_id)),
      Event::SetNet { scope, net_id, .. } => Some(CoalesceKey::Net(*scope, *net_id)),
      Event::Tick { .. } => Some(CoalesceKey::Tick),
      _ => None,
    };

    if let Some(key) = key {
      if let Some(&slot) = slots.get(&key) {
        out[slot] = event;
        continue;
      }

      slots.insert(key, out.len());
    }

    out.push(event);
  }

  out
}

fn is_history_mutation(command: &Command) -> bool {
  matches!(
    command,
    Command::AddChip { .. }
      | Command::RemoveChip { .. }
      | Command::Connect { .. }
      | Command::Disconnect { .. }
      | Command::SetInput { .. }
  )
}

fn history_event(simulator: &Simulator) -> Event {
  Event::History {
    can_undo: simulator.can_undo(),
    can_redo: simulator.can_redo(),
  }
}

fn apply_command(
  command: &Command,
  subscriptions: &mut SubscriptionManager,
  simulator: &mut Simulator,
) -> Result<Vec<Event>, RejectReason> {
  let result = match command {
    Command::AddChip {
      scope,
      chip_id,
      kind,
      pins,
    } => add_chip(simulator, *scope, *chip_id, kind.clone(), pins),
    Command::RemoveChip { scope, chip_id } => remove_chip(simulator, *scope, *chip_id),
    Command::Connect {
      scope,
      wire_id,
      from_pin,
      to_pin,
    } => connect(simulator, *scope, *wire_id, *from_pin, *to_pin),
    Command::Disconnect { scope, wire_id } => disconnect(simulator, *scope, *wire_id),
    Command::SetInput {
      scope,
      pin_id,
      value,
    } => set_input(simulator, *scope, *pin_id, value.clone()),
    Command::OpenScope { scope } => open_scope(simulator, subscriptions, *scope),
    Command::CloseScope { scope } => {
      subscriptions.close();
      Ok(vec![Event::ScopeClosed { scope: *scope }])
    }
    Command::SaveChip {
      scope,
      name,
      pin_order,
    } => save_chip(simulator, *scope, name, pin_order),
    Command::SetSimSpeed { ticks_per_second } => set_sim_speed(simulator, *ticks_per_second),
    Command::Step { ticks } => step_simulation(simulator, *ticks),
    Command::Undo => undo_transaction(simulator),
    Command::Redo => redo_transaction(simulator),
  };

  let mut events = result?;

  if let Some(def_id) = mutated_definition(command) {
    events.extend(resync_definition(simulator, def_id));
  }

  Ok(events)
}

fn mutated_definition(command: &Command) -> Option<ChipDefId> {
  let scope = match command {
    Command::AddChip { scope, .. }
    | Command::RemoveChip { scope, .. }
    | Command::Connect { scope, .. }
    | Command::Disconnect { scope, .. }
    | Command::SetInput { scope, .. } => *scope,
    _ => return None,
  };

  match scope {
    Scope::Chip { def_id } => Some(def_id),
    Scope::Root => None,
  }
}

fn resync_definition(simulator: &mut Simulator, def_id: ChipDefId) -> Vec<Event> {
  invalidate_definition_runtimes(simulator, def_id);

  let updated = simulator.defs.get_mut(&def_id).map(|def| {
    let version = def.bump_version();
    (def.name.clone(), version)
  });
  let usage_count = simulator.usage_count(def_id);

  let defs = simulator.defs.clone();
  let mut events = Vec::new();

  if let Some((name, version)) = updated {
    events.push(Event::DefUpdated {
      def_id,
      name,
      version,
      usage_count,
    });
  }

  let outcome = settle_with_status(
    &mut simulator.circuit,
    &defs,
    &HashMap::new(),
    crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
  );
  simulator.stable = outcome.is_stable();
  events.extend(value_change_events(Scope::Root, outcome.changes));

  events
}

fn invalidate_definition_runtimes(simulator: &mut Simulator, edited: ChipDefId) {
  let defs = &simulator.defs;
  let affected: HashSet<ChipDefId> = defs
    .keys()
    .copied()
    .filter(|def_id| {
      *def_id == edited || def_depends_on(defs, *def_id, edited, &mut HashSet::new())
    })
    .collect();

  clear_runtime_caches(&mut simulator.circuit, &affected);
  for def in simulator.defs.values_mut() {
    clear_runtime_caches(&mut def.circuit, &affected);
  }
}

fn clear_runtime_caches(circuit: &mut Circuit, affected: &HashSet<ChipDefId>) {
  for chip in circuit.chips.values_mut() {
    if let ChipKind::Custom(def_id) = &chip.kind {
      if affected.contains(def_id) {
        chip.circuit = None;
        chip.compiled = None;
      }
    }
  }
}

fn ensure_root(scope: Scope, detail: &str) -> Result<(), RejectReason> {
  if matches!(scope, Scope::Root) {
    Ok(())
  } else {
    Err(RejectReason::NotSupported {
      detail: detail.to_string(),
    })
  }
}

fn ensure_scope_exists(simulator: &Simulator, scope: Scope) -> Result<(), RejectReason> {
  match scope {
    Scope::Root => Ok(()),
    Scope::Chip { def_id } => {
      if simulator.defs.contains_key(&def_id) {
        Ok(())
      } else {
        Err(RejectReason::UnknownDef { def_id })
      }
    }
  }
}

fn scope_circuit_mut(
  simulator: &mut Simulator,
  scope: Scope,
) -> Result<&mut Circuit, RejectReason> {
  match scope {
    Scope::Root => Ok(&mut simulator.circuit),
    Scope::Chip { def_id } => Ok(
      &mut simulator
        .defs
        .get_mut(&def_id)
        .ok_or(RejectReason::UnknownDef { def_id })?
        .circuit,
    ),
  }
}

fn def_depends_on(
  defs: &HashMap<ChipDefId, ChipDefLogic>,
  def_id: ChipDefId,
  target: ChipDefId,
  visited: &mut HashSet<ChipDefId>,
) -> bool {
  if def_id == target {
    return true;
  }

  if !visited.insert(def_id) {
    return false;
  }

  let Some(def) = defs.get(&def_id) else {
    return false;
  };

  def.circuit.chips.values().any(|chip| match &chip.kind {
    ChipKind::Custom(dependency) => def_depends_on(defs, *dependency, target, visited),
    _ => false,
  })
}

fn value_change_events(scope: Scope, changes: Vec<ValueChange>) -> Vec<Event> {
  changes
    .into_iter()
    .map(|change| match change {
      ValueChange::Pin { pin_id, value } => Event::SetPin {
        scope,
        pin_id,
        value,
      },
      ValueChange::Net { net_id, value } => Event::SetNet {
        scope,
        net_id,
        value,
      },
    })
    .collect()
}

fn open_scope(
  simulator: &Simulator,
  subscriptions: &mut SubscriptionManager,
  scope: Scope,
) -> Result<Vec<Event>, RejectReason> {
  ensure_scope_exists(simulator, scope)?;
  subscriptions.open(scope);
  Ok(vec![Event::ScopeOpened { scope }])
}

fn add_chip(
  simulator: &mut Simulator,
  scope: Scope,
  chip_id: ChipInstId,
  kind: ChipKind,
  pins: &[PinSpec],
) -> Result<Vec<Event>, RejectReason> {
  let expected_dirs = match kind.pin_dirs() {
    Some(dirs) => dirs,
    None => match &kind {
      ChipKind::Custom(def_id) => {
        if let Scope::Chip {
          def_id: parent_def_id,
        } = scope
        {
          let mut visited = HashSet::new();
          if def_depends_on(&simulator.defs, *def_id, parent_def_id, &mut visited) {
            return Err(RejectReason::DefinitionCycle { def_id: *def_id });
          }
        }

        simulator
          .get_def(*def_id)
          .ok_or(RejectReason::UnknownDef { def_id: *def_id })?
          .pins
          .iter()
          .map(|pin| pin.dir.clone())
          .collect()
      }
      ChipKind::Splitter => {
        if !valid_splitter_pins(pins) {
          return Err(RejectReason::NotSupported {
            detail: "a splitter needs one input and between 2 and 64 outputs".to_string(),
          });
        }
        pins.iter().map(|pin| pin.dir.clone()).collect()
      }
      ChipKind::Merger => {
        if !valid_merger_pins(pins) {
          return Err(RejectReason::NotSupported {
            detail: "a merger needs between 2 and 64 inputs and one output".to_string(),
          });
        }
        pins.iter().map(|pin| pin.dir.clone()).collect()
      }
      _ => {
        return Err(RejectReason::NotSupported {
          detail: "pin layout is not available for this chip".to_string(),
        })
      }
    },
  };

  if pins.len() != expected_dirs.len()
    || pins
      .iter()
      .zip(expected_dirs.iter())
      .any(|(pin, dir)| pin.dir != *dir)
  {
    return Err(RejectReason::NotSupported {
      detail: "pin layout does not match the chip kind".to_string(),
    });
  }

  let (def_name, def_delay) = match &kind {
    ChipKind::Custom(def_id) => simulator
      .get_def(*def_id)
      .map(|def| (Some(def.name.clone()), def.delay_ticks))
      .unwrap_or((None, 0)),
    _ => (None, 0),
  };

  let widths: Vec<u32> = match &kind {
    ChipKind::Custom(def_id) => simulator
      .get_def(*def_id)
      .map(|def| def.pins.iter().map(|pin| pin.width).collect())
      .unwrap_or_default(),
    ChipKind::Splitter => {
      let bus_width = pins
        .iter()
        .filter(|pin| matches!(pin.dir, PinDir::Out | PinDir::InOut))
        .count() as u32;
      pins
        .iter()
        .map(|pin| {
          if matches!(pin.dir, PinDir::In | PinDir::InOut) {
            bus_width
          } else {
            1
          }
        })
        .collect()
    }
    ChipKind::Merger => {
      let bus_width = pins
        .iter()
        .filter(|pin| matches!(pin.dir, PinDir::In | PinDir::InOut))
        .count() as u32;
      pins
        .iter()
        .map(|pin| {
          if matches!(pin.dir, PinDir::Out | PinDir::InOut) {
            bus_width
          } else {
            1
          }
        })
        .collect()
    }
    _ => vec![1; pins.len()],
  };

  let defs = simulator.defs.clone();
  let circuit = scope_circuit_mut(simulator, scope)?;

  if circuit.chips.contains_key(&chip_id) {
    return Err(RejectReason::DuplicateChip { chip_id });
  }

  if pins.iter().any(|pin| circuit.pins.contains_key(&pin.id)) {
    return Err(RejectReason::NotSupported {
      detail: "a pin with this ID already exists".to_string(),
    });
  }

  let mut chip = Chip::new(chip_id, kind.clone());
  chip.name = def_name;
  chip.delay_ticks = def_delay;
  chip.pin_order = pins.iter().map(|pin| pin.id).collect();
  circuit.add_chip(chip);

  let mut pin_ids = Vec::with_capacity(pins.len());
  for (index, pin) in pins.iter().enumerate() {
    let width = widths.get(index).copied().unwrap_or(1);
    let mut logic_pin = Pin::new(pin.id, pin.dir.clone(), chip_id);
    logic_pin.width = width;
    logic_pin.value = if width == 1 {
      LogicValue::Bit(false)
    } else {
      LogicValue::zero(width)
    };
    pin_ids.push(pin.id);
    circuit.add_pin(logic_pin);
  }

  let settle_status = settle_with_status(
    circuit,
    &defs,
    &HashMap::new(),
    crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
  )
  .status;

  let mut events = Vec::with_capacity(1 + pin_ids.len());
  events.push(Event::ChipAdded {
    scope,
    chip_id,
    kind,
  });

  for pin_id in pin_ids {
    let Some(pin) = circuit.pins.get(&pin_id) else {
      continue;
    };

    events.push(Event::SetPin {
      scope,
      pin_id,
      value: pin.value.clone(),
    });
  }

  if matches!(scope, Scope::Root) {
    simulator.stable = settle_status.is_stable();
  }

  Ok(events)
}

fn remove_chip(
  simulator: &mut Simulator,
  scope: Scope,
  chip_id: ChipInstId,
) -> Result<Vec<Event>, RejectReason> {
  let circuit = scope_circuit_mut(simulator, scope)?;

  if !circuit.chips.contains_key(&chip_id) {
    return Err(RejectReason::UnknownChip { chip_id });
  }

  let pin_ids: HashSet<PinId> = circuit
    .pins
    .iter()
    .filter(|(_, pin)| pin.chip == chip_id)
    .map(|(pin_id, _)| *pin_id)
    .collect();

  let wire_ids: Vec<WireId> = circuit
    .wires
    .iter()
    .filter(|(_, wire)| pin_ids.contains(&wire.from_pin) || pin_ids.contains(&wire.to_pin))
    .map(|(wire_id, _)| *wire_id)
    .collect();

  circuit.chips.remove(&chip_id);
  for pin_id in &pin_ids {
    circuit.pins.remove(pin_id);
  }
  for wire_id in &wire_ids {
    circuit.wires.remove(wire_id);
  }
  circuit.rebuild_nets();

  let mut events = vec![Event::ChipRemoved { scope, chip_id }];
  events.extend(
    wire_ids
      .into_iter()
      .map(|wire_id| Event::WireRemoved { scope, wire_id }),
  );

  if matches!(scope, Scope::Root) {
    refresh_root_stability(simulator);
  }

  Ok(events)
}

fn valid_splitter_pins(pins: &[PinSpec]) -> bool {
  let inputs = pins
    .iter()
    .filter(|pin| matches!(pin.dir, PinDir::In))
    .count();
  let outputs = pins
    .iter()
    .filter(|pin| matches!(pin.dir, PinDir::Out))
    .count();

  inputs == 1 && (2..=64).contains(&outputs) && inputs + outputs == pins.len()
}

fn valid_merger_pins(pins: &[PinSpec]) -> bool {
  let inputs = pins
    .iter()
    .filter(|pin| matches!(pin.dir, PinDir::In))
    .count();
  let outputs = pins
    .iter()
    .filter(|pin| matches!(pin.dir, PinDir::Out))
    .count();

  outputs == 1 && (2..=64).contains(&inputs) && inputs + outputs == pins.len()
}

fn connect(
  simulator: &mut Simulator,
  scope: Scope,
  wire_id: WireId,
  from_pin: PinId,
  to_pin: PinId,
) -> Result<Vec<Event>, RejectReason> {
  let defs = simulator.defs.clone();
  let circuit = scope_circuit_mut(simulator, scope)?;

  if circuit.wires.contains_key(&wire_id) {
    return Err(RejectReason::DuplicateWire { wire_id });
  }

  let from = circuit
    .pins
    .get(&from_pin)
    .ok_or(RejectReason::UnknownPin { pin_id: from_pin })?;
  let to = circuit
    .pins
    .get(&to_pin)
    .ok_or(RejectReason::UnknownPin { pin_id: to_pin })?;

  let net_id = NetId(uuid::Uuid::new_v4());

  if !matches!(from.dir, PinDir::Out | PinDir::InOut) {
    return Err(RejectReason::validation(vec![
      ValidationError::DirectionMismatch {
        net: net_id,
        pin: from_pin,
      },
    ]));
  }

  if !matches!(to.dir, PinDir::In | PinDir::InOut) {
    return Err(RejectReason::validation(vec![
      ValidationError::DirectionMismatch {
        net: net_id,
        pin: to_pin,
      },
    ]));
  }

  if from.width != to.width {
    return Err(RejectReason::validation(vec![
      ValidationError::WidthMismatch {
        net: net_id,
        pin: to_pin,
        expected: from.width,
        found: to.width,
      },
    ]));
  }

  circuit.add_wire(Wire::new(wire_id, from_pin, to_pin));
  circuit.rebuild_nets();

  let net_errors = circuit
    .nets
    .values()
    .find(|net| net.members.contains(&from_pin))
    .map(|net| validate_net_widths(circuit, net))
    .unwrap_or_default();

  if !net_errors.is_empty() {
    circuit.wires.remove(&wire_id);
    circuit.rebuild_nets();

    return Err(RejectReason::validation(net_errors));
  }

  let mut events = vec![Event::WireAdded {
    scope,
    wire_id,
    from_pin,
    to_pin,
  }];
  let outcome = settle_with_status(
    circuit,
    &defs,
    &HashMap::new(),
    crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
  );
  let stable = outcome.is_stable();
  events.extend(value_change_events(scope, outcome.changes));

  if matches!(scope, Scope::Root) {
    simulator.stable = stable;
  }

  Ok(events)
}

fn disconnect(
  simulator: &mut Simulator,
  scope: Scope,
  wire_id: WireId,
) -> Result<Vec<Event>, RejectReason> {
  let circuit = scope_circuit_mut(simulator, scope)?;

  if circuit.wires.remove(&wire_id).is_none() {
    return Err(RejectReason::UnknownWire { wire_id });
  }

  circuit.rebuild_nets();

  if matches!(scope, Scope::Root) {
    refresh_root_stability(simulator);
  }

  Ok(vec![Event::WireRemoved { scope, wire_id }])
}

fn set_input(
  simulator: &mut Simulator,
  scope: Scope,
  pin_id: PinId,
  value: LogicValue,
) -> Result<Vec<Event>, RejectReason> {
  let defs = simulator.defs.clone();
  let circuit = scope_circuit_mut(simulator, scope)?;

  let pin = circuit
    .pins
    .get(&pin_id)
    .ok_or(RejectReason::UnknownPin { pin_id })?;

  let chip_id = pin.chip;
  let chip = circuit
    .chips
    .get(&chip_id)
    .ok_or(RejectReason::UnknownChip { chip_id })?;

  if chip.kind != ChipKind::In1 {
    return Err(RejectReason::NotSupported {
      detail: "only input chips can be toggled".to_string(),
    });
  }

  if !matches!(pin.dir, PinDir::Out | PinDir::InOut) {
    return Err(RejectReason::NotSupported {
      detail: "only driver pins can be toggled".to_string(),
    });
  }

  if let Some(found) = value.width() {
    if found != pin.width {
      return Err(RejectReason::validation(vec![
        ValidationError::ValueWidthMismatch {
          pin: pin_id,
          expected: pin.width,
          found,
        },
      ]));
    }
  }

  let mut events = Vec::new();

  if pin.value != value {
    circuit
      .pins
      .get_mut(&pin_id)
      .expect("pin was just checked")
      .value = value.clone();
    events.push(Event::SetPin {
      scope,
      pin_id,
      value: value.clone(),
    });
  }

  let source_values = HashMap::from([(pin_id, value)]);
  let outcome = settle_with_status(
    circuit,
    &defs,
    &source_values,
    crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
  );
  let stable = outcome.is_stable();
  events.extend(value_change_events(scope, outcome.changes));

  if matches!(scope, Scope::Root) {
    simulator.stable = stable;
  }

  Ok(events)
}

fn save_chip(
  simulator: &mut Simulator,
  scope: Scope,
  name: &str,
  pin_order: &[PinId],
) -> Result<Vec<Event>, RejectReason> {
  ensure_root(scope, "chips can only be saved from the root scope for now")?;

  let name = name.trim();

  if name.is_empty() {
    return Err(RejectReason::NotSupported {
      detail: "chip name cannot be empty".to_string(),
    });
  }

  let mut errors = validate_widths(&simulator.circuit);
  errors.extend(validate_directions(&simulator.circuit));

  if !errors.is_empty() {
    return Err(RejectReason::validation(errors));
  }

  let boundary: HashSet<PinId> = simulator
    .circuit
    .pins
    .iter()
    .filter(|(_, pin)| {
      match simulator
        .circuit
        .chips
        .get(&pin.chip)
        .map(|chip| &chip.kind)
      {
        Some(ChipKind::In1) => matches!(pin.dir, PinDir::Out | PinDir::InOut),
        Some(ChipKind::Out1) => matches!(pin.dir, PinDir::In | PinDir::InOut),
        _ => false,
      }
    })
    .map(|(pin_id, _)| *pin_id)
    .collect();

  let mut requested = HashSet::new();

  for pin_id in pin_order {
    if !requested.insert(*pin_id) {
      return Err(RejectReason::NotSupported {
        detail: "chip pin order contains a duplicate".to_string(),
      });
    }

    if !boundary.contains(pin_id) {
      return Err(RejectReason::NotSupported {
        detail: "chip pins must come from the circuit's input and output chips".to_string(),
      });
    }
  }

  if requested.len() != boundary.len() {
    return Err(RejectReason::NotSupported {
      detail: "chip pins must include every input and output chip in the circuit".to_string(),
    });
  }

  let mut pins = Vec::with_capacity(pin_order.len());
  let mut specs = Vec::with_capacity(pin_order.len());

  for pin_id in pin_order {
    let pin = simulator
      .circuit
      .pins
      .get(pin_id)
      .ok_or(RejectReason::UnknownPin { pin_id: *pin_id })?;
    let chip = simulator
      .circuit
      .chips
      .get(&pin.chip)
      .ok_or(RejectReason::UnknownChip { chip_id: pin.chip })?;

    let dir = match &chip.kind {
      ChipKind::In1 => PinDir::In,
      ChipKind::Out1 => PinDir::Out,
      _ => {
        return Err(RejectReason::NotSupported {
          detail: "chip pins must come from input or output chips".to_string(),
        })
      }
    };

    pins.push(PinDefLogic {
      id: *pin_id,
      name: pin.name.clone(),
      dir: dir.clone(),
      width: pin.width,
    });
    specs.push(PinSpec { id: *pin_id, dir });
  }

  let def_id = ChipDefId(uuid::Uuid::new_v4());
  let def = ChipDefLogic {
    id: def_id,
    name: name.to_string(),
    is_primitive: false,
    version: 1,
    delay_ticks: 0,
    pins,
    circuit: simulator.circuit.clone(),
  };
  simulator.add_def(def);

  Ok(vec![Event::DefSaved {
    def_id,
    name: name.to_string(),
    version: 1,
    pins: specs,
  }])
}

fn set_sim_speed(
  simulator: &mut Simulator,
  ticks_per_second: u32,
) -> Result<Vec<Event>, RejectReason> {
  simulator.ticks_per_second = ticks_per_second;
  simulator.running = ticks_per_second > 0;

  Ok(Vec::new())
}

fn step_simulation(simulator: &mut Simulator, ticks: u32) -> Result<Vec<Event>, RejectReason> {
  let mut events = Vec::new();

  for _ in 0..ticks {
    let changes = simulator.advance_tick();
    events.extend(value_change_events(Scope::Root, changes));
    events.push(Event::Tick {
      tick: simulator.tick,
    });

    if !simulator.stable {
      break;
    }
  }

  Ok(events)
}

fn changed_value_events(before: &LogicSnapshot, simulator: &Simulator) -> Vec<Event> {
  let mut events = Vec::new();
  append_changed_scope_values(
    &mut events,
    Scope::Root,
    Some(&before.circuit),
    &simulator.circuit,
  );

  for def in simulator.defs.values() {
    let previous = before.defs.get(&def.id).map(|def| &def.circuit);
    append_changed_scope_values(
      &mut events,
      Scope::Chip { def_id: def.id },
      previous,
      &def.circuit,
    );
  }

  events
}

fn append_changed_scope_values(
  events: &mut Vec<Event>,
  scope: Scope,
  before: Option<&Circuit>,
  after: &Circuit,
) {
  for (pin_id, pin) in &after.pins {
    let changed = before
      .and_then(|circuit| circuit.pins.get(pin_id))
      .is_none_or(|previous| previous.value != pin.value);

    if changed {
      events.push(Event::SetPin {
        scope,
        pin_id: *pin_id,
        value: pin.value.clone(),
      });
    }
  }

  for (net_id, net) in &after.nets {
    let changed = before
      .and_then(|circuit| circuit.nets.get(net_id))
      .is_none_or(|previous| previous.value != net.value);

    if changed {
      events.push(Event::SetNet {
        scope,
        net_id: *net_id,
        value: net.value.clone(),
      });
    }
  }
}

fn undo_transaction(simulator: &mut Simulator) -> Result<Vec<Event>, RejectReason> {
  if !simulator.can_undo() {
    return Err(RejectReason::NotSupported {
      detail: "nothing to undo".to_string(),
    });
  }

  let before = simulator.snapshot();
  let Some(tx_id) = simulator.undo() else {
    return Err(RejectReason::NotSupported {
      detail: "nothing to undo".to_string(),
    });
  };

  let mut events = changed_value_events(&before, simulator);
  events.push(Event::Undone { tx_id });
  events.push(history_event(simulator));
  Ok(events)
}

fn redo_transaction(simulator: &mut Simulator) -> Result<Vec<Event>, RejectReason> {
  if !simulator.can_redo() {
    return Err(RejectReason::NotSupported {
      detail: "nothing to redo".to_string(),
    });
  }

  let before = simulator.snapshot();
  let Some(tx_id) = simulator.redo() else {
    return Err(RejectReason::NotSupported {
      detail: "nothing to redo".to_string(),
    });
  };

  let mut events = changed_value_events(&before, simulator);
  events.push(Event::Redone { tx_id });
  events.push(history_event(simulator));
  Ok(events)
}

fn map_command_result(seq: u64, result: Result<Vec<Event>, RejectReason>) -> Vec<Event> {
  match result {
    Ok(events) => events,
    Err(reason) => vec![Event::Rejected { seq, reason }],
  }
}

#[tauri::command]
pub fn submit_commands(
  app: AppHandle,
  state: State<'_, BridgeState>,
  batch: CommandBatch,
) -> Result<EventBatch, String> {
  let mut subscriptions = state.subscriptions.lock().map_err(|_| LOCK_ERROR)?;
  let mut simulator = state.simulator.lock().map_err(|_| LOCK_ERROR)?;
  let events = handle_batch(&batch, &mut subscriptions, &mut simulator);
  drop(simulator);
  drop(subscriptions);

  app
    .emit(EVENT_CHANNEL, &events)
    .map_err(|e| e.to_string())?;
  Ok(events)
}

#[tauri::command]
pub fn set_visible_scopes(
  state: State<'_, BridgeState>,
  scopes: Vec<Scope>,
) -> Result<SubscriptionSnapshot, String> {
  let mut subscriptions = state.subscriptions.lock().map_err(|_| LOCK_ERROR)?;
  subscriptions.set_visible(scopes);
  Ok(subscriptions.snapshot())
}

#[tauri::command]
pub fn get_subscriptions(state: State<'_, BridgeState>) -> Result<SubscriptionSnapshot, String> {
  let subscriptions = state.subscriptions.lock().map_err(|_| LOCK_ERROR)?;
  Ok(subscriptions.snapshot())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    protocol::Command,
    sim::{
      evaluation::settle,
      primitives::id::{ChipDefId, ChipInstId},
    },
  };
  use uuid::Uuid;

  fn empty_batch(v: u32) -> CommandBatch {
    CommandBatch {
      v,
      batch_id: 9,
      seq_start: 4,
      cmds: Vec::new(),
    }
  }

  fn chip_scope() -> Scope {
    Scope::Chip {
      def_id: ChipDefId(Uuid::new_v4()),
    }
  }

  fn pin_specs(kind: &ChipKind) -> Vec<PinSpec> {
    kind
      .pin_dirs()
      .unwrap()
      .into_iter()
      .map(|dir| PinSpec {
        id: PinId(Uuid::new_v4()),
        dir,
      })
      .collect()
  }

  fn add_chip_command(chip_id: ChipInstId, kind: ChipKind) -> Command {
    Command::AddChip {
      scope: Scope::Root,
      chip_id,
      kind: kind.clone(),
      pins: pin_specs(&kind),
    }
  }

  fn setup_chip(simulator: &mut Simulator, kind: ChipKind) -> Vec<PinId> {
    let chip_id = ChipInstId(Uuid::new_v4());
    let specs = pin_specs(&kind);
    add_chip(simulator, Scope::Root, chip_id, kind, &specs).unwrap();
    specs.into_iter().map(|pin| pin.id).collect()
  }

  fn splitter_specs(outputs: usize) -> Vec<PinSpec> {
    let mut pins = vec![PinSpec {
      id: PinId(Uuid::new_v4()),
      dir: PinDir::In,
    }];
    pins.extend((0..outputs).map(|_| PinSpec {
      id: PinId(Uuid::new_v4()),
      dir: PinDir::Out,
    }));
    pins
  }

  fn merger_specs(inputs: usize) -> Vec<PinSpec> {
    let mut pins: Vec<PinSpec> = (0..inputs)
      .map(|_| PinSpec {
        id: PinId(Uuid::new_v4()),
        dir: PinDir::In,
      })
      .collect();
    pins.push(PinSpec {
      id: PinId(Uuid::new_v4()),
      dir: PinDir::Out,
    });
    pins
  }

  #[test]
  fn splitter_assigns_widths_and_routes_bits() {
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let specs = splitter_specs(4);
    add_chip(
      &mut simulator,
      Scope::Root,
      chip_id,
      ChipKind::Splitter,
      &specs,
    )
    .unwrap();

    assert_eq!(simulator.circuit.pins[&specs[0].id].width, 4);
    for spec in &specs[1..] {
      assert_eq!(simulator.circuit.pins[&spec.id].width, 1);
    }

    simulator.circuit.pins.get_mut(&specs[0].id).unwrap().value =
      LogicValue::Bus(vec![true, false, true, false]);

    let defs = simulator.defs.clone();
    settle(
      &mut simulator.circuit,
      &defs,
      &HashMap::new(),
      crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
    );

    assert_eq!(
      simulator.circuit.pins[&specs[1].id].value,
      LogicValue::Bit(true)
    );
    assert_eq!(
      simulator.circuit.pins[&specs[2].id].value,
      LogicValue::Bit(false)
    );
    assert_eq!(
      simulator.circuit.pins[&specs[3].id].value,
      LogicValue::Bit(true)
    );
    assert_eq!(
      simulator.circuit.pins[&specs[4].id].value,
      LogicValue::Bit(false)
    );
  }

  #[test]
  fn merger_assigns_widths_and_combines_bits() {
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let specs = merger_specs(4);
    add_chip(
      &mut simulator,
      Scope::Root,
      chip_id,
      ChipKind::Merger,
      &specs,
    )
    .unwrap();

    for spec in &specs[..4] {
      assert_eq!(simulator.circuit.pins[&spec.id].width, 1);
    }
    assert_eq!(simulator.circuit.pins[&specs[4].id].width, 4);

    for (spec, bit) in specs[..4].iter().zip([true, false, true, false]) {
      simulator.circuit.pins.get_mut(&spec.id).unwrap().value = LogicValue::Bit(bit);
    }

    let defs = simulator.defs.clone();
    settle(
      &mut simulator.circuit,
      &defs,
      &HashMap::new(),
      crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
    );

    assert_eq!(
      simulator.circuit.pins[&specs[4].id].value,
      LogicValue::Bus(vec![true, false, true, false])
    );
  }

  #[test]
  fn splitter_without_outputs_is_rejected() {
    let mut simulator = Simulator::new();
    let specs = vec![PinSpec {
      id: PinId(Uuid::new_v4()),
      dir: PinDir::In,
    }];
    let result = add_chip(
      &mut simulator,
      Scope::Root,
      ChipInstId(Uuid::new_v4()),
      ChipKind::Splitter,
      &specs,
    );

    assert!(matches!(result, Err(RejectReason::NotSupported { .. })));
  }

  #[test]
  fn compatible_batch_is_acknowledged() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let batch = empty_batch(PROTOCOL_VERSION);
    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);
    assert_eq!(events.events, vec![Event::Ack]);
    assert_eq!(events.batch_id, batch.batch_id);
    assert_eq!(events.seq_start, batch.seq_start);
  }

  #[test]
  fn incompatible_batch_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let batch = empty_batch(PROTOCOL_VERSION + 1);
    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);
    assert_eq!(
      events.events,
      vec![Event::Rejected {
        seq: batch.seq_start,
        reason: RejectReason::UnsupportedVersion {
          expected: PROTOCOL_VERSION,
          found: PROTOCOL_VERSION + 1,
        },
      }]
    );
  }

  #[test]
  fn add_chip_command_adds_chip_and_emits_event() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let pins = pin_specs(&ChipKind::Nand);
    let pin_count = pins.len();
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Root,
        chip_id,
        kind: ChipKind::Nand,
        pins: pins.clone(),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::ChipAdded {
          scope: Scope::Root,
          chip_id,
          kind: ChipKind::Nand,
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: pins[0].id,
          value: LogicValue::Bit(false),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: pins[1].id,
          value: LogicValue::Bit(false),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: pins[2].id,
          value: LogicValue::Bit(true),
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert_eq!(simulator.circuit.chips[&chip_id].kind, ChipKind::Nand);
    assert_eq!(simulator.circuit.pins.len(), pin_count);
  }

  fn custom_def(name: &str, dirs: &[PinDir]) -> ChipDefLogic {
    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: name.to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 1,
      pins: dirs
        .iter()
        .map(|dir| PinDefLogic {
          id: PinId(Uuid::new_v4()),
          name: None,
          dir: dir.clone(),
          width: 1,
        })
        .collect(),
      circuit: crate::sim::components::circuit::Circuit::new(),
    }
  }

  fn custom_pin_specs(dirs: &[PinDir]) -> Vec<PinSpec> {
    dirs
      .iter()
      .map(|dir| PinSpec {
        id: PinId(Uuid::new_v4()),
        dir: dir.clone(),
      })
      .collect()
  }

  #[test]
  fn add_custom_chip_uses_definition_pins() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let dirs = [PinDir::In, PinDir::Out];
    let def = custom_def("Latch", &dirs);
    let def_id = def.id;
    simulator.add_def(def);

    let chip_id = ChipInstId(Uuid::new_v4());
    let pins = custom_pin_specs(&dirs);
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Root,
        chip_id,
        kind: ChipKind::Custom(def_id),
        pins: pins.clone(),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::ChipAdded {
          scope: Scope::Root,
          chip_id,
          kind: ChipKind::Custom(def_id),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: pins[0].id,
          value: LogicValue::Bit(false),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: pins[1].id,
          value: LogicValue::Bit(false),
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    let chip = &simulator.circuit.chips[&chip_id];
    assert_eq!(chip.name.as_deref(), Some("Latch"));
    assert_eq!(chip.delay_ticks, 1);
    assert_eq!(simulator.circuit.pins.len(), dirs.len());
  }

  #[test]
  fn add_custom_chip_with_unknown_definition_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def_id = ChipDefId(Uuid::new_v4());
    let dirs = [PinDir::In, PinDir::Out];
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Root,
        chip_id: ChipInstId(Uuid::new_v4()),
        kind: ChipKind::Custom(def_id),
        pins: custom_pin_specs(&dirs),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::Rejected {
          seq: 0,
          reason: RejectReason::UnknownDef { def_id },
        },
        Event::Ack,
      ]
    );
  }

  #[test]
  fn add_custom_chip_with_mismatched_pins_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def = custom_def("Latch", &[PinDir::In, PinDir::Out]);
    let def_id = def.id;
    simulator.add_def(def);
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Root,
        chip_id: ChipInstId(Uuid::new_v4()),
        kind: ChipKind::Custom(def_id),
        pins: custom_pin_specs(&[PinDir::Out, PinDir::In]),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::NotSupported { .. },
        ..
      })
    ));
  }

  #[test]
  fn duplicate_chip_command_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let command = add_chip_command(chip_id, ChipKind::And);

    handle_batch(
      &CommandBatch::new(1, 0, vec![command.clone()]),
      &mut subscriptions,
      &mut simulator,
    );
    let events = handle_batch(
      &CommandBatch::new(2, 1, vec![command]),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::Rejected {
          seq: 1,
          reason: RejectReason::DuplicateChip { chip_id },
        },
        Event::Ack,
      ]
    );
  }

  #[test]
  fn add_chip_to_unknown_chip_scope_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def_id = ChipDefId(Uuid::new_v4());
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Chip { def_id },
        chip_id: ChipInstId(Uuid::new_v4()),
        kind: ChipKind::Or,
        pins: pin_specs(&ChipKind::Or),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::Rejected {
          seq: 0,
          reason: RejectReason::UnknownDef { def_id },
        },
        Event::Ack,
      ]
    );
  }

  #[test]
  fn connect_wire_between_output_and_input() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let wire_id = WireId(Uuid::new_v4());
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::Connect {
        scope: Scope::Root,
        wire_id,
        from_pin: source_pins[1],
        to_pin: sink_pins[0],
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    let net_id = *simulator
      .circuit
      .nets
      .iter()
      .find(|(_, net)| net.output_pins.contains(&source_pins[1]))
      .map(|(net_id, _)| net_id)
      .unwrap();

    assert_eq!(
      events.events,
      vec![
        Event::WireAdded {
          scope: Scope::Root,
          wire_id,
          from_pin: source_pins[1],
          to_pin: sink_pins[0],
        },
        Event::SetNet {
          scope: Scope::Root,
          net_id,
          value: LogicValue::Bit(true),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: sink_pins[0],
          value: LogicValue::Bit(true),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: sink_pins[1],
          value: LogicValue::Bit(false),
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert!(simulator.circuit.wires.contains_key(&wire_id));
    assert!(simulator.circuit.nets.values().any(|net| {
      net.output_pins.contains(&source_pins[1]) && net.input_pins.contains(&sink_pins[0])
    }));
  }

  #[test]
  fn connect_rejects_input_to_output_direction() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::Connect {
        scope: Scope::Root,
        wire_id: WireId(Uuid::new_v4()),
        from_pin: source_pins[0],
        to_pin: sink_pins[1],
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::Validation { .. },
        ..
      })
    ));
    assert!(simulator.circuit.wires.is_empty());
  }

  #[test]
  fn connect_rejects_width_mismatch() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    simulator.circuit.pins.get_mut(&sink_pins[0]).unwrap().width = 4;
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::Connect {
        scope: Scope::Root,
        wire_id: WireId(Uuid::new_v4()),
        from_pin: source_pins[1],
        to_pin: sink_pins[0],
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::Validation { errors },
        ..
      }) if matches!(errors.as_slice(), [ValidationError::WidthMismatch { .. }])
    ));
    assert!(simulator.circuit.wires.is_empty());
  }

  #[test]
  fn connect_rejects_width_mismatch_across_merged_nets() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let first_source = setup_chip(&mut simulator, ChipKind::Not);
    let first_sink = setup_chip(&mut simulator, ChipKind::Not);
    let second_source = setup_chip(&mut simulator, ChipKind::Not);
    let second_sink = setup_chip(&mut simulator, ChipKind::Not);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: first_source[1],
            to_pin: first_sink[0],
          },
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: second_source[1],
            to_pin: second_sink[0],
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    simulator
      .circuit
      .pins
      .get_mut(&first_sink[0])
      .unwrap()
      .width = 4;
    simulator
      .circuit
      .pins
      .get_mut(&second_source[1])
      .unwrap()
      .width = 4;

    let events = handle_batch(
      &CommandBatch::new(
        2,
        2,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id: WireId(Uuid::new_v4()),
          from_pin: first_source[1],
          to_pin: second_sink[0],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::Validation { errors },
        ..
      }) if errors
        .iter()
        .any(|error| matches!(error, ValidationError::WidthMismatch { .. }))
    ));
    assert_eq!(simulator.circuit.wires.len(), 2);
  }

  #[test]
  fn remove_chip_removes_pins_and_attached_wires() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let wire_id = WireId(Uuid::new_v4());
    let source_chip = simulator.circuit.pins[&source_pins[0]].chip;
    let sink_chip = simulator.circuit.pins[&sink_pins[0]].chip;

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id,
          from_pin: source_pins[1],
          to_pin: sink_pins[0],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let events = handle_batch(
      &CommandBatch::new(
        2,
        1,
        vec![Command::RemoveChip {
          scope: Scope::Root,
          chip_id: source_chip,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::ChipRemoved {
          scope: Scope::Root,
          chip_id: source_chip,
        },
        Event::WireRemoved {
          scope: Scope::Root,
          wire_id,
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert!(!simulator.circuit.chips.contains_key(&source_chip));
    assert!(simulator.circuit.chips.contains_key(&sink_chip));
    assert!(simulator
      .circuit
      .pins
      .values()
      .all(|pin| pin.chip == sink_chip));
    assert!(simulator.circuit.wires.is_empty());
  }

  #[test]
  fn remove_unknown_chip_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::RemoveChip {
          scope: Scope::Root,
          chip_id,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::Rejected {
          seq: 0,
          reason: RejectReason::UnknownChip { chip_id },
        },
        Event::Ack,
      ]
    );
  }

  #[test]
  fn disconnect_removes_wire_and_updates_nets() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let wire_id = WireId(Uuid::new_v4());

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id,
          from_pin: source_pins[1],
          to_pin: sink_pins[0],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );
    let events = handle_batch(
      &CommandBatch::new(
        2,
        1,
        vec![Command::Disconnect {
          scope: Scope::Root,
          wire_id,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::WireRemoved {
          scope: Scope::Root,
          wire_id,
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert!(simulator.circuit.wires.is_empty());
    assert!(simulator.circuit.nets.is_empty());
  }

  #[test]
  fn set_input_updates_pin_and_connected_net() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::In1);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let wire_id = WireId(Uuid::new_v4());

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id,
          from_pin: source_pins[0],
          to_pin: sink_pins[0],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let net_id = *simulator.circuit.nets.keys().next().unwrap();
    let events = handle_batch(
      &CommandBatch::new(
        2,
        1,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: source_pins[0],
          value: LogicValue::Bit(true),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::SetPin {
          scope: Scope::Root,
          pin_id: source_pins[0],
          value: LogicValue::Bit(true),
        },
        Event::SetNet {
          scope: Scope::Root,
          net_id,
          value: LogicValue::Bit(true),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: sink_pins[0],
          value: LogicValue::Bit(true),
        },
        Event::SetPin {
          scope: Scope::Root,
          pin_id: sink_pins[1],
          value: LogicValue::Bit(false),
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert_eq!(
      simulator.circuit.pins[&source_pins[0]].value,
      LogicValue::Bit(true)
    );
    assert_eq!(
      simulator.circuit.pins[&sink_pins[0]].value,
      LogicValue::Bit(true)
    );
    assert_eq!(
      simulator.circuit.pins[&sink_pins[1]].value,
      LogicValue::Bit(false)
    );
  }

  #[test]
  fn set_input_rejects_non_input_chips() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let not_pins = setup_chip(&mut simulator, ChipKind::Not);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: not_pins[1],
          value: LogicValue::Bit(true),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::NotSupported { .. },
        ..
      })
    ));
    assert_eq!(
      simulator.circuit.pins[&not_pins[1]].value,
      LogicValue::Bit(true)
    );
  }

  #[test]
  fn set_input_rejects_value_width_mismatch() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: input_pins[0],
          value: LogicValue::Bus(vec![true, false]),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::Validation { errors },
        ..
      }) if matches!(
        errors.as_slice(),
        [ValidationError::ValueWidthMismatch {
          expected: 1,
          found: 2,
          ..
        }]
      )
    ));
    assert_eq!(
      simulator.circuit.pins[&input_pins[0]].value,
      LogicValue::Bit(false)
    );
  }

  #[test]
  fn multiple_wires_share_a_net_and_split_on_disconnect() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_a_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_b_pins = setup_chip(&mut simulator, ChipKind::Not);
    let first_wire = WireId(Uuid::new_v4());
    let second_wire = WireId(Uuid::new_v4());

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::Connect {
            scope: Scope::Root,
            wire_id: first_wire,
            from_pin: source_pins[1],
            to_pin: sink_a_pins[0],
          },
          Command::Connect {
            scope: Scope::Root,
            wire_id: second_wire,
            from_pin: source_pins[1],
            to_pin: sink_b_pins[0],
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(simulator.circuit.nets.len(), 1);
    assert!(simulator
      .circuit
      .nets
      .values()
      .any(|net| net.input_pins.len() == 2));

    handle_batch(
      &CommandBatch::new(
        2,
        2,
        vec![Command::Disconnect {
          scope: Scope::Root,
          wire_id: first_wire,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(simulator.circuit.nets.len(), 1);
    assert!(simulator
      .circuit
      .nets
      .values()
      .any(|net| net.input_pins.len() == 1));

    handle_batch(
      &CommandBatch::new(
        3,
        3,
        vec![Command::Disconnect {
          scope: Scope::Root,
          wire_id: second_wire,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(simulator.circuit.nets.is_empty());
  }

  #[test]
  fn open_scope_command_updates_subscriptions() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def = custom_def("Chip", &[]);
    let scope = Scope::Chip { def_id: def.id };
    simulator.add_def(def);
    let batch = CommandBatch::new(1, 0, vec![Command::OpenScope { scope }]);

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![Event::ScopeOpened { scope }, Event::Ack]
    );
    assert_eq!(subscriptions.open_scope(), Some(scope));
    assert!(subscriptions.is_subscribed(scope));
  }

  #[test]
  fn open_unknown_scope_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def_id = ChipDefId(Uuid::new_v4());
    let scope = Scope::Chip { def_id };
    let batch = CommandBatch::new(1, 0, vec![Command::OpenScope { scope }]);

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::Rejected {
          seq: 0,
          reason: RejectReason::UnknownDef { def_id },
        },
        Event::Ack,
      ]
    );
    assert_eq!(subscriptions.open_scope(), Some(Scope::Root));
  }

  #[test]
  fn add_chip_inside_chip_scope_updates_definition_circuit() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let def = custom_def("Parent", &[]);
    let def_id = def.id;
    simulator.add_def(def);

    let scope = Scope::Chip { def_id };
    subscriptions.open(scope);
    let chip_id = ChipInstId(Uuid::new_v4());
    let pins = pin_specs(&ChipKind::Nand);
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope,
        chip_id,
        kind: ChipKind::Nand,
        pins: pins.clone(),
      }],
    );

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![
        Event::ChipAdded {
          scope,
          chip_id,
          kind: ChipKind::Nand,
        },
        Event::SetPin {
          scope,
          pin_id: pins[0].id,
          value: LogicValue::Bit(false),
        },
        Event::SetPin {
          scope,
          pin_id: pins[1].id,
          value: LogicValue::Bit(false),
        },
        Event::SetPin {
          scope,
          pin_id: pins[2].id,
          value: LogicValue::Bit(true),
        },
        Event::DefUpdated {
          def_id,
          name: "Parent".to_string(),
          version: 2,
          usage_count: 0,
        },
        Event::History {
          can_undo: true,
          can_redo: false,
        },
        Event::Ack,
      ]
    );
    assert!(simulator.circuit.chips.is_empty());
    assert!(simulator.defs[&def_id].circuit.chips.contains_key(&chip_id));
  }

  #[test]
  fn close_scope_command_clears_open_scope() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let scope = chip_scope();
    subscriptions.open(scope);
    let batch = CommandBatch::new(1, 0, vec![Command::CloseScope { scope }]);

    let events = handle_batch(&batch, &mut subscriptions, &mut simulator);

    assert_eq!(
      events.events,
      vec![Event::ScopeClosed { scope }, Event::Ack]
    );
    assert_eq!(subscriptions.open_scope(), None);
  }

  #[test]
  fn command_error_maps_to_rejected_event_with_sequence() {
    let reason = RejectReason::UnknownChip {
      chip_id: ChipInstId(Uuid::new_v4()),
    };

    let events = map_command_result(12, Err(reason.clone()));

    assert_eq!(events, vec![Event::Rejected { seq: 12, reason }]);
  }

  #[test]
  fn successful_command_events_pass_through_without_per_command_ack() {
    let events = map_command_result(5, Ok(vec![Event::Tick { tick: 1 }]));
    assert_eq!(events, vec![Event::Tick { tick: 1 }]);
  }

  #[test]
  fn save_chip_creates_definition_with_flipped_boundary_pins() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let gate_pins = setup_chip(&mut simulator, ChipKind::Not);
    let output_pins = setup_chip(&mut simulator, ChipKind::Out1);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: input_pins[0],
            to_pin: gate_pins[0],
          },
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: gate_pins[1],
            to_pin: output_pins[0],
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let events = handle_batch(
      &CommandBatch::new(
        2,
        2,
        vec![Command::SaveChip {
          scope: Scope::Root,
          name: " inverter ".to_string(),
          pin_order: vec![input_pins[0], output_pins[0]],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let saved = events
      .events
      .iter()
      .find_map(|event| match event {
        Event::DefSaved {
          def_id,
          name,
          version,
          pins,
        } => Some((*def_id, name.clone(), *version, pins.clone())),
        _ => None,
      })
      .expect("expected a definition saved event");

    assert_eq!(saved.1, "inverter");
    assert_eq!(saved.2, 1);
    assert_eq!(
      saved.3,
      vec![
        PinSpec {
          id: input_pins[0],
          dir: PinDir::In,
        },
        PinSpec {
          id: output_pins[0],
          dir: PinDir::Out,
        },
      ]
    );

    let def = simulator.get_def(saved.0).expect("definition was stored");
    assert_eq!(def.version, 1);
    assert_eq!(def.name, "inverter");
    assert!(!def.is_primitive);
    assert_eq!(def.pins.len(), 2);
    assert_eq!(def.pins[0].dir, PinDir::In);
    assert_eq!(def.pins[1].dir, PinDir::Out);
    assert_eq!(def.circuit.chips.len(), 3);
    assert_eq!(def.circuit.wires.len(), 2);
  }

  #[test]
  fn save_chip_rejects_missing_boundary_pins() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    setup_chip(&mut simulator, ChipKind::Out1);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SaveChip {
          scope: Scope::Root,
          name: "incomplete".to_string(),
          pin_order: vec![input_pins[0]],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::NotSupported { .. },
        ..
      })
    ));
    assert!(simulator.defs.is_empty());
  }

  #[test]
  fn save_chip_rejects_invalid_widths() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let gate_pins = setup_chip(&mut simulator, ChipKind::Not);
    let output_pins = setup_chip(&mut simulator, ChipKind::Out1);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id: WireId(Uuid::new_v4()),
          from_pin: input_pins[0],
          to_pin: gate_pins[0],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );
    simulator.circuit.pins.get_mut(&gate_pins[0]).unwrap().width = 4;

    let events = handle_batch(
      &CommandBatch::new(
        2,
        1,
        vec![Command::SaveChip {
          scope: Scope::Root,
          name: "bad width".to_string(),
          pin_order: vec![input_pins[0], output_pins[0]],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::Validation { .. },
        ..
      })
    ));
    assert!(simulator.defs.is_empty());
  }

  #[test]
  fn save_chip_rejects_empty_name() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let output_pins = setup_chip(&mut simulator, ChipKind::Out1);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SaveChip {
          scope: Scope::Root,
          name: "   ".to_string(),
          pin_order: vec![input_pins[0], output_pins[0]],
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::NotSupported { .. },
        ..
      })
    ));
    assert!(simulator.defs.is_empty());
  }

  fn wire(circuit: &mut Circuit, from: PinId, to: PinId) {
    circuit.add_wire(Wire::new(WireId(Uuid::new_v4()), from, to));
  }

  fn boundary_chip(circuit: &mut Circuit, kind: ChipKind, dir: PinDir) -> PinId {
    let chip_id = ChipInstId(Uuid::new_v4());
    circuit.add_chip(Chip::new(chip_id, kind));
    let pin_id = PinId(Uuid::new_v4());
    let mut pin = Pin::new(pin_id, dir, chip_id);
    pin.value = LogicValue::Bit(false);
    circuit.add_pin(pin);
    pin_id
  }

  fn inverter_def() -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let input_pin = boundary_chip(&mut circuit, ChipKind::In1, PinDir::Out);

    let not_chip = ChipInstId(Uuid::new_v4());
    circuit.add_chip(Chip::new(not_chip, ChipKind::Not));
    let not_in = PinId(Uuid::new_v4());
    let not_out = PinId(Uuid::new_v4());
    circuit.add_pin(Pin::new(not_in, PinDir::In, not_chip));
    circuit.add_pin(Pin::new(not_out, PinDir::Out, not_chip));

    let output_pin = boundary_chip(&mut circuit, ChipKind::Out1, PinDir::In);

    wire(&mut circuit, input_pin, not_in);
    wire(&mut circuit, not_out, output_pin);
    circuit.rebuild_nets();

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: "inverter".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: vec![
        PinDefLogic {
          id: input_pin,
          name: None,
          dir: PinDir::In,
          width: 1,
        },
        PinDefLogic {
          id: output_pin,
          name: None,
          dir: PinDir::Out,
          width: 1,
        },
      ],
      circuit,
    }
  }

  fn wrapper_def(inner_def_id: ChipDefId) -> ChipDefLogic {
    let mut circuit = Circuit::new();
    let input_pin = boundary_chip(&mut circuit, ChipKind::In1, PinDir::Out);

    let inner_chip = ChipInstId(Uuid::new_v4());
    let inner_in = PinId(Uuid::new_v4());
    let inner_out = PinId(Uuid::new_v4());
    let mut chip = Chip::new(inner_chip, ChipKind::Custom(inner_def_id));
    chip.pin_order = vec![inner_in, inner_out];
    circuit.add_chip(chip);
    circuit.add_pin(Pin::new(inner_in, PinDir::In, inner_chip));
    circuit.add_pin(Pin::new(inner_out, PinDir::Out, inner_chip));

    let output_pin = boundary_chip(&mut circuit, ChipKind::Out1, PinDir::In);

    wire(&mut circuit, input_pin, inner_in);
    wire(&mut circuit, inner_out, output_pin);
    circuit.rebuild_nets();

    ChipDefLogic {
      id: ChipDefId(Uuid::new_v4()),
      name: "double inverter".to_string(),
      is_primitive: false,
      version: 1,
      delay_ticks: 0,
      pins: vec![
        PinDefLogic {
          id: input_pin,
          name: None,
          dir: PinDir::In,
          width: 1,
        },
        PinDefLogic {
          id: output_pin,
          name: None,
          dir: PinDir::Out,
          width: 1,
        },
      ],
      circuit,
    }
  }

  fn place_custom(simulator: &mut Simulator, def_id: ChipDefId, dirs: &[PinDir]) -> Vec<PinId> {
    let chip_id = ChipInstId(Uuid::new_v4());
    let pins = custom_pin_specs(dirs);
    add_chip(
      simulator,
      Scope::Root,
      chip_id,
      ChipKind::Custom(def_id),
      &pins,
    )
    .expect("custom chip should be accepted");
    pins.into_iter().map(|pin| pin.id).collect()
  }

  #[test]
  fn nested_custom_chips_evaluate_recursively() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let inverter = inverter_def();
    let inverter_id = inverter.id;
    simulator.add_def(inverter);

    let wrapper = wrapper_def(inverter_id);
    let wrapper_id = wrapper.id;
    simulator.add_def(wrapper);

    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let output_pins = setup_chip(&mut simulator, ChipKind::Out1);
    let custom_pins = place_custom(&mut simulator, wrapper_id, &[PinDir::In, PinDir::Out]);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: input_pins[0],
            to_pin: custom_pins[0],
          },
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: custom_pins[1],
            to_pin: output_pins[0],
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    handle_batch(
      &CommandBatch::new(
        2,
        2,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: input_pins[0],
          value: LogicValue::Bit(true),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      simulator.circuit.pins[&output_pins[0]].value,
      LogicValue::Bit(false)
    );

    handle_batch(
      &CommandBatch::new(
        3,
        3,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: input_pins[0],
          value: LogicValue::Bit(false),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      simulator.circuit.pins[&output_pins[0]].value,
      LogicValue::Bit(true)
    );
  }

  #[test]
  fn adding_a_chip_inside_itself_is_rejected() {
    let mut simulator = Simulator::new();
    let def = custom_def("Self", &[PinDir::In, PinDir::Out]);
    let def_id = def.id;
    simulator.add_def(def);

    let result = add_chip(
      &mut simulator,
      Scope::Chip { def_id },
      ChipInstId(Uuid::new_v4()),
      ChipKind::Custom(def_id),
      &custom_pin_specs(&[PinDir::In, PinDir::Out]),
    );

    assert!(matches!(
      result,
      Err(RejectReason::DefinitionCycle { def_id: cycle }) if cycle == def_id
    ));
  }

  #[test]
  fn adding_a_chip_that_indirectly_contains_it_is_rejected() {
    let mut simulator = Simulator::new();
    let def_b = custom_def("B", &[]);
    let def_b_id = def_b.id;
    simulator.add_def(def_b);

    let mut def_a = custom_def("A", &[]);
    def_a.circuit.add_chip(Chip::new(
      ChipInstId(Uuid::new_v4()),
      ChipKind::Custom(def_b_id),
    ));
    let def_a_id = def_a.id;
    simulator.add_def(def_a);

    let result = add_chip(
      &mut simulator,
      Scope::Chip { def_id: def_b_id },
      ChipInstId(Uuid::new_v4()),
      ChipKind::Custom(def_a_id),
      &[],
    );

    assert!(matches!(
      result,
      Err(RejectReason::DefinitionCycle { def_id: cycle }) if cycle == def_a_id
    ));
  }

  #[test]
  fn editing_a_definition_propagates_to_existing_instances() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let inverter = inverter_def();
    let def_id = inverter.id;
    let def_output_pin = inverter.pins[1].id;
    simulator.add_def(inverter);

    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let output_pins = setup_chip(&mut simulator, ChipKind::Out1);
    let custom_pins = place_custom(&mut simulator, def_id, &[PinDir::In, PinDir::Out]);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: input_pins[0],
            to_pin: custom_pins[0],
          },
          Command::Connect {
            scope: Scope::Root,
            wire_id: WireId(Uuid::new_v4()),
            from_pin: custom_pins[1],
            to_pin: output_pins[0],
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    handle_batch(
      &CommandBatch::new(
        2,
        2,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: input_pins[0],
          value: LogicValue::Bit(false),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      simulator.circuit.pins[&output_pins[0]].value,
      LogicValue::Bit(true)
    );

    let wire_id = simulator.defs[&def_id]
      .circuit
      .wires
      .iter()
      .find(|(_, wire)| wire.to_pin == def_output_pin)
      .map(|(id, _)| *id)
      .expect("definition output wire exists");

    handle_batch(
      &CommandBatch::new(
        3,
        3,
        vec![Command::Disconnect {
          scope: Scope::Chip { def_id },
          wire_id,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      simulator.circuit.pins[&output_pins[0]].value,
      LogicValue::Bit(false)
    );
  }

  #[test]
  fn editing_a_definition_bumps_version_and_reports_usage() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let inverter = inverter_def();
    let def_id = inverter.id;
    simulator.add_def(inverter);

    place_custom(&mut simulator, def_id, &[PinDir::In, PinDir::Out]);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::AddChip {
          scope: Scope::Chip { def_id },
          chip_id: ChipInstId(Uuid::new_v4()),
          kind: ChipKind::Nand,
          pins: pin_specs(&ChipKind::Nand),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(events.events.iter().any(|event| matches!(
      event,
      Event::DefUpdated {
        def_id: updated,
        name,
        version: 2,
        usage_count: 1,
      } if *updated == def_id && name == "inverter"
    )));
    assert_eq!(simulator.defs[&def_id].version, 2);
  }

  #[test]
  fn definition_usages_count_instances_across_scopes() {
    let mut simulator = Simulator::new();

    let inner = custom_def("Inner", &[]);
    let inner_id = inner.id;
    simulator.add_def(inner);

    let mut outer = custom_def("Outer", &[]);
    let outer_id = outer.id;
    for _ in 0..2 {
      outer.circuit.add_chip(Chip::new(
        ChipInstId(Uuid::new_v4()),
        ChipKind::Custom(inner_id),
      ));
    }
    simulator.add_def(outer);

    add_chip(
      &mut simulator,
      Scope::Root,
      ChipInstId(Uuid::new_v4()),
      ChipKind::Custom(inner_id),
      &[],
    )
    .unwrap();
    add_chip(
      &mut simulator,
      Scope::Root,
      ChipInstId(Uuid::new_v4()),
      ChipKind::Custom(outer_id),
      &[],
    )
    .unwrap();

    assert_eq!(simulator.usage_count(inner_id), 3);
    assert_eq!(simulator.usage_count(outer_id), 1);

    let usages = simulator.def_usages();
    assert_eq!(usages.get(&inner_id), Some(&3));
    assert_eq!(usages.get(&outer_id), Some(&1));
  }

  #[test]
  fn step_command_toggles_clock_and_emits_tick() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let specs = pin_specs(&ChipKind::Clock);
    let chip_id = ChipInstId(Uuid::new_v4());
    add_chip(
      &mut simulator,
      Scope::Root,
      chip_id,
      ChipKind::Clock,
      &specs,
    )
    .unwrap();

    let events = handle_batch(
      &CommandBatch::new(1, 0, vec![Command::Step { ticks: 1 }]),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::SetPin {
          scope: Scope::Root,
          pin_id: specs[0].id,
          value: LogicValue::Bit(true),
        },
        Event::Tick { tick: 1 },
        Event::Ack,
      ]
    );
    assert_eq!(simulator.tick, 1);
  }

  #[test]
  fn led_and_seg7_accept_expected_pins() {
    let mut simulator = Simulator::new();

    let seg_specs = pin_specs(&ChipKind::Seg7);
    assert_eq!(seg_specs.len(), 7);
    assert!(seg_specs.iter().all(|pin| pin.dir == PinDir::In));

    let seg_id = ChipInstId(Uuid::new_v4());
    add_chip(
      &mut simulator,
      Scope::Root,
      seg_id,
      ChipKind::Seg7,
      &seg_specs,
    )
    .unwrap();

    assert_eq!(simulator.circuit.chips[&seg_id].kind, ChipKind::Seg7);

    for spec in seg_specs.iter() {
      assert_eq!(simulator.circuit.pins[&spec.id].width, 1);
    }

    let defs = simulator.defs.clone();
    let changes = settle(
      &mut simulator.circuit,
      &defs,
      &HashMap::new(),
      crate::sim::evaluation::MAX_SETTLE_ITERATIONS,
    );

    assert!(changes.is_empty());
  }

  #[test]
  fn set_sim_speed_emits_sim_state() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SetSimSpeed {
          ticks_per_second: 20,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events.events,
      vec![
        Event::SimState {
          running: true,
          tick: 0,
          ticks_per_second: 20,
          stable: true,
        },
        Event::Ack,
      ]
    );
    assert!(simulator.running);
    assert_eq!(simulator.ticks_per_second, 20);
  }

  #[test]
  fn unstable_circuit_pauses_and_reports_sim_state() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let specs = pin_specs(&ChipKind::Not);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::AddChip {
          scope: Scope::Root,
          chip_id,
          kind: ChipKind::Not,
          pins: specs.clone(),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let wire_id = WireId(Uuid::new_v4());
    let events = handle_batch(
      &CommandBatch::new(
        2,
        1,
        vec![Command::Connect {
          scope: Scope::Root,
          wire_id,
          from_pin: specs[1].id,
          to_pin: specs[0].id,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(!simulator.stable);
    assert!(!simulator.running);
    assert!(events.events.iter().any(|event| matches!(
      event,
      Event::SimState {
        running: false,
        stable: false,
        ..
      }
    )));

    let events = handle_batch(
      &CommandBatch::new(3, 2, vec![Command::Step { ticks: 5 }]),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(simulator.tick, 1);
    assert_eq!(
      events
        .events
        .iter()
        .filter(|event| matches!(event, Event::Tick { .. }))
        .count(),
      1
    );
  }

  #[test]
  fn undo_and_redo_transactions_restore_circuit_state() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let pins = pin_specs(&ChipKind::Nand);

    let events = handle_batch(
      &CommandBatch::new(
        7,
        0,
        vec![Command::AddChip {
          scope: Scope::Root,
          chip_id,
          kind: ChipKind::Nand,
          pins,
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(events.events.iter().any(|event| matches!(
      event,
      Event::History {
        can_undo: true,
        can_redo: false
      }
    )));
    assert!(simulator.circuit.chips.contains_key(&chip_id));

    let events = handle_batch(
      &CommandBatch::new(8, 1, vec![Command::Undo]),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(events
      .events
      .iter()
      .any(|event| matches!(event, Event::Undone { tx_id } if *tx_id == 7)));
    assert!(events.events.iter().any(|event| matches!(
      event,
      Event::History {
        can_undo: false,
        can_redo: true
      }
    )));
    assert!(!simulator.circuit.chips.contains_key(&chip_id));
    assert!(simulator.circuit.pins.is_empty());

    let events = handle_batch(
      &CommandBatch::new(9, 2, vec![Command::Redo]),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(events
      .events
      .iter()
      .any(|event| matches!(event, Event::Redone { tx_id } if *tx_id == 7)));
    assert!(simulator.circuit.chips.contains_key(&chip_id));
    assert!(!simulator.circuit.pins.is_empty());
  }

  #[test]
  fn new_mutation_clears_redo_history() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let first = ChipInstId(Uuid::new_v4());

    handle_batch(
      &CommandBatch::new(1, 0, vec![add_chip_command(first, ChipKind::Nand)]),
      &mut subscriptions,
      &mut simulator,
    );
    handle_batch(
      &CommandBatch::new(2, 1, vec![Command::Undo]),
      &mut subscriptions,
      &mut simulator,
    );
    assert!(simulator.can_redo());

    let second = ChipInstId(Uuid::new_v4());
    handle_batch(
      &CommandBatch::new(3, 2, vec![add_chip_command(second, ChipKind::Nand)]),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(!simulator.can_redo());
    assert!(simulator.circuit.chips.contains_key(&second));
    assert!(!simulator.circuit.chips.contains_key(&first));
  }

  #[test]
  fn changed_value_events_only_reports_modified_values() {
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let unrelated_pins = setup_chip(&mut simulator, ChipKind::Not);
    let before = simulator.snapshot();

    simulator
      .circuit
      .pins
      .get_mut(&input_pins[0])
      .unwrap()
      .value = LogicValue::Bit(true);

    let events = changed_value_events(&before, &simulator);

    assert_eq!(
      events,
      vec![Event::SetPin {
        scope: Scope::Root,
        pin_id: input_pins[0],
        value: LogicValue::Bit(true),
      }]
    );
    assert!(events.iter().all(|event| {
      !matches!(
        event,
        Event::SetPin { pin_id, .. } if unrelated_pins.contains(pin_id)
      )
    }));
  }

  #[test]
  fn undo_emits_only_changed_deltas() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);
    let unrelated_pins = setup_chip(&mut simulator, ChipKind::Nand);

    handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::SetInput {
          scope: Scope::Root,
          pin_id: input_pins[0],
          value: LogicValue::Bit(true),
        }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    let events = handle_batch(
      &CommandBatch::new(2, 1, vec![Command::Undo]),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      events
        .events
        .iter()
        .filter(|event| matches!(event, Event::SetPin { .. }))
        .count(),
      1
    );
    assert!(events.events.iter().all(|event| {
      !matches!(
        event,
        Event::SetPin { pin_id, .. } if unrelated_pins.contains(pin_id)
      )
    }));
  }

  #[test]
  fn undo_with_empty_history_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let events = handle_batch(
      &CommandBatch::new(1, 0, vec![Command::Undo]),
      &mut subscriptions,
      &mut simulator,
    );

    assert!(matches!(
      events.events.first(),
      Some(Event::Rejected {
        reason: RejectReason::NotSupported { .. },
        ..
      })
    ));
  }

  #[test]
  fn adjacent_set_input_commands_coalesce_to_last_value() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let input_pins = setup_chip(&mut simulator, ChipKind::In1);

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![
          Command::SetInput {
            scope: Scope::Root,
            pin_id: input_pins[0],
            value: LogicValue::Bit(true),
          },
          Command::SetInput {
            scope: Scope::Root,
            pin_id: input_pins[0],
            value: LogicValue::Bit(false),
          },
          Command::SetInput {
            scope: Scope::Root,
            pin_id: input_pins[0],
            value: LogicValue::Bit(true),
          },
        ],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(
      simulator.circuit.pins[&input_pins[0]].value,
      LogicValue::Bit(true)
    );

    let pin_events: Vec<&Event> = events
      .events
      .iter()
      .filter(|event| {
        matches!(
          event,
          Event::SetPin { pin_id, .. } if *pin_id == input_pins[0]
        )
      })
      .collect();

    assert_eq!(pin_events.len(), 1);
    assert!(matches!(
      pin_events[0],
      Event::SetPin {
        value: LogicValue::Bit(true),
        ..
      }
    ));
  }

  #[test]
  fn duplicate_connect_commands_coalesce_into_one_wire() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let source_pins = setup_chip(&mut simulator, ChipKind::Not);
    let sink_pins = setup_chip(&mut simulator, ChipKind::Not);
    let wire_id = WireId(Uuid::new_v4());
    let command = Command::Connect {
      scope: Scope::Root,
      wire_id,
      from_pin: source_pins[1],
      to_pin: sink_pins[0],
    };

    let events = handle_batch(
      &CommandBatch::new(1, 0, vec![command.clone(), command]),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(simulator.circuit.wires.len(), 1);
    assert_eq!(
      events
        .events
        .iter()
        .filter(|event| matches!(event, Event::WireAdded { .. }))
        .count(),
      1
    );
    assert!(!events
      .events
      .iter()
      .any(|event| matches!(event, Event::Rejected { .. })));
  }

  #[test]
  fn step_commands_coalesce_into_one_tick_event() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();

    let events = handle_batch(
      &CommandBatch::new(
        1,
        0,
        vec![Command::Step { ticks: 1 }, Command::Step { ticks: 2 }],
      ),
      &mut subscriptions,
      &mut simulator,
    );

    assert_eq!(simulator.tick, 3);
    assert_eq!(
      events
        .events
        .iter()
        .filter(|event| matches!(event, Event::Tick { .. }))
        .count(),
      1
    );
    assert!(events
      .events
      .iter()
      .any(|event| matches!(event, Event::Tick { tick: 3 })));
  }

  #[test]
  fn coalesce_events_keeps_last_value_and_tick() {
    let pin_id = PinId(Uuid::new_v4());
    let events = coalesce_events(vec![
      Event::SetPin {
        scope: Scope::Root,
        pin_id,
        value: LogicValue::Bit(true),
      },
      Event::Tick { tick: 1 },
      Event::SetPin {
        scope: Scope::Root,
        pin_id,
        value: LogicValue::Bit(false),
      },
      Event::Tick { tick: 2 },
      Event::Ack,
    ]);

    assert_eq!(
      events,
      vec![
        Event::SetPin {
          scope: Scope::Root,
          pin_id,
          value: LogicValue::Bit(false),
        },
        Event::Tick { tick: 2 },
        Event::Ack,
      ]
    );
  }
}
