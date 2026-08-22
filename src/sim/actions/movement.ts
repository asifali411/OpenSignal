import { keyboard } from "../input/keyboard";
import { actions } from "./actions";

export function updateMovement() {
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
}
