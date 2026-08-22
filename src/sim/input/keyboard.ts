type Key = string;

class Keyboard {
  private pressed = new Set<Key>();

  private onKeyDown = (e: KeyboardEvent) => {
    this.pressed.add(e.key.toLowerCase());
  };

  private onKeyUp = (e: KeyboardEvent) => {
    this.pressed.delete(e.key.toLowerCase());
  };

  start() {
    window.addEventListener("keydown", this.onKeyDown);
    window.addEventListener("keyup", this.onKeyUp);
  }

  stop() {
    window.removeEventListener("keydown", this.onKeyDown);
    window.removeEventListener("keyup", this.onKeyUp);
  }

  isDown(key: Key) {
    return this.pressed.has(key.toLowerCase());
  }
}

export const keyboard = new Keyboard();
