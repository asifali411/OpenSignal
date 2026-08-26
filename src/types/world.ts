type World = {
  camera: {
    x: number;
    y: number;
    lastX: number;
    lastY: number;
    zoom: number;
  };
};

type Point = {
  x: number;
  y: number;
};

export { type World, type Point };
