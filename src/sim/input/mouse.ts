type MousePosition = {
  x: number;
  y: number;
  lastX: number;
  lastY: number;
};

type MouseButtons = {
  left: boolean;
  middle: boolean;
  right: boolean;
};

type MouseState = {
  position: MousePosition;
  buttons: MouseButtons;
};

let Mouse: MouseState = {
  position: {
    x: -100,
    y: -100,
    lastX: -100,
    lastY: -100,
  },
  buttons: {
    left: false,
    middle: false,
    right: false,
  },
};

const changeMouseProperty = (properties: Partial<MouseState>) => {
  Mouse = { ...Mouse, ...properties };
};

const handleMouseMove = (e: MouseEvent, canvas: HTMLCanvasElement) => {
  const mouseX = e.clientX - canvas.getBoundingClientRect().x;
  const mouseY = e.clientY - canvas.getBoundingClientRect().y;

  Mouse = {
    ...Mouse,
    position: {
      ...Mouse.position,
      x: mouseX,
      y: mouseY,
    },
  };
};

export { Mouse, changeMouseProperty, handleMouseMove };
