const World = {
  camera: {
    x: 0,
    y: 0,
    lastX: 0,
    lastY: 0,
    zoom: 1,
    isDragging: false,
  }
};

type Point = {
  x: number,
  y: number,
};

const toWorld = (canvas: HTMLCanvasElement, x: number, y: number): Point => {
  return {
    x: (x - canvas.width / 2) / World.camera.zoom + World.camera.x,
    y: (y - canvas.height / 2) / World.camera.zoom + World.camera.y,
  };
};

const toScreen = (canvas: HTMLCanvasElement, x: number, y: number): Point => {
  return {
    x: (x - World.camera.x) * World.camera.zoom + canvas.width / 2,
    y: (y - World.camera.y) * World.camera.zoom + canvas.height / 2,
  };
};

export {
  World,
  type Point,
  toWorld,
  toScreen,
};