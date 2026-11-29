import { createContext, ReactNode, useContext, useMemo } from "react";
import { useWorld } from "../render/world";

interface ActionContextValue {
  moveCameraLeft: () => void;
  moveCameraRight: () => void;
  moveCameraUp: () => void;
  moveCameraDown: () => void;
  zoomIn: () => void;
  zoomOut: () => void;
}

const ActionContext = createContext<ActionContextValue | null>(null);

const ActionProvider = ({ children }: { children: ReactNode }) => {
  const { world } = useWorld();
  const PAN_SPEED = 5;
  const ZOOM_FACTOR = 1.01;

  const moveCameraLeft = () => {
    world.camera.x -= PAN_SPEED / world.camera.zoom;
  };

  const moveCameraRight = () => {
    world.camera.x += PAN_SPEED /world.camera.zoom;
  };

  const moveCameraUp = () => {
    world.camera.y -= PAN_SPEED / world.camera.zoom;
  };

  const moveCameraDown = () => {
    world.camera.y += PAN_SPEED / world.camera.zoom;
  };

  const zoomIn = () => {
    if (world.camera.zoom > 10) return;
    world.camera.zoom *= ZOOM_FACTOR;
  };

  const zoomOut = () => {
    if (world.camera.zoom < 0.01) return;
    world.camera.zoom /= ZOOM_FACTOR;
  };

  const value = useMemo<ActionContextValue>(
    () => ({
      moveCameraLeft,
      moveCameraRight,
      moveCameraUp,
      moveCameraDown,
      zoomIn,
      zoomOut,
    }),
    [
      moveCameraLeft,
      moveCameraRight,
      moveCameraUp,
      moveCameraDown,
      zoomIn,
      zoomOut,
    ],
  );

  return (
    <ActionContext.Provider value={value}>{children}</ActionContext.Provider>
  );
};

const useAction = () => {
  const context = useContext(ActionContext);

  if (!context) {
    throw new Error("useAction must be used within a ActionProvider");
  }

  return context;
};

export { ActionProvider, useAction };
