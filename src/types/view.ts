import type { ChipInstId, ChipKind } from "./protocol";

type ChipViewInst = {
  id: ChipInstId;
  kind: ChipKind;
  x: number;
  y: number;
};

export { type ChipViewInst };
