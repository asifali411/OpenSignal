import { keyboard } from "../input/keyboard";
import { mouse } from "../input/mouse";
import { World } from "../render/world";
import { actions } from "./actions";

export function updateMovement(canvas: HTMLCanvasElement) {
  if (keyboard.isDown("a") || keyboard.isDown("ArrowLeft")) {
    actions.moveCameraLeft();
  }

  if (keyboard.isDown("d") || keyboard.isDown("ArrowRight")) {
    actions.moveCameraRight();
  }

  if (keyboard.isDown("w") || keyboard.isDown("ArrowUp")) {
    actions.moveCameraUp();
  }

  if (keyboard.isDown("s") || keyboard.isDown("ArrowDown")) {
    actions.moveCameraDown();
  }

  if (keyboard.isDown("+")) {
    actions.zoomIn();
  }

  if (keyboard.isDown("_")) {
    actions.zoomOut();
  }

  if (mouse.drag.active && mouse.drag.button === "left") {
    canvas.style.cursor = "move";
    World.camera.x = mouse.drag.startX - mouse.drag.deltaX / World.camera.zoom;
    World.camera.y = mouse.drag.startY - mouse.drag.deltaY / World.camera.zoom;
  } else {
    canvas.style.cursor = "default";
  }
}
