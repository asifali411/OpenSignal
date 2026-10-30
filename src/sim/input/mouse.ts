type MousePosition = {
  x: number;
  y: number;
};

type MouseButtons = {
  left: boolean;
  middle: boolean;
  right: boolean;
};

type MouseDrag = {
  active: boolean;
  button: "left" | "middle" | "right" | null;
  startX: number;
  startY: number;
  deltaX: number;
  deltaY: number;
};

class Mouse {
  position: MousePosition = {
    x: 0,
    y: 0,
  };

  buttons: MouseButtons = {
    left: false,
    middle: false,
    right: false,
  };

  drag: MouseDrag = {
    active: false,
    button: null,
    startX: 0,
    startY: 0,
    deltaX: 0,
    deltaY: 0,
  };

  private canvas: HTMLCanvasElement | null = null;

  private getButton = (button: number): keyof MouseButtons | null => {
    switch (button) {
      case 0:
        return "left";
      case 1:
        return "middle";
      case 2:
        return "right";
      default:
        return null;
    }
  };

  private onMouseMove = (e: MouseEvent) => {
    if (!this.canvas) return;

    const rect = this.canvas.getBoundingClientRect();
    const DRAG_THRESHOLD = 5;

    this.position.x = e.clientX - rect.left;
    this.position.y = e.clientY - rect.top;

    if (!this.drag.button) return;

    const deltaX = this.position.x - this.drag.startX;
    const deltaY = this.position.y - this.drag.startY;

    const squaredDistance = deltaX * deltaX + deltaY * deltaY;

    if (!this.drag.active && squaredDistance > DRAG_THRESHOLD * DRAG_THRESHOLD) {
      this.drag.active = true;
    }

    if (this.drag.active) {
      this.drag.deltaX = deltaX;
      this.drag.deltaY = deltaY;
    }
  };

  private onMouseDown = (e: MouseEvent) => {
    const button = this.getButton(e.button);

    if (!button || !this.canvas) return;

    if (button === "middle") {
      e.preventDefault();
    }

    const rect = this.canvas.getBoundingClientRect();

    this.position.x = e.clientX - rect.left;
    this.position.y = e.clientY - rect.top;

    this.buttons[button] = true;

    this.drag = {
      active: false,
      button,
      startX: this.position.x,
      startY: this.position.y,
      deltaX: 0,
      deltaY: 0,
    };
  };

  private onMouseUp = (e: MouseEvent) => {
    const button = this.getButton(e.button);

    if (!button) return;

    this.buttons[button] = false;

    if (this.drag.button === button) {
      this.drag.active = false;
      this.drag.button = null;
    }
  };

  start(canvas: HTMLCanvasElement) {
    this.canvas = canvas;

    canvas.addEventListener("mousedown", this.onMouseDown);
    window.addEventListener("mousemove", this.onMouseMove);
    window.addEventListener("mouseup", this.onMouseUp);
  }

  stop() {
    if (!this.canvas) return;

    this.canvas.removeEventListener("mousedown", this.onMouseDown);
    window.removeEventListener("mousemove", this.onMouseMove);
    window.removeEventListener("mouseup", this.onMouseUp);

    this.canvas = null;
  }
}

export const mouse = new Mouse();
