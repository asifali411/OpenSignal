import type { ChipKind, PinId } from "@/types/protocol";
import type { ChipViewInst, ViewPin } from "@/types/view";
import type { Point } from "@/types/world";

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

const pinAnchor = (chip: ChipViewInst, pin: ViewPin): Point => {
  const layout = chipLayout(chip.kind);
  const left = chip.x - layout.width / 2;
  const top = chip.y - layout.height / 2;
  const isOutput = pin.dir === "Out" || pin.dir === "InOut";
  const group = chip.pins.filter((candidate) =>
    isOutput
      ? candidate.dir === "Out" || candidate.dir === "InOut"
      : candidate.dir === "In",
  );
  const index = group.findIndex((candidate) => candidate.id === pin.id);

  return {
    x: isOutput ? left + layout.width : left,
    y: top + (layout.height * (index + 1)) / (group.length + 1),
  };
};

const findPinById = (
  chips: ChipViewInst[],
  pinId: PinId,
): { chip: ChipViewInst; pin: ViewPin } | null => {
  for (const chip of chips) {
    const pin = chip.pins.find((candidate) => candidate.id === pinId);

    if (pin) {
      return { chip, pin };
    }
  }

  return null;
};

const findPinAnchor = (chips: ChipViewInst[], pinId: PinId): Point | null => {
  for (const chip of chips) {
    const pin = chip.pins.find((candidate) => candidate.id === pinId);

    if (pin) {
      return pinAnchor(chip, pin);
    }
  }

  return null;
};

export {
  chipLayout,
  pinAnchor,
  findPinById,
  findPinAnchor,
  type ChipLayout,
};
