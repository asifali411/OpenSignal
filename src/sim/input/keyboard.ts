type Key = string;

class Keyboard {
  private pressed = new Set<Key>();

  private onKeyDown = (e: KeyboardEvent) => {
    this.pressed.add(e.code.toLowerCase());
  };

  private onKeyUp = (e: KeyboardEvent) => {
    this.pressed.delete(e.code.toLowerCase());
  };

  private onBlur = () => {
    this.pressed.clear();
  };

  start() {
    window.addEventListener("keydown", this.onKeyDown);
    window.addEventListener("keyup", this.onKeyUp);
    window.addEventListener("blur", this.onBlur);
  }

  stop() {
    window.removeEventListener("keydown", this.onKeyDown);
    window.removeEventListener("keyup", this.onKeyUp);
    window.removeEventListener("blur", this.onBlur);

    this.pressed.clear();
  }

  isDown(key: Key) {
    return this.pressed.has(key.toLowerCase());
  }
}

export const keyboard = new Keyboard();
