import { useEffect, useRef } from "react";
import styles from "../../Workspace.module.css";
import { useToast } from "../../../../providers/ToastProvider";
import { clearCanvas, drawBackground } from "../../../../../sim/render/canvas";

const CircuitCanvas = () => {

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { addToast } = useToast();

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

    const resetCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      clearCanvas(ctx, canvas.width, canvas.height);
      drawBackground(ctx, canvas.width, canvas.height);
    };

    resetCanvas();

    window.addEventListener("resize", resetCanvas);
    return () => {
      window.removeEventListener("resize", resetCanvas);
    };
  }, [addToast]);

  return (
    <main className={styles.canvasArea}>
      <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
    </main>
  );
};

export default CircuitCanvas;