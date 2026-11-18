import type { ChipDefId, ChipKind, PinId } from "@/types/protocol";
import type { ChipViewDef, ChipViewInst, ViewPin } from "@/types/view";
import type { Point } from "@/types/world";

type ChipLayout = {
  label: string;
  width: number;
  height: number;
  inputs: number;
  outputs: number;
};

type ChipDefLookup = ReadonlyMap<ChipDefId, ChipViewDef>;

const WIRE_GRID_SIZE = 10;

const snapToGrid = (value: number, gridSize: number) =>
  Math.round(value / gridSize) * gridSize;

const wireRoute = (start: Point, end: Point): Point[] => {
  if (Math.abs(start.y - end.y) < 0.5) {
    return [start, end];
  }

  const midX = snapToGrid((start.x + end.x) / 2, WIRE_GRID_SIZE);

  return [
    start,
    { x: midX, y: start.y },
    { x: midX, y: end.y },
    end,
  ];
};

const buildChipDefLookup = (defs: ChipViewDef[]): ChipDefLookup =>
  new Map(defs.map((def) => [def.id, def]));

const CHIP_LAYOUTS: Record<string, ChipLayout> = {
  and: { label: "AND", width: 110, height: 60, inputs: 2, outputs: 1 },
  or: { label: "OR", width: 110, height: 60, inputs: 2, outputs: 1 },
  nand: { label: "NAND", width: 110, height: 60, inputs: 2, outputs: 1 },
  not: { label: "NOT", width: 90, height: 50, inputs: 1, outputs: 1 },
  nor: { label: "NOR", width: 110, height: 60, inputs: 2, outputs: 1 },
  xor: { label: "XOR", width: 110, height: 60, inputs: 2, outputs: 1 },
  xnor: { label: "XNOR", width: 110, height: 60, inputs: 2, outputs: 1 },
  in1: { label: "IN", width: 50, height: 50, inputs: 0, outputs: 1 },
  out1: { label: "OUT", width: 50, height: 50, inputs: 1, outputs: 0 },
  splitter: { label: "SPLIT", width: 110, height: 80, inputs: 1, outputs: 4 },
  merger: { label: "MERGE", width: 110, height: 80, inputs: 4, outputs: 1 },
  clock: { label: "CLK", width: 70, height: 50, inputs: 0, outputs: 1 },
  seg7: { label: "7SEG", width: 100, height: 160, inputs: 7, outputs: 0 },
};

const FALLBACK_LAYOUT: ChipLayout = {
  label: "CHIP",
  width: 110,
  height: 80,
  inputs: 2,
  outputs: 1,
};

const customLayout = (def: ChipViewDef): ChipLayout => {
  const inputs = def.pins.filter((pin) => pin.dir === "In").length;
  const outputs = def.pins.filter(
    (pin) => pin.dir === "Out" || pin.dir === "InOut",
  ).length;
  const rows = Math.max(inputs, outputs, 1);

  return {
    label: def.name,
    width: Math.max(110, def.name.length * 9 + 48),
    height: Math.max(60, rows * 24 + 28),
    inputs,
    outputs,
  };
};

const chipLayout = (kind: ChipKind, defs?: ChipDefLookup): ChipLayout => {
  if (typeof kind === "string") {
    return CHIP_LAYOUTS[kind] ?? FALLBACK_LAYOUT;
  }

  const def = defs?.get(kind.custom);

  return def ? customLayout(def) : FALLBACK_LAYOUT;
};

const pinAnchor = (
  chip: ChipViewInst,
  pin: ViewPin,
  defs?: ChipDefLookup,
): Point => {
  const layout = chipLayout(chip.kind, defs);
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

const findPinAnchor = (
  chips: ChipViewInst[],
  pinId: PinId,
  defs?: ChipDefLookup,
): Point | null => {
  for (const chip of chips) {
    const pin = chip.pins.find((candidate) => candidate.id === pinId);

    if (pin) {
      return pinAnchor(chip, pin, defs);
    }
  }

  return null;
};

export {
  chipLayout,
  pinAnchor,
  findPinById,
  findPinAnchor,
  buildChipDefLookup,
  customLayout,
  wireRoute,
  type ChipLayout,
  type ChipDefLookup,
};
