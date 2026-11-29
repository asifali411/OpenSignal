import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useMemo,
  useRef,
} from "react";
import type { ChipInstId } from "../../types/protocol";
import { useWorld } from "../render/world";
import { useChips } from "../render/chips";
import { buildChipDefLookup } from "../render/chip-layout";
import { findChipAt } from "../render/hit-test";
import { useAction } from "../actions/actions";
import { keyboard } from "../input/keyboard";
import { mouse } from "../input/mouse";

interface MovementContextValue {
  updateMovement: (canvas: HTMLCanvasElement) => void;
}

const MovementContext = createContext<MovementContextValue | null>(null);

const MovementProvider = ({ children }: { children: ReactNode }) => {
  const { world, toWorld } = useWorld();
  const { chips, defs, moveChip } = useChips();
  const {
    moveCameraLeft,
    moveCameraRight,
    moveCameraUp,
    moveCameraDown,
    zoomIn,
    zoomOut,
  } = useAction();
  const defLookup = useMemo(() => buildChipDefLookup(defs), [defs]);
  const chipsRef = useRef(chips);
  const defLookupRef = useRef(defLookup);
  const moveChipRef = useRef(moveChip);
  chipsRef.current = chips;
  defLookupRef.current = defLookup;
  moveChipRef.current = moveChip;

  const movementBindings = {
    moveLeft: [["keya"], ["arrowleft"]],
    moveRight: [["keyd"], ["arrowright"]],
    moveUp: [["keyw"], ["arrowup"]],
    moveDown: [["keys"], ["arrowdown"]],
    zoomIn: [
      ["shiftleft", "equal"],
      ["shiftright", "equal"],
    ],
    zoomOut: [
      ["shiftleft", "minus"],
      ["shiftright", "minus"],
    ],
  };

  const movementActions = {
    moveLeft: moveCameraLeft,
    moveRight: moveCameraRight,
    moveUp: moveCameraUp,
    moveDown: moveCameraDown,
    zoomIn,
    zoomOut,
  };

  const panStart = useRef<{ x: number; y: number } | null>(null);
  const chipDrag = useRef<{
    id: ChipInstId;
    offsetX: number;
    offsetY: number;
  } | null>(null);

  const updateMovement = useCallback(
    (canvas: HTMLCanvasElement) => {
      for (const [action, keys] of Object.entries(movementBindings)) {

        const isPressed = keys.some((key) =>
          key.every((k) => keyboard.isDown(k))
        );

        if (isPressed) {
          movementActions[action as keyof typeof movementActions]();
        }
      }

      const isLeftDrag = mouse.drag.active && mouse.drag.button === "left";

      if (isLeftDrag && !chipDrag.current && !panStart.current) {
        const start = toWorld(canvas, mouse.drag.startX, mouse.drag.startY);
        const chip = findChipAt(
          chipsRef.current,
          start,
          defLookupRef.current,
        );

        if (chip) {
          chipDrag.current = {
            id: chip.id,
            offsetX: chip.x - start.x,
            offsetY: chip.y - start.y,
          };
        }
      }

      if (chipDrag.current && isLeftDrag) {
        const current = toWorld(canvas, mouse.position.x, mouse.position.y);

        moveChipRef.current(
          chipDrag.current.id,
          current.x + chipDrag.current.offsetX,
          current.y + chipDrag.current.offsetY,
        );

        panStart.current = null;
        canvas.style.cursor = "grabbing";
        return;
      }

      chipDrag.current = null;

      const isPanning =
        mouse.drag.active &&
        (mouse.drag.button === "left" || mouse.drag.button === "middle");

      if (isPanning) {
        if (!panStart.current) {
          panStart.current = { x: world.camera.x, y: world.camera.y };
        }

        world.camera.x =
          panStart.current.x - mouse.drag.deltaX / world.camera.zoom;
        world.camera.y =
          panStart.current.y - mouse.drag.deltaY / world.camera.zoom;
        canvas.style.cursor = "grabbing";
      } else {
        panStart.current = null;
        canvas.style.cursor = "default";
      }
    },
    [movementActions],
  );

  const value = useMemo<MovementContextValue>(
    () => ({
      updateMovement,
    }),
    [updateMovement],
  );

  return (
    <MovementContext.Provider value={value}>
      {children}
    </MovementContext.Provider>
  );
};

const useMovement = () => {
  const context = useContext(MovementContext);
  if (!context) {
    throw new Error("useMovement must be used within a MovementProvider");
  }
  return context;
};

export { MovementProvider, useMovement };
