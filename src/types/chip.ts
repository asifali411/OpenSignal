import type { ChipDefId, PinSpec } from "./protocol";
import type { ChipViewDef } from "./view";

type ChipPackageDef = {
  logic: unknown;
  view: ChipViewDef;
};

type ChipPackage = {
  version: number;
  rootDefId: ChipDefId;
  defs: ChipPackageDef[];
};

type ImportedChipDef = {
  defId: ChipDefId;
  name: string;
  version: number;
  pins: PinSpec[];
  view: ChipViewDef;
};

type ImportedChip = {
  rootDefId: ChipDefId;
  defs: ImportedChipDef[];
};

export { type ChipPackage, type ChipPackageDef, type ImportedChip, type ImportedChipDef };
