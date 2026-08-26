import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useMemo,
} from "react";
import { useWorld } from "../render/world";
import { useAction } from "../actions/actions";
import { keyboard } from "../input/keyboard";
import { mouse } from "../input/mouse";

interface MovementContextValue {
  updateMovement: (canvas: HTMLCanvasElement) => void;
}

const MovementContext = createContext<MovementContextValue | null>(null);

const MovementProvider = ({ children }: { children: ReactNode }) => {
  const { world } = useWorld();
  const {
    moveCameraLeft,
    moveCameraRight,
    moveCameraUp,
    moveCameraDown,
    zoomIn,
    zoomOut,
  } = useAction();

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

      if (mouse.drag.active && mouse.drag.button === "left") {
        canvas.style.cursor = "move";
        world.camera.x =
          mouse.drag.startX - mouse.drag.deltaX / world.camera.zoom;
        world.camera.y =
          mouse.drag.startY - mouse.drag.deltaY / world.camera.zoom;
      } else {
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
