import { useEffect, useRef } from "react";
import styles from "../../Workspace.module.css";
import { useToast } from "@/site/providers/ToastProvider";
import { keyboard } from "@/sim/input/keyboard";
import { mouse } from "@/sim/input/mouse";
import { useConfig } from "@/site/providers/ConfigProvider";
import { useCanvas } from "@/sim/render/canvas";
import { useMovement } from "@/sim/actions/movement";
import { useChips } from "@/sim/render/chips";

const CircuitCanvas = () => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { addToast } = useToast();
  const { config } = useConfig();
  const { clearCanvas, drawBackground, drawChips } = useCanvas();
  const { updateMovement } = useMovement();
  const { chips } = useChips();
  const chipsRef = useRef(chips);
  chipsRef.current = chips;

  useEffect(() => {
    const canvas = canvasRef.current;

    if (!canvas) {
      addToast("Cannot load workspace", { variant: "error" });
      return;
    }

    const ctx = canvas.getContext("2d");

    if (!ctx) {
      addToast("Cannot load workspace", { variant: "error" });
      return;
    }

    if (!config) {
      addToast("Cannot load project configuration", { variant: "error" });
      return;
    }

    const resizeCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      resetCanvas();
    };

    const resetCanvas = () => {
      clearCanvas(ctx, canvas.width, canvas.height);
      drawBackground(ctx, canvas, config.pref.grid);
      drawChips(ctx, canvas, chipsRef.current);
    };

    resizeCanvas();

    window.addEventListener("resize", resizeCanvas);
    mouse.start(canvas);
    keyboard.start();

    let id: number;
    const update = (_: number) => {
      updateMovement(canvas);
      resetCanvas();

      id = requestAnimationFrame(update);
    };

    id = requestAnimationFrame(update);

    return () => {
      window.removeEventListener("resize", resizeCanvas);
      mouse.stop();
      keyboard.stop();
      cancelAnimationFrame(id);
    };
  }, [addToast]);

  return (
    <main className={styles.canvasArea}>
      <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
    </main>
  );
};

export default CircuitCanvas;
