import { createContext, ReactNode, useContext, useMemo, useState } from "react";
import type { Point, World } from "../../types/world";

interface WorldContextValue {
  world: World;
  changeWorld: (updates: Partial<World>) => void;
  toWorld: (canvas: HTMLCanvasElement, x: number, y: number) => Point;
  toScreen: (canvas: HTMLCanvasElement, x: number, y: number) => Point;
}

const WorldContext = createContext<WorldContextValue | null>(null);

const WorldProvider = ({ children }: { children: ReactNode }) => {
  const [world, setWorld] = useState<World>({
    camera: {
      x: 0,
      y: 0,
      lastX: 0,
      lastY: 0,
      zoom: 1,
    },
  });

  const changeWorld = (updates: Partial<World>) => {
    setWorld((prev) => ({
      ...prev,
      ...updates,
    }));
  };

  const toWorld = (canvas: HTMLCanvasElement, x: number, y: number): Point => {
    return {
      x: (x - canvas.width / 2) / world.camera.zoom + world.camera.x,
      y: (y - canvas.height / 2) / world.camera.zoom + world.camera.y,
    };
  };

  const toScreen = (canvas: HTMLCanvasElement, x: number, y: number): Point => {
    return {
      x: (x - world.camera.x) * world.camera.zoom + canvas.width / 2,
      y: (y - world.camera.y) * world.camera.zoom + canvas.height / 2,
    };
  };

  const value = useMemo<WorldContextValue>(
    () => ({
      world,
      changeWorld,
      toWorld,
      toScreen,
    }),
    [world, changeWorld, toWorld, toScreen],
  );

  return (
    <WorldContext.Provider value={value}>{children}</WorldContext.Provider>
  );
};

const useWorld = () => {
  const context = useContext(WorldContext);

  if (!context) {
    throw new Error("useWorld must be used within a WorldProvider");
  }

  return context;
};

export { WorldProvider, useWorld };
