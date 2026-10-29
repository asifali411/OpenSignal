use tauri::{AppHandle, Emitter};

use crate::protocol::{CommandBatch, Event, EventBatch, RejectReason, PROTOCOL_VERSION};

pub const EVENT_CHANNEL: &str = "sim://events";

pub fn handle_batch(batch: &CommandBatch) -> EventBatch {
  let events = if batch.is_compatible() {
    vec![Event::Ack]
  } else {
    vec![Event::Rejected {
      seq: batch.seq_start,
      reason: RejectReason::UnsupportedVersion {
        expected: PROTOCOL_VERSION,
        found: batch.v,
      },
    }]
  };

  EventBatch::new(batch.batch_id, batch.seq_start, events)
}

#[tauri::command]
pub fn submit_commands(app: AppHandle, batch: CommandBatch) -> Result<EventBatch, String> {
  let events = handle_batch(&batch);
  app
    .emit(EVENT_CHANNEL, &events)
    .map_err(|e| e.to_string())?;
  Ok(events)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn empty_batch(v: u32) -> CommandBatch {
    CommandBatch {
      v,
      batch_id: 9,
      seq_start: 4,
      cmds: Vec::new(),
    }
  }

  #[test]
  fn compatible_batch_is_acknowledged() {
    let batch = empty_batch(PROTOCOL_VERSION);
    let events = handle_batch(&batch);
    assert_eq!(events.events, vec![Event::Ack]);
    assert_eq!(events.batch_id, batch.batch_id);
    assert_eq!(events.seq_start, batch.seq_start);
  }

  #[test]
  fn incompatible_batch_is_rejected() {
    let batch = empty_batch(PROTOCOL_VERSION + 1);
    let events = handle_batch(&batch);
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
}
