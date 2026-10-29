use std::sync::Mutex;

use tauri::{AppHandle, Emitter, State};

use crate::{
  protocol::{Command, CommandBatch, Event, EventBatch, RejectReason, Scope, PROTOCOL_VERSION},
  subscription::{SubscriptionManager, SubscriptionSnapshot},
};

pub const EVENT_CHANNEL: &str = "sim://events";
const LOCK_ERROR: &str = "simulation bridge lock poisoned";

pub struct BridgeState {
  pub subscriptions: Mutex<SubscriptionManager>,
}

impl BridgeState {
  pub fn new() -> Self {
    Self {
      subscriptions: Mutex::new(SubscriptionManager::new()),
    }
  }
}

impl Default for BridgeState {
  fn default() -> Self {
    Self::new()
  }
}

pub fn handle_batch(batch: &CommandBatch, subscriptions: &mut SubscriptionManager) -> EventBatch {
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
    let result = apply_command(command, subscriptions);
    events.extend(map_command_result(batch.seq_for(index), result));
  }

  events.push(Event::Ack);
  let events = subscriptions.filter(events);
  EventBatch::new(batch.batch_id, batch.seq_start, events)
}

fn apply_command(
  command: &Command,
  subscriptions: &mut SubscriptionManager,
) -> Result<Vec<Event>, RejectReason> {
  match command {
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
  let events = handle_batch(&batch, &mut subscriptions);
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
    let batch = empty_batch(PROTOCOL_VERSION);
    let events = handle_batch(&batch, &mut subscriptions);
    assert_eq!(events.events, vec![Event::Ack]);
    assert_eq!(events.batch_id, batch.batch_id);
    assert_eq!(events.seq_start, batch.seq_start);
  }

  #[test]
  fn incompatible_batch_is_rejected() {
    let mut subscriptions = SubscriptionManager::new();
    let batch = empty_batch(PROTOCOL_VERSION + 1);
    let events = handle_batch(&batch, &mut subscriptions);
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
  fn open_scope_command_updates_subscriptions() {
    let mut subscriptions = SubscriptionManager::new();
    let scope = chip_scope();
    let batch = CommandBatch::new(1, 0, vec![Command::OpenScope { scope }]);

    let events = handle_batch(&batch, &mut subscriptions);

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
    let scope = chip_scope();
    subscriptions.open(scope);
    let batch = CommandBatch::new(1, 0, vec![Command::CloseScope { scope }]);

    let events = handle_batch(&batch, &mut subscriptions);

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
