import type {
  ChipDefId,
  ChipInstId,
  ChipKind,
  PinDir,
  PinId,
  WireId,
} from "./protocol";

type ViewPin = {
  id: PinId;
  dir: PinDir;
};

type ChipViewInst = {
  id: ChipInstId;
  kind: ChipKind;
  x: number;
  y: number;
  pins: ViewPin[];
};

type WireView = {
  id: WireId;
  fromPin: PinId;
  toPin: PinId;
  pending?: boolean;
};

type ViewBounds = {
  x: number;
  y: number;
  width: number;
  height: number;
};

type ChipViewDef = {
  id: ChipDefId;
  name: string;
  isPrimitive: boolean;
  color: string;
  pins: ViewPin[];
  layout: {
    instances: ChipViewInst[];
    wires: WireView[];
    bounds: ViewBounds;
  };
};

export {
  type ViewPin,
  type ChipViewInst,
  type WireView,
  type ViewBounds,
  type ChipViewDef,
};
