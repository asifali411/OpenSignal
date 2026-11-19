import { useEffect, useRef } from "react";
import styles from "../../Workspace.module.css";
import { useToast } from "@/site/providers/ToastProvider";
import { keyboard } from "@/sim/input/keyboard";
import { mouse } from "@/sim/input/mouse";
import { useConfig } from "@/site/providers/ConfigProvider";
import { useCanvas } from "@/sim/render/canvas";
import { useMovement } from "@/sim/actions/movement";
import { useChips } from "@/sim/render/chips";
import { useWorld } from "@/sim/render/world";
import {
  findChipAt,
  findHoverTarget,
  findPinAt,
  findWireAt,
} from "@/sim/render/hit-test";
import { buildChipDefLookup } from "@/sim/render/chip-layout";

const CircuitCanvas = () => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { addToast } = useToast();
  const { config } = useConfig();
  const { clearCanvas, drawBackground, drawChips, drawWires } = useCanvas();
  const { updateMovement } = useMovement();
  const { world, toWorld } = useWorld();
  const {
    chips,
    wires,
    defs,
    pinValues,
    pendingPinId,
    openChip,
    removeChip,
    connectPin,
    disconnectWire,
    toggleInput,
  } = useChips();
  const chipsRef = useRef(chips);
  const wiresRef = useRef(wires);
  const defsRef = useRef(buildChipDefLookup(defs));
  const pinValuesRef = useRef(pinValues);
  const pendingPinIdRef = useRef(pendingPinId);
  const openChipRef = useRef(openChip);
  const removeChipRef = useRef(removeChip);
  const connectPinRef = useRef(connectPin);
  const disconnectWireRef = useRef(disconnectWire);
  const toggleInputRef = useRef(toggleInput);
  chipsRef.current = chips;
  wiresRef.current = wires;
  defsRef.current = buildChipDefLookup(defs);
  pinValuesRef.current = pinValues;
  pendingPinIdRef.current = pendingPinId;
  openChipRef.current = openChip;
  removeChipRef.current = removeChip;
  connectPinRef.current = connectPin;
  disconnectWireRef.current = disconnectWire;
  toggleInputRef.current = toggleInput;

  useEffect(() => {
    const canvas = canvasRef.current;

    if (!canvas) {
      addToast("Cannot load workspace", { variant: "error" });
      return;
    }

    const ctx = canvas.getContext("2d");

    if (!ctx) {
      addToast("Cannot load workspace", { variant: "error" });
      return;
    }

    if (!config) {
      addToast("Cannot load project configuration", { variant: "error" });
      return;
    }

    const resizeCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      resetCanvas();
    };

    const resetCanvas = () => {
      const mouseWorld = toWorld(canvas, mouse.position.x, mouse.position.y);
      const previewEnd = pendingPinIdRef.current ? mouseWorld : null;
      const hover = mouse.drag.active
        ? null
        : findHoverTarget(
            chipsRef.current,
            mouseWorld,
            10 / world.camera.zoom,
            defsRef.current,
          );

      if (!mouse.drag.active) {
        canvas.style.cursor = hover ? "pointer" : "default";
      }

      clearCanvas(ctx, canvas.width, canvas.height);
      drawBackground(ctx, canvas, config.pref.grid);
      drawWires(
        ctx,
        canvas,
        chipsRef.current,
        wiresRef.current,
        pinValuesRef.current,
        pendingPinIdRef.current,
        previewEnd,
      );
      drawChips(ctx, canvas, chipsRef.current, pinValuesRef.current, hover);
    };

    const handleCanvasDoubleClick = (event: MouseEvent) => {
      const rect = canvas.getBoundingClientRect();
      const point = toWorld(
        canvas,
        event.clientX - rect.left,
        event.clientY - rect.top,
      );
      const chipHit = findChipAt(chipsRef.current, point, defsRef.current);

      if (chipHit && typeof chipHit.kind !== "string") {
        void openChipRef.current(chipHit.kind.custom);
      }
    };

    const isEditableTarget = (target: EventTarget | null) => {
      const element = target as HTMLElement | null;

      return (
        !!element &&
        (element.tagName === "INPUT" ||
          element.tagName === "TEXTAREA" ||
          element.isContentEditable)
      );
    };

    const handleDeleteKey = (event: KeyboardEvent) => {
      if (event.key !== "Delete" && event.key !== "Backspace") {
        return;
      }

      if (event.repeat || mouse.drag.active || isEditableTarget(event.target)) {
        return;
      }

      const point = toWorld(canvas, mouse.position.x, mouse.position.y);
      const hover = findHoverTarget(
        chipsRef.current,
        point,
        10 / world.camera.zoom,
        defsRef.current,
      );

      if (!hover) {
        return;
      }

      event.preventDefault();
      void removeChipRef.current(hover.chip.id);
    };

    const handleCanvasClick = (event: MouseEvent) => {
      const rect = canvas.getBoundingClientRect();
      const x = event.clientX - rect.left;
      const y = event.clientY - rect.top;
      const moved = Math.hypot(x - mouse.drag.startX, y - mouse.drag.startY);

      if (moved > 5) {
        return;
      }

      const point = toWorld(canvas, x, y);
      const zoom = world.camera.zoom;
      const pinHit = findPinAt(
        chipsRef.current,
        point,
        10 / zoom,
        defsRef.current,
      );

      if (pinHit) {
        void connectPinRef.current(pinHit.pin.id);
        return;
      }

      const wireHit = findWireAt(
        chipsRef.current,
        wiresRef.current,
        point,
        6 / zoom,
        defsRef.current,
      );

      if (wireHit) {
        void disconnectWireRef.current(wireHit.id);
        return;
      }

      const chipHit = findChipAt(chipsRef.current, point, defsRef.current);

      if (chipHit && chipHit.kind === "in1") {
        void toggleInputRef.current(chipHit.id);
      }
    };

    resizeCanvas();

    window.addEventListener("resize", resizeCanvas);
    window.addEventListener("keydown", handleDeleteKey);
    canvas.addEventListener("click", handleCanvasClick);
    canvas.addEventListener("dblclick", handleCanvasDoubleClick);
    mouse.start(canvas);
    keyboard.start();

    let id: number;
    const update = (_: number) => {
      updateMovement(canvas);
      resetCanvas();

      id = requestAnimationFrame(update);
    };

    id = requestAnimationFrame(update);

    return () => {
      window.removeEventListener("resize", resizeCanvas);
      window.removeEventListener("keydown", handleDeleteKey);
      canvas.removeEventListener("click", handleCanvasClick);
      canvas.removeEventListener("dblclick", handleCanvasDoubleClick);
      mouse.stop();
      keyboard.stop();
      cancelAnimationFrame(id);
    };
  }, [addToast, drawChips, drawWires, drawBackground, clearCanvas]);

  return (
    <main className={styles.canvasArea}>
      <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
    </main>
  );
};

export default CircuitCanvas;
