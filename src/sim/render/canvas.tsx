import { createContext, ReactNode, useContext, useMemo } from "react";
import type { Grid } from "../../types/canvas";
import type { LogicValue, PinId } from "../../types/protocol";
import type { ChipViewInst, ViewColor, WireView } from "../../types/view";
import type { Point } from "../../types/world";
import {
  buildChipDefLookup,
  chipLayout,
  findPinAnchor,
  pinAnchor,
  wireRoute,
} from "./chip-layout";
import { useChips } from "./chips";
import { type HoverTarget } from "./hit-test";
import { useWorld } from "./world";
import { theme } from "@/const/theme";

interface CanvasContextValue {
  clearCanvas: (
    ctx: CanvasRenderingContext2D,
    width: number,
    height: number,
  ) => void;
  drawBackground: (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    gridType: Grid,
  ) => void;
  drawChips: (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    chips: ChipViewInst[],
    pinValues: Record<PinId, LogicValue>,
    hover: HoverTarget | null,
  ) => void;
  drawWires: (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    chips: ChipViewInst[],
    wires: WireView[],
    pinValues: Record<PinId, LogicValue>,
    pendingPinId: PinId | null,
    previewEnd: Point | null,
  ) => void;
}

const CanvasContext = createContext<CanvasContextValue | null>(null);

const roundedRect = (
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  width: number,
  height: number,
  radius: number,
) => {
  const r = Math.min(radius, width / 2, height / 2);
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + width - r, y);
  ctx.quadraticCurveTo(x + width, y, x + width, y + r);
  ctx.lineTo(x + width, y + height - r);
  ctx.quadraticCurveTo(x + width, y + height, x + width - r, y + height);
  ctx.lineTo(x + r, y + height);
  ctx.quadraticCurveTo(x, y + height, x, y + height - r);
  ctx.lineTo(x, y + r);
  ctx.quadraticCurveTo(x, y, x + r, y);
  ctx.closePath();
};

const toCssColor = ({ red, green, blue, alpha }: ViewColor) =>
  `rgba(${red}, ${green}, ${blue}, ${alpha})`;

const toRgb = (color: number[]): string => 
  `rgb(${color[0]}, ${color[1]}, ${color[2]})`;

const toViewColor = (color: number[]): ViewColor => ({
  red: color[0],
  green: color[1],
  blue: color[2],
  alpha: 1
});

const highlight = (): ViewColor => toViewColor(theme.green);

const valueColor = (value: LogicValue | undefined) => {
  if (value === undefined || value === "Unknown") {
    return toRgb(theme.neutral);
  }

  if ("Bit" in value) {
    return value.Bit ? toRgb(theme.green) : toRgb(theme.neutral);
  }

  return toRgb(theme.yellow);
};

const WIRE_WIDTH_BIT = 2;
const WIRE_WIDTH_BUS = 4;

const wireWidth = (value: LogicValue | undefined, zoom: number) => {
  const isBus =
    typeof value === "object" && value !== null && "Bus" in value;
  return Math.max(1, (isBus ? WIRE_WIDTH_BUS : WIRE_WIDTH_BIT) * zoom);
};

const HOVER_PADDING = 5;

const traceRoundedPolyline = (
  ctx: CanvasRenderingContext2D,
  points: Point[],
  radius: number,
) => {
  if (points.length === 0) {
    return;
  }

  ctx.moveTo(points[0].x, points[0].y);

  for (let index = 1; index < points.length - 1; index += 1) {
    const previous = points[index - 1];
    const current = points[index];
    const next = points[index + 1];
    const incoming = Math.hypot(
      current.x - previous.x,
      current.y - previous.y,
    );
    const outgoing = Math.hypot(next.x - current.x, next.y - current.y);
    const corner = Math.min(radius, incoming / 2, outgoing / 2);

    if (corner <= 0.5 || incoming === 0 || outgoing === 0) {
      ctx.lineTo(current.x, current.y);
      continue;
    }

    const enter = {
      x: current.x - ((current.x - previous.x) / incoming) * corner,
      y: current.y - ((current.y - previous.y) / incoming) * corner,
    };
    const exit = {
      x: current.x + ((next.x - current.x) / outgoing) * corner,
      y: current.y + ((next.y - current.y) / outgoing) * corner,
    };

    ctx.lineTo(enter.x, enter.y);
    ctx.quadraticCurveTo(current.x, current.y, exit.x, exit.y);
  }

  const last = points[points.length - 1];
  ctx.lineTo(last.x, last.y);
};

const drawPin = (
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  radius: number,
  value: LogicValue | undefined,
) => {
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.fillStyle = valueColor(value);
  ctx.fill();
  ctx.strokeStyle = toRgb(theme.black);
  ctx.lineWidth = Math.max(1, radius / 2);
  ctx.stroke();
};

const isBitValueHigh = (value: LogicValue | undefined) =>
  typeof value === "object" &&
  value !== null &&
  "Bit" in value &&
  value.Bit;

const SEG7_SEGMENTS: [number, number, number, number][] = [
  [0.3, 0.1, 0.7, 0.1],
  [0.8, 0.15, 0.8, 0.45],
  [0.8, 0.55, 0.8, 0.86],
  [0.3, 0.90, 0.7, 0.90],
  [0.2, 0.55, 0.2, 0.86],
  [0.2, 0.15, 0.2, 0.45],
  [0.3, 0.5, 0.7, 0.5],
];

const drawSeg7 = (
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  width: number,
  height: number,
  values: (LogicValue | undefined)[],
) => {
  ctx.save();
  ctx.lineCap = "round";

  const lineWidth = Math.max(2, Math.min(width * 0.12, height * 0.05));
  const borderWidth = 1;

  for (const [index, [x1, y1, x2, y2]] of SEG7_SEGMENTS.entries()) {
    const on = isBitValueHigh(values[index]);

    const sx1 = x + width * x1;
    const sy1 = y + height * y1;
    const sx2 = x + width * x2;
    const sy2 = y + height * y2;

    ctx.globalAlpha = on ? 1 : 0.4;

    ctx.beginPath();
    ctx.moveTo(sx1, sy1);
    ctx.lineTo(sx2, sy2);
    ctx.lineWidth = lineWidth + borderWidth * 2;
    ctx.strokeStyle = toRgb(theme.black);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(sx1, sy1);
    ctx.lineTo(sx2, sy2);
    ctx.lineWidth = lineWidth;
    ctx.strokeStyle = on ? toRgb(theme.green) : toRgb(theme.black);
    ctx.stroke();
  }

  ctx.restore();
};

const CanvasProvider = ({ children }: { children: ReactNode }) => {
  const { world, toScreen } = useWorld();
  const { defs } = useChips();
  const defLookup = useMemo(() => buildChipDefLookup(defs), [defs]);

  const clearCanvas = (
    ctx: CanvasRenderingContext2D,
    width: number,
    height: number,
  ) => {
    ctx.clearRect(0, 0, width, height);
  };

  const drawBackground = (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    gridType: Grid,
  ) => {
    ctx.fillStyle = toRgb(theme.borderPrimary);
    ctx.strokeStyle = toRgb(theme.borderPrimary);
    ctx.globalAlpha = 0.1;
    ctx.lineWidth = 1;
    switch (gridType) {
      case "line":
        drawLineGrid(ctx, canvas);
        break;
      case "dot":
        drawDotGrid(ctx, canvas);
        break;
      case null:
        break;
    }
    ctx.globalAlpha = 1;
  };

  const drawDotGrid = (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
  ) => {
    const gridSize = 50;

    const topLeft = {
      x: world.camera.x - canvas.width / (2 * world.camera.zoom),
      y: world.camera.y - canvas.height / (2 * world.camera.zoom),
    };

    const bottomRight = {
      x: world.camera.x + canvas.width / (2 * world.camera.zoom),
      y: world.camera.y + canvas.height / (2 * world.camera.zoom),
    };

    const startX = Math.floor(topLeft.x / gridSize) * gridSize;
    const startY = Math.floor(topLeft.y / gridSize) * gridSize;

    for (let worldX = startX; worldX <= bottomRight.x; worldX += gridSize) {
      for (let worldY = startY; worldY <= bottomRight.y; worldY += gridSize) {
        const screen = toScreen(canvas, worldX, worldY);

        ctx.beginPath();
        ctx.arc(screen.x, screen.y, 1, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  };

  const drawLineGrid = (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
  ) => {
    const gridSize = 50;

    const topLeft = {
      x: world.camera.x - canvas.width / (2 * world.camera.zoom),
      y: world.camera.y - canvas.height / (2 * world.camera.zoom),
    };

    const bottomRight = {
      x: world.camera.x + canvas.width / (2 * world.camera.zoom),
      y: world.camera.y + canvas.height / (2 * world.camera.zoom),
    };

    const startX = Math.floor(topLeft.x / gridSize) * gridSize;
    const startY = Math.floor(topLeft.y / gridSize) * gridSize;

    ctx.beginPath();

    for (let worldX = startX; worldX <= bottomRight.x; worldX += gridSize) {
      const top = toScreen(canvas, worldX, topLeft.y);
      const bottom = toScreen(canvas, worldX, bottomRight.y);

      ctx.moveTo(top.x, top.y);
      ctx.lineTo(bottom.x, bottom.y);
    }

    for (let worldY = startY; worldY <= bottomRight.y; worldY += gridSize) {
      const left = toScreen(canvas, topLeft.x, worldY);
      const right = toScreen(canvas, bottomRight.x, worldY);

      ctx.moveTo(left.x, left.y);
      ctx.lineTo(right.x, right.y);
    }

    ctx.stroke();
  };

  const drawChips = (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    chips: ChipViewInst[],
    pinValues: Record<PinId, LogicValue>,
    hover: HoverTarget | null,
  ) => {
    const zoom = world.camera.zoom;

    for (const chip of chips) {
      const layout = chipLayout(chip.kind, defLookup);
      const outputPin = chip.pins.find(
        (pin) => pin.dir === "Out" || pin.dir === "InOut",
      );
      const inputPin = chip.pins.find(
        (pin) => pin.dir === "In" || pin.dir === "InOut",
      );
      const outputValue = outputPin ? pinValues[outputPin.id] : undefined;
      const inputValue = inputPin ? pinValues[inputPin.id] : undefined;

      const isInputHigh =
        typeof outputValue === "object" &&
        outputValue !== null &&
        "Bit" in outputValue &&
        outputValue.Bit;

      const isOutputHigh =
        typeof inputValue === "object" &&
        inputValue !== null &&
        "Bit" in inputValue &&
        inputValue.Bit;

      const topLeft = toScreen(
        canvas,
        chip.x - layout.width / 2,
        chip.y - layout.height / 2,
      );
      const width = layout.width * zoom;
      const height = layout.height * zoom;
      const radius = 10 * zoom;

      ctx.beginPath();
      roundedRect(ctx, topLeft.x, topLeft.y, width, height, radius);
      ctx.fillStyle = toCssColor(
        chip.kind === "in1" && isInputHigh ? highlight() : 
        chip.kind === "out1" && isOutputHigh ? highlight() : 
        chip.color,
      );
      ctx.fill();
      ctx.lineWidth = Math.max(1, 2 * zoom);
      ctx.strokeStyle = toRgb(theme.borderPrimary);
      ctx.stroke();

      if (chip.kind === "seg7") {
        const inputValues = chip.pins
          .filter((pin) => pin.dir === "In" || pin.dir === "InOut")
          .map((pin) => pinValues[pin.id]);

        drawSeg7(ctx, topLeft.x, topLeft.y, width, height, inputValues);
      } else {
        ctx.fillStyle = toRgb(theme.black);
        ctx.font = `${Math.max(10, 14 * zoom)}px Lexend, sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(layout.label, topLeft.x + width / 2, topLeft.y + height / 2);
      }

      const pinRadius = Math.max(2, 5 * zoom);

      for (const pin of chip.pins) {
        const anchor = pinAnchor(chip, pin, defLookup);
        const screen = toScreen(canvas, anchor.x, anchor.y);
        drawPin(ctx, screen.x, screen.y, pinRadius, pinValues[pin.id]);
      }
    }

    if (!hover) {
      return;
    }

    const padding = HOVER_PADDING * zoom;

    ctx.save();
    ctx.setLineDash([Math.max(2, 6 * zoom), Math.max(2, 4 * zoom)]);
    ctx.strokeStyle = "#f2f0f8";
    ctx.lineWidth = Math.max(1, 1.5 * zoom);

    if (hover.type === "pin") {
      const anchor = pinAnchor(hover.chip, hover.pin, defLookup);
      const screen = toScreen(canvas, anchor.x, anchor.y);
      const pinRadius = Math.max(2, 5 * zoom);

      ctx.beginPath();
      ctx.arc(screen.x, screen.y, pinRadius + padding, 0, Math.PI * 2);
      ctx.stroke();
    } else {
      const layout = chipLayout(hover.chip.kind, defLookup);
      const topLeft = toScreen(
        canvas,
        hover.chip.x - layout.width / 2 - HOVER_PADDING,
        hover.chip.y - layout.height / 2 - HOVER_PADDING,
      );
      const width = (layout.width + HOVER_PADDING * 2) * zoom;
      const height = (layout.height + HOVER_PADDING * 2) * zoom;
      const radius = 10 * zoom + padding;

      ctx.beginPath();
      roundedRect(ctx, topLeft.x, topLeft.y, width, height, radius);
      ctx.stroke();
    }

    ctx.restore();
  };

  const drawWires = (
    ctx: CanvasRenderingContext2D,
    canvas: HTMLCanvasElement,
    chips: ChipViewInst[],
    wires: WireView[],
    pinValues: Record<PinId, LogicValue>,
    pendingPinId: PinId | null,
    previewEnd: Point | null,
  ) => {
    const zoom = world.camera.zoom;

    ctx.save();
    ctx.setLineDash([]);

    for (const wire of wires) {
      const start = findPinAnchor(chips, wire.fromPin, defLookup);
      const end = findPinAnchor(chips, wire.toPin, defLookup);

      if (!start || !end) {
        continue;
      }

      const route = wireRoute(start, end).map((point) =>
        toScreen(canvas, point.x, point.y),
      );

      ctx.globalAlpha = wire.pending ? 0.5 : 1;
      ctx.lineWidth = wireWidth(pinValues[wire.fromPin], zoom);
      ctx.strokeStyle = valueColor(pinValues[wire.fromPin]);
      ctx.beginPath();
      traceRoundedPolyline(ctx, route, Math.max(2, 10 * zoom));
      ctx.stroke();
      ctx.globalAlpha = 1;
    }

    if (pendingPinId && previewEnd) {
      const start = findPinAnchor(chips, pendingPinId, defLookup);

      if (start) {
        const route = wireRoute(start, previewEnd).map((point) =>
          toScreen(canvas, point.x, point.y),
        );

        ctx.setLineDash([Math.max(2, 6 * zoom), Math.max(2, 4 * zoom)]);
        ctx.lineWidth = wireWidth(pinValues[pendingPinId], zoom);
        ctx.strokeStyle = toRgb(theme.accent);
        ctx.beginPath();
        traceRoundedPolyline(ctx, route, Math.max(2, 10 * zoom));
        ctx.stroke();
      }
    }

    ctx.restore();
  };

  const value = useMemo<CanvasContextValue>(
    () => ({
      clearCanvas,
      drawBackground,
      drawChips,
      drawWires,
    }),
    [clearCanvas, drawBackground, drawChips, drawWires, defLookup],
  );

  return (
    <CanvasContext.Provider value={value}>{children}</CanvasContext.Provider>
  );
};

const useCanvas = () => {
  const context = useContext(CanvasContext);
  if (!context) {
    throw new Error("useCanvas must be used within a CanvasProvider");
  }
  return context;
};

export { CanvasProvider, useCanvas };
