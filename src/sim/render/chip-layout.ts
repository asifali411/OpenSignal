import type { ChipKind } from "@/types/protocol";

type ChipLayout = {
  label: string;
  width: number;
  height: number;
  inputs: number;
  outputs: number;
};

const CHIP_LAYOUTS: Record<string, ChipLayout> = {
  and: { label: "AND", width: 110, height: 80, inputs: 2, outputs: 1 },
  or: { label: "OR", width: 110, height: 80, inputs: 2, outputs: 1 },
  nand: { label: "NAND", width: 110, height: 80, inputs: 2, outputs: 1 },
  not: { label: "NOT", width: 90, height: 70, inputs: 1, outputs: 1 },
  nor: { label: "NOR", width: 110, height: 80, inputs: 2, outputs: 1 },
  xor: { label: "XOR", width: 110, height: 80, inputs: 2, outputs: 1 },
  xnor: { label: "XNOR", width: 110, height: 80, inputs: 2, outputs: 1 },
  in1: { label: "IN", width: 80, height: 60, inputs: 0, outputs: 1 },
  out1: { label: "OUT", width: 80, height: 60, inputs: 1, outputs: 0 },
};

const FALLBACK_LAYOUT: ChipLayout = {
  label: "CHIP",
  width: 110,
  height: 80,
  inputs: 2,
  outputs: 1,
};

const chipLayout = (kind: ChipKind): ChipLayout => {
  if (typeof kind === "string") {
    return CHIP_LAYOUTS[kind] ?? FALLBACK_LAYOUT;
  }

  return FALLBACK_LAYOUT;
};

export { chipLayout, type ChipLayout };
