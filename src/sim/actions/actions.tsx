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
  const { world, changeWorld } = useWorld();
  const PAN_SPEED = 5;
  const ZOOM_FACTOR = 1.01;

  const moveCameraLeft = () => {
    changeWorld({
      camera: {
        ...world.camera,
        x: world.camera.x - PAN_SPEED,
      },
    });
  };

  const moveCameraRight = () => {
    changeWorld({
      camera: {
        ...world.camera,
        x: world.camera.x + PAN_SPEED,
      },
    });
  };

  const moveCameraUp = () => {
    changeWorld({
      camera: {
        ...world.camera,
        y: world.camera.y - PAN_SPEED,
      },
    });
  };

  const moveCameraDown = () => {
    changeWorld({
      camera: {
        ...world.camera,
        y: world.camera.y + PAN_SPEED,
      },
    });
  };

  const zoomIn = () => {
    if (world.camera.zoom > 10) return;
    changeWorld({
      camera: {
        ...world.camera,
        zoom: world.camera.zoom * ZOOM_FACTOR,
      },
    });
  };

  const zoomOut = () => {
    if (world.camera.zoom < 0.01) return;
    changeWorld({
      camera: {
        ...world.camera,
        zoom: world.camera.zoom / ZOOM_FACTOR,
      },
    });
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
