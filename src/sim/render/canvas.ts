import { toScreen, World } from "./world";

const clearCanvas = (ctx: CanvasRenderingContext2D, width: number, height: number) => {
  ctx.clearRect(0, 0, width, height);
};

const drawBackground = (ctx: CanvasRenderingContext2D, canvas: HTMLCanvasElement) => {
  ctx.fillStyle = "#7c78a8";
  ctx.globalAlpha = 0.5;
  drawDotGrid(ctx, canvas);
  ctx.globalAlpha = 1;
};

const drawDotGrid = (
  ctx: CanvasRenderingContext2D,
  canvas: HTMLCanvasElement,
) => {
  const gridSize = 50;

  const topLeft = {
    x: World.camera.x - canvas.width / (2 * World.camera.zoom),
    y: World.camera.y - canvas.height / (2 * World.camera.zoom),
  };

  const bottomRight = {
    x: World.camera.x + canvas.width / (2 * World.camera.zoom),
    y: World.camera.y + canvas.height / (2 * World.camera.zoom),
  };

  const startX = Math.floor(topLeft.x / gridSize) * gridSize;
  const startY = Math.floor(topLeft.y / gridSize) * gridSize;

  for (let worldX = startX; worldX <= bottomRight.x; worldX += gridSize) {
    for (let worldY = startY; worldY <= bottomRight.y; worldY += gridSize) {
      const screen = toScreen(
        canvas,
        worldX,
        worldY,
      );

      ctx.beginPath();
      ctx.arc(screen.x, screen.y, 1, 0, Math.PI * 2);
      ctx.fill();
    }
  }
};

export {
  clearCanvas,
  drawBackground,
};