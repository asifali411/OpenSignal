use std::sync::Mutex;

use tauri::{AppHandle, Emitter, State};

use crate::{
  protocol::{Command, CommandBatch, Event, EventBatch, RejectReason, Scope, PROTOCOL_VERSION},
  sim::{
    components::chip::Chip,
    primitives::{chip_kind::ChipKind, id::ChipInstId},
    simulator::Simulator,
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

  let mut events = Vec::new();
  for (index, command) in batch.cmds.iter().enumerate() {
    let result = apply_command(command, subscriptions, simulator);
    events.extend(map_command_result(batch.seq_for(index), result));
  }

  events.push(Event::Ack);
  let events = subscriptions.filter(events);
  EventBatch::new(batch.batch_id, batch.seq_start, events)
}

fn apply_command(
  command: &Command,
  subscriptions: &mut SubscriptionManager,
  simulator: &mut Simulator,
) -> Result<Vec<Event>, RejectReason> {
  match command {
    Command::AddChip {
      scope,
      chip_id,
      kind,
    } => add_chip(simulator, *scope, *chip_id, kind.clone()),
    Command::OpenScope { scope } => {
      subscriptions.open(*scope);
      Ok(vec![Event::ScopeOpened { scope: *scope }])
    }
    Command::CloseScope { scope } => {
      subscriptions.close();
      Ok(vec![Event::ScopeClosed { scope: *scope }])
    }
    _ => Ok(Vec::new()),
  }
}

fn add_chip(
  simulator: &mut Simulator,
  scope: Scope,
  chip_id: ChipInstId,
  kind: ChipKind,
) -> Result<Vec<Event>, RejectReason> {
  if !matches!(scope, Scope::Root) {
    return Err(RejectReason::NotSupported {
      detail: "chips can only be added to the root scope for now".to_string(),
    });
  }

  if matches!(kind, ChipKind::Custom(_)) {
    return Err(RejectReason::NotSupported {
      detail: "custom chips are not supported yet".to_string(),
    });
  }

  if simulator.circuit.chips.contains_key(&chip_id) {
    return Err(RejectReason::DuplicateChip { chip_id });
  }

  simulator.circuit.add_chip(Chip::new(chip_id, kind.clone()));

  Ok(vec![Event::ChipAdded {
    scope,
    chip_id,
    kind,
  }])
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
    sim::primitives::id::{ChipDefId, ChipInstId},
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
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: Scope::Root,
        chip_id,
        kind: ChipKind::Nand,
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
        Event::Ack,
      ]
    );
    assert_eq!(simulator.circuit.chips[&chip_id].kind, ChipKind::Nand);
  }

  #[test]
  fn duplicate_chip_command_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    let command = Command::AddChip {
      scope: Scope::Root,
      chip_id,
      kind: ChipKind::And,
    };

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
  fn add_chip_outside_root_scope_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let batch = CommandBatch::new(
      1,
      0,
      vec![Command::AddChip {
        scope: chip_scope(),
        chip_id: ChipInstId(Uuid::new_v4()),
        kind: ChipKind::Or,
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
  fn open_scope_command_updates_subscriptions() {
    let mut subscriptions = SubscriptionManager::new();
    let mut simulator = Simulator::new();
    let scope = chip_scope();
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
}
