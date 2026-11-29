use serde::{Deserialize, Serialize};

use crate::sim::{
  primitives::{
    chip_kind::ChipKind,
    id::{ChipDefId, ChipInstId, NetId, PinId, WireId},
    pin_kind::PinDir,
    value::LogicValue,
  },
  validation::ValidationError,
};

pub const PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  rename_all_fields = "camelCase"
)]
pub enum Scope {
  Root,
  Chip { def_id: ChipDefId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinSpec {
  pub id: PinId,
  pub dir: PinDir,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  rename_all_fields = "camelCase"
)]
pub enum Command {
  AddChip {
    scope: Scope,
    chip_id: ChipInstId,
    kind: ChipKind,
    pins: Vec<PinSpec>,
  },
  RemoveChip {
    scope: Scope,
    chip_id: ChipInstId,
  },
  Connect {
    scope: Scope,
    wire_id: WireId,
    from_pin: PinId,
    to_pin: PinId,
  },
  Disconnect {
    scope: Scope,
    wire_id: WireId,
  },
  SetInput {
    scope: Scope,
    pin_id: PinId,
    value: LogicValue,
  },
  OpenScope {
    scope: Scope,
  },
  CloseScope {
    scope: Scope,
  },
  SaveChip {
    scope: Scope,
    name: String,
    pin_order: Vec<PinId>,
  },
  SetSimSpeed {
    ticks_per_second: u32,
  },
  Step {
    ticks: u32,
  },
  Undo,
  Redo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  rename_all_fields = "camelCase"
)]
pub enum Event {
  Ack,
  Rejected {
    seq: u64,
    reason: RejectReason,
  },
  ChipAdded {
    scope: Scope,
    chip_id: ChipInstId,
    kind: ChipKind,
  },
  ChipRemoved {
    scope: Scope,
    chip_id: ChipInstId,
  },
  WireAdded {
    scope: Scope,
    wire_id: WireId,
    from_pin: PinId,
    to_pin: PinId,
  },
  WireRemoved {
    scope: Scope,
    wire_id: WireId,
  },
  WireRejected {
    wire_id: WireId,
    reason: RejectReason,
  },
  SetPin {
    scope: Scope,
    pin_id: PinId,
    value: LogicValue,
  },
  SetNet {
    scope: Scope,
    net_id: NetId,
    value: LogicValue,
  },
  Tick {
    tick: u64,
  },
  SimState {
    running: bool,
    tick: u64,
    ticks_per_second: u32,
    stable: bool,
  },
  ScopeOpened {
    scope: Scope,
  },
  ScopeClosed {
    scope: Scope,
  },
  DefSaved {
    def_id: ChipDefId,
    name: String,
    version: u32,
    pins: Vec<PinSpec>,
  },
  DefUpdated {
    def_id: ChipDefId,
    name: String,
    version: u32,
    usage_count: usize,
  },
  Undone {
    tx_id: u64,
  },
  Redone {
    tx_id: u64,
  },
  History {
    can_undo: bool,
    can_redo: bool,
  },
}

impl Event {
  pub fn scope(&self) -> Option<Scope> {
    match self {
      Event::ChipAdded { scope, .. }
      | Event::ChipRemoved { scope, .. }
      | Event::WireAdded { scope, .. }
      | Event::WireRemoved { scope, .. }
      | Event::SetPin { scope, .. }
      | Event::SetNet { scope, .. }
      | Event::ScopeOpened { scope }
      | Event::ScopeClosed { scope } => Some(*scope),
      Event::Ack
      | Event::Rejected { .. }
      | Event::WireRejected { .. }
      | Event::Tick { .. }
      | Event::DefSaved { .. }
      | Event::DefUpdated { .. }
      | Event::SimState { .. }
      | Event::Undone { .. }
      | Event::Redone { .. }
      | Event::History { .. } => None,
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  rename_all_fields = "camelCase"
)]
pub enum RejectReason {
  UnknownScope { scope: Scope },
  UnknownChip { chip_id: ChipInstId },
  UnknownDef { def_id: ChipDefId },
  UnknownPin { pin_id: PinId },
  UnknownWire { wire_id: WireId },
  DuplicateChip { chip_id: ChipInstId },
  DuplicateWire { wire_id: WireId },
  DefinitionCycle { def_id: ChipDefId },
  Validation { errors: Vec<ValidationError> },
  UnsupportedVersion { expected: u32, found: u32 },
  NotSupported { detail: String },
}

impl RejectReason {
  pub fn validation(errors: Vec<ValidationError>) -> Self {
    Self::Validation { errors }
  }
}

impl From<ValidationError> for RejectReason {
  fn from(error: ValidationError) -> Self {
    Self::validation(vec![error])
  }
}

impl From<Vec<ValidationError>> for RejectReason {
  fn from(errors: Vec<ValidationError>) -> Self {
    Self::validation(errors)
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandBatch {
  pub v: u32,
  pub batch_id: u64,
  pub seq_start: u64,
  pub cmds: Vec<Command>,
}

impl CommandBatch {
  pub fn new(batch_id: u64, seq_start: u64, cmds: Vec<Command>) -> Self {
    Self {
      v: PROTOCOL_VERSION,
      batch_id,
      seq_start,
      cmds,
    }
  }

  pub fn is_compatible(&self) -> bool {
    self.v == PROTOCOL_VERSION
  }

  pub fn seq_for(&self, index: usize) -> u64 {
    self.seq_start + index as u64
  }

  pub fn len(&self) -> usize {
    self.cmds.len()
  }

  pub fn is_empty(&self) -> bool {
    self.cmds.is_empty()
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventBatch {
  pub v: u32,
  pub batch_id: u64,
  pub seq_start: u64,
  pub events: Vec<Event>,
}

impl EventBatch {
  pub fn new(batch_id: u64, seq_start: u64, events: Vec<Event>) -> Self {
    Self {
      v: PROTOCOL_VERSION,
      batch_id,
      seq_start,
      events,
    }
  }

  pub fn is_compatible(&self) -> bool {
    self.v == PROTOCOL_VERSION
  }

  pub fn seq_for(&self, index: usize) -> u64 {
    self.seq_start + index as u64
  }

  pub fn len(&self) -> usize {
    self.events.len()
  }

  pub fn is_empty(&self) -> bool {
    self.events.is_empty()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use uuid::Uuid;

  fn chip_id() -> ChipInstId {
    ChipInstId(Uuid::new_v4())
  }

  fn pin_id() -> PinId {
    PinId(Uuid::new_v4())
  }

  fn wire_id() -> WireId {
    WireId(Uuid::new_v4())
  }

  fn chip_scope() -> Scope {
    Scope::Chip {
      def_id: ChipDefId(Uuid::new_v4()),
    }
  }

  #[test]
  fn root_scope_serializes_with_type_tag() {
    let json = serde_json::to_value(Scope::Root).unwrap();
    assert_eq!(json, serde_json::json!({ "type": "root" }));
  }

  #[test]
  fn chip_scope_uses_camel_case_def_id() {
    let def_id = ChipDefId(Uuid::new_v4());
    let json = serde_json::to_value(Scope::Chip { def_id }).unwrap();
    assert_eq!(json["type"], "chip");
    assert_eq!(json["defId"], def_id.0.to_string());
  }

  #[test]
  fn command_batch_round_trips() {
    let chip_id = chip_id();
    let from_pin = pin_id();
    let to_pin = pin_id();
    let wire_id = wire_id();
    let batch = CommandBatch::new(
      7,
      42,
      vec![
        Command::AddChip {
          scope: Scope::Root,
          chip_id,
          kind: ChipKind::Nand,
          pins: vec![
            PinSpec {
              id: pin_id(),
              dir: PinDir::In,
            },
            PinSpec {
              id: pin_id(),
              dir: PinDir::In,
            },
            PinSpec {
              id: pin_id(),
              dir: PinDir::Out,
            },
          ],
        },
        Command::Connect {
          scope: Scope::Root,
          wire_id,
          from_pin,
          to_pin,
        },
      ],
    );

    let json = serde_json::to_string(&batch).unwrap();
    assert!(json.contains("\"batchId\":7"));
    assert!(json.contains("\"seqStart\":42"));
    assert!(json.contains("\"type\":\"add_chip\""));
    assert!(json.contains("\"type\":\"connect\""));
    assert!(json.contains("\"fromPin\""));

    let decoded: CommandBatch = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, batch);
  }

  #[test]
  fn batch_reports_version_and_sequence() {
    let batch = CommandBatch::new(1, 10, vec![Command::Step { ticks: 1 }]);
    assert!(batch.is_compatible());
    assert_eq!(batch.seq_for(0), 10);
    assert_eq!(batch.len(), 1);
    assert!(!batch.is_empty());

    let mut incompatible = batch.clone();
    incompatible.v = PROTOCOL_VERSION + 1;
    assert!(!incompatible.is_compatible());
  }

  #[test]
  fn event_batch_round_trips_with_validation_reason() {
    let scope = chip_scope();
    let pin = pin_id();
    let net = NetId(Uuid::new_v4());
    let errors = vec![ValidationError::MultipleDrivers { net, drivers: 2 }];
    let batch = EventBatch::new(
      3,
      5,
      vec![
        Event::SetPin {
          scope,
          pin_id: pin,
          value: LogicValue::Bit(true),
        },
        Event::Rejected {
          seq: 5,
          reason: RejectReason::validation(errors),
        },
      ],
    );

    let json = serde_json::to_string(&batch).unwrap();
    assert!(json.contains("\"type\":\"set_pin\""));
    assert!(json.contains("\"type\":\"rejected\""));
    assert!(json.contains("\"multiple_drivers\""));

    let decoded: EventBatch = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, batch);
  }

  #[test]
  fn unsupported_version_reason_serializes() {
    let reason = RejectReason::UnsupportedVersion {
      expected: PROTOCOL_VERSION,
      found: 99,
    };
    let json = serde_json::to_value(&reason).unwrap();
    assert_eq!(json["type"], "unsupported_version");
    assert_eq!(json["expected"], PROTOCOL_VERSION);
    assert_eq!(json["found"], 99);
  }

  #[test]
  fn validation_errors_map_to_reject_reason() {
    let error = ValidationError::MultipleDrivers {
      net: NetId(Uuid::new_v4()),
      drivers: 2,
    };

    let reason: RejectReason = error.clone().into();

    assert_eq!(
      reason,
      RejectReason::Validation {
        errors: vec![error]
      }
    );
  }
}
