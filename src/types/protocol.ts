type ChipInstId = string;
type ChipDefId = string;
type PinId = string;
type WireId = string;
type NetId = string;
type PortId = string;

type LogicValue = { Bit: boolean } | { Bus: boolean[] } | "Unknown";

type PinDir = "In" | "Out" | "InOut";

type PinSpec = {
  id: PinId;
  dir: PinDir;
};

type ChipKind =
  | "in1"
  | "out1"
  | "nand"
  | "and"
  | "or"
  | "not"
  | "nor"
  | "xor"
  | "xnor"
  | "splitter"
  | "merger"
  | "clock"
  | "seg7"
  | { custom: string };

type ValidationError =
  | { unknown_pin: PinId }
  | {
      width_mismatch: {
        net: NetId;
        pin: PinId;
        expected: number;
        found: number;
      };
    }
  | {
      value_width_mismatch: {
        pin: PinId;
        expected: number;
        found: number;
      };
    }
  | { multiple_drivers: { net: NetId; drivers: number } }
  | { direction_mismatch: { net: NetId; pin: PinId } }
  | { cycle: ChipInstId[] };

type Scope = { type: "root" } | { type: "chip"; defId: ChipDefId };

type Command =
  | {
      type: "add_chip";
      scope: Scope;
      chipId: ChipInstId;
      kind: ChipKind;
      pins: PinSpec[];
    }
  | { type: "remove_chip"; scope: Scope; chipId: ChipInstId }
  | {
      type: "connect";
      scope: Scope;
      wireId: WireId;
      fromPin: PinId;
      toPin: PinId;
    }
  | { type: "disconnect"; scope: Scope; wireId: WireId }
  | { type: "set_input"; scope: Scope; pinId: PinId; value: LogicValue }
  | { type: "open_scope"; scope: Scope }
  | { type: "close_scope"; scope: Scope }
  | {
      type: "save_chip";
      scope: Scope;
      name: string;
      pinOrder: PinId[];
    }
  | { type: "set_sim_speed"; ticksPerSecond: number }
  | { type: "step"; ticks: number }
  | { type: "undo" }
  | { type: "redo" };

type RejectReason =
  | { type: "unknown_scope"; scope: Scope }
  | { type: "unknown_chip"; chipId: ChipInstId }
  | { type: "unknown_def"; defId: ChipDefId }
  | { type: "unknown_pin"; pinId: PinId }
  | { type: "unknown_wire"; wireId: WireId }
  | { type: "duplicate_chip"; chipId: ChipInstId }
  | { type: "duplicate_wire"; wireId: WireId }
  | { type: "definition_cycle"; defId: ChipDefId }
  | { type: "validation"; errors: ValidationError[] }
  | { type: "unsupported_version"; expected: number; found: number }
  | { type: "not_supported"; detail: string };

type Event =
  | { type: "ack" }
  | { type: "rejected"; seq: number; reason: RejectReason }
  | {
      type: "chip_added";
      scope: Scope;
      chipId: ChipInstId;
      kind: ChipKind;
    }
  | { type: "chip_removed"; scope: Scope; chipId: ChipInstId }
  | {
      type: "wire_added";
      scope: Scope;
      wireId: WireId;
      fromPin: PinId;
      toPin: PinId;
    }
  | { type: "wire_removed"; scope: Scope; wireId: WireId }
  | { type: "wire_rejected"; wireId: WireId; reason: RejectReason }
  | { type: "set_pin"; scope: Scope; pinId: PinId; value: LogicValue }
  | { type: "set_net"; scope: Scope; netId: NetId; value: LogicValue }
  | { type: "tick"; tick: number }
  | {
      type: "sim_state";
      running: boolean;
      tick: number;
      ticksPerSecond: number;
      stable: boolean;
    }
  | { type: "scope_opened"; scope: Scope }
  | { type: "scope_closed"; scope: Scope }
  | {
      type: "def_saved";
      defId: ChipDefId;
      name: string;
      version: number;
      pins: PinSpec[];
    }
  | {
      type: "def_updated";
      defId: ChipDefId;
      name: string;
      version: number;
      usageCount: number;
    }
  | { type: "undone"; txId: number }
  | { type: "redone"; txId: number }
  | { type: "history"; canUndo: boolean; canRedo: boolean };

type CommandBatch = {
  v: number;
  batchId: number;
  seqStart: number;
  cmds: Command[];
};

type EventBatch = {
  v: number;
  batchId: number;
  seqStart: number;
  events: Event[];
};

type SubscriptionSnapshot = {
  visible: Scope[];
  open: Scope | null;
};

const PROTOCOL_VERSION = 2;

export {
  PROTOCOL_VERSION,
  type ChipInstId,
  type ChipDefId,
  type PinId,
  type WireId,
  type NetId,
  type PortId,
  type LogicValue,
  type PinDir,
  type PinSpec,
  type ChipKind,
  type ValidationError,
  type Scope,
  type Command,
  type RejectReason,
  type Event,
  type CommandBatch,
  type EventBatch,
  type SubscriptionSnapshot,
};
