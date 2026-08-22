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

const handleMouseDown = (e: MouseEvent) => {
  switch (e.button) {
    case 0:
      Mouse.buttons.left = true;
      break;
    case 1:
      Mouse.buttons.middle = true;
      break;
    case 2:
      Mouse.buttons.right = true;
      break;
  }
};

const handleMouseUp = () => {
  Mouse.buttons.left = false;
  Mouse.buttons.middle = false;
  Mouse.buttons.right = false;
};

export {
  Mouse,
  changeMouseProperty,
  handleMouseMove,
  handleMouseDown,
  handleMouseUp,
};
