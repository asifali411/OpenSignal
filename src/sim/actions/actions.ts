import { World } from "../render/world";

const MOVE_SPEED = 5;
const ZOOM_FACTOR = 1.01;

export const actions = {
  moveCameraLeft() {
    World.camera.x -= MOVE_SPEED;
  },
  
  moveCameraRight() {
    World.camera.x += MOVE_SPEED;
  },

  moveCameraUp() {
    World.camera.y -= MOVE_SPEED;
  },

  moveCameraDown() {
    World.camera.y += MOVE_SPEED;
  },

  zoomIn() {
    World.camera.zoom *= ZOOM_FACTOR;
  },

  zoomOut() {
    World.camera.zoom /= ZOOM_FACTOR;
  },
};