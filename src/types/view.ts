import type { ChipInstId, ChipKind, PinDir, PinId, WireId } from "./protocol";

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

export { type ViewPin, type ChipViewInst, type WireView };
