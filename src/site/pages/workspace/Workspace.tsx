import { useEffect, useRef, useState } from "react";
import styles from "./Workspace.module.css";
import {
  CircuitBoard,
  Undo2,
  Redo2,
  Cpu,
  Settings,
  Info,
  Plus,
} from "lucide-react";
import { useToast } from "../../providers/ToastProvider";
import { drawBackground } from "../../../sim/render/canvas";

const Workspace = () => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const toast = useToast();

  const [chipName, setChipName] = useState("unnamed-chip");

  useEffect(() => {
    const canvas = canvasRef.current;

    if (!canvas) {
      toast.addToast("Error loading workspace", {
        variant: "error",
      });
      return;
    }

    const ctx = canvas.getContext("2d");

    if (!ctx) {
      toast.addToast("Error loading workspace", {
        variant: "error",
      });
      return;
    }

    const resizeCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;

      drawBackground(ctx, canvas.width, canvas.height);
    };

    resizeCanvas();

    window.addEventListener("resize", resizeCanvas);

    return () => {
      window.removeEventListener("resize", resizeCanvas);
    };
  }, [toast]);

  return (
    <div className={styles.workspace}>
      <header className={styles.topbar}>
        <div className={styles.topbar__brand}>
          <CircuitBoard
            strokeWidth={1.5}
            size={24}
            className={styles.topbar__brandIcon}
          />
          <span className={styles.topbar__brandName}>OpenSignal</span>
        </div>

        <form className={styles.topbar__chipNameForm}>
          <input
            className={styles.topbar__chipNameInput}
            type="text"
            value={chipName}
            onChange={(event) => setChipName(event.target.value)}
          />
        </form>

        <div className={styles.topbar__spacer} />

        <div className={styles.toolbar}>
          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Undo"
          >
            <Undo2 strokeWidth={1.5} size={18} />
          </button>

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Redo"
          >
            <Redo2 strokeWidth={1.5} size={18} />
          </button>

          <div className={styles.toolbar__divider} />

          <button type="button" className={styles.toolbar__btn}>
            <Plus strokeWidth={1.5} size={18} />
            <span>New chip</span>
          </button>

          <button
            type="button"
            className={`${styles.toolbar__btn} ${styles.toolbar__primaryBtn}`}
          >
            <Cpu strokeWidth={1.5} size={18} />
            <span>Save chip</span>
          </button>

          <div className={styles.toolbar__divider} />

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Settings"
          >
            <Settings strokeWidth={1.5} size={18} />
          </button>

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Info"
          >
            <Info strokeWidth={1.5} size={18} />
          </button>
        </div>
      </header>

      <main className={styles.canvasArea}>
        <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
      </main>

      <footer className={styles.chipTray} />
    </div>
  );
};

export default Workspace;
