type Key = string;

const isEditableTarget = (target: EventTarget | null) => {
  const element = target as HTMLElement | null;

  return (
    !!element &&
    (element.tagName === "INPUT" ||
      element.tagName === "TEXTAREA" ||
      element.isContentEditable)
  );
};

class Keyboard {
  private pressed = new Set<Key>();

  private onKeyDown = (e: KeyboardEvent) => {
    if (isEditableTarget(e.target)) {
      return;
    }

    this.pressed.add(e.code.toLowerCase());
  };

  private onKeyUp = (e: KeyboardEvent) => {
    this.pressed.delete(e.code.toLowerCase());
  };

  private onFocusIn = (e: FocusEvent) => {
    if (isEditableTarget(e.target)) {
      this.pressed.clear();
    }
  };

  private onBlur = () => {
    this.pressed.clear();
  };

  start() {
    window.addEventListener("keydown", this.onKeyDown);
    window.addEventListener("keyup", this.onKeyUp);
    document.addEventListener("focusin", this.onFocusIn);
    window.addEventListener("blur", this.onBlur);
  }

  stop() {
    window.removeEventListener("keydown", this.onKeyDown);
    window.removeEventListener("keyup", this.onKeyUp);
    document.removeEventListener("focusin", this.onFocusIn);
    window.removeEventListener("blur", this.onBlur);

    this.pressed.clear();
  }

  isDown(key: Key) {
    return this.pressed.has(key.toLowerCase());
  }
}

export const keyboard = new Keyboard();
