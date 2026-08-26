import { createContext, ReactNode, useContext, useMemo } from "react";
import type { Grid } from "../../types/canvas";
import { useWorld } from "./world";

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
}

const CanvasContext = createContext<CanvasContextValue | null>(null);

const CanvasProvider = ({ children }: { children: ReactNode }) => {
  const { world, toScreen } = useWorld();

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
    ctx.fillStyle = "#7c78a8";
    ctx.strokeStyle = "#7c78a8";
    ctx.globalAlpha = 0.5;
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

  const value = useMemo<CanvasContextValue>(
    () => ({
      clearCanvas,
      drawBackground,
    }),
    [clearCanvas, drawBackground],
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
