import type { ChipViewInst, ViewPin, WireView } from "@/types/view";
import type { Point } from "@/types/world";
import {
  chipLayout,
  findPinAnchor,
  pinAnchor,
  wireRoute,
  type ChipDefLookup,
} from "./chip-layout";

type PinHit = {
  chip: ChipViewInst;
  pin: ViewPin;
};

type HoverTarget =
  | { type: "pin"; chip: ChipViewInst; pin: ViewPin }
  | { type: "chip"; chip: ChipViewInst };

const distance = (a: Point, b: Point) =>
  Math.hypot(a.x - b.x, a.y - b.y);

const distanceToSegment = (point: Point, start: Point, end: Point) => {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const lengthSquared = dx * dx + dy * dy;

  if (lengthSquared === 0) {
    return distance(point, start);
  }

  const t = Math.max(
    0,
    Math.min(
      1,
      ((point.x - start.x) * dx + (point.y - start.y) * dy) / lengthSquared,
    ),
  );
  const projection = { x: start.x + t * dx, y: start.y + t * dy };

  return distance(point, projection);
};

const findPinAt = (
  chips: ChipViewInst[],
  point: Point,
  radius: number,
  defs?: ChipDefLookup,
): PinHit | null => {
  let closest: PinHit | null = null;
  let closestDistance = radius;

  for (const chip of chips) {
    for (const pin of chip.pins) {
      const anchor = pinAnchor(chip, pin, defs);
      const pinDistance = distance(point, anchor);

      if (pinDistance <= closestDistance) {
        closest = { chip, pin };
        closestDistance = pinDistance;
      }
    }
  }

  return closest;
};

const findChipAt = (
  chips: ChipViewInst[],
  point: Point,
  defs?: ChipDefLookup,
): ChipViewInst | null => {
  for (let index = chips.length - 1; index >= 0; index -= 1) {
    const chip = chips[index];
    const layout = chipLayout(chip.kind, defs);
    const left = chip.x - layout.width / 2;
    const top = chip.y - layout.height / 2;

    if (
      point.x >= left &&
      point.x <= left + layout.width &&
      point.y >= top &&
      point.y <= top + layout.height
    ) {
      return chip;
    }
  }

  return null;
};

const findWireAt = (
  chips: ChipViewInst[],
  wires: WireView[],
  point: Point,
  radius: number,
  defs?: ChipDefLookup,
): WireView | null => {
  let closest: WireView | null = null;
  let closestDistance = radius;

  for (const wire of wires) {
    const start = findPinAnchor(chips, wire.fromPin, defs);
    const end = findPinAnchor(chips, wire.toPin, defs);

    if (!start || !end) {
      continue;
    }

    const route = wireRoute(start, end);

    for (let index = 1; index < route.length; index += 1) {
      const wireDistance = distanceToSegment(
        point,
        route[index - 1],
        route[index],
      );

      if (wireDistance <= closestDistance) {
        closest = wire;
        closestDistance = wireDistance;
      }
    }
  }

  return closest;
};

const findHoverTarget = (
  chips: ChipViewInst[],
  point: Point,
  pinRadius: number,
  defs?: ChipDefLookup,
): HoverTarget | null => {
  const pinHit = findPinAt(chips, point, pinRadius, defs);

  if (pinHit) {
    return { type: "pin", ...pinHit };
  }

  const chip = findChipAt(chips, point, defs);

  if (chip) {
    return { type: "chip", chip };
  }

  return null;
};

export { findPinAt, findWireAt, findChipAt, findHoverTarget, type HoverTarget };
