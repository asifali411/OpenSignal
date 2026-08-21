const clearCanvas = (ctx: CanvasRenderingContext2D, width: number, height: number) => {
  ctx.clearRect(0, 0, width, height);
};

const drawBackground = (ctx: CanvasRenderingContext2D, width: number, height: number) => {
  ctx.fillStyle = "#7c78a8";
  ctx.globalAlpha = 0.5;
  drawDotGrid(ctx, width, height);
  ctx.globalAlpha = 1;
};

const drawDotGrid = (ctx: CanvasRenderingContext2D, width: number, height: number) => {
  for (let i = 0; i < width; i += 50) {
    for (let j = 0; j < height; j += 50) {
      ctx.beginPath();
      ctx.arc(i, j, 1, 0, Math.PI * 2);
      ctx.fill();
    }
  }
};

export {
  clearCanvas,
  drawBackground,
};