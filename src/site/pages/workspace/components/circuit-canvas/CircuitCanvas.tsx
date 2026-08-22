import { useEffect, useRef } from "react";
import styles from "../../Workspace.module.css";
import { useToast } from "@/site/providers/ToastProvider";
import { clearCanvas, drawBackground } from "@/sim/render/canvas";
import { handleMouseDown, handleMouseMove, handleMouseUp } from "@/sim/input/mouse";
import { handleKeyDown } from "@/sim/input/keyboard";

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

    const mouseMove = (e: MouseEvent) => {
      handleMouseMove(e, canvas);
    };
    
    const mouseDown = (e: MouseEvent) => {
      handleMouseDown(e);
    };

    const mouseUp = (_: MouseEvent) => {
      handleMouseUp();
    };

    const keyDown = (e: KeyboardEvent) => {
      handleKeyDown(e);
    };

    resetCanvas();

    window.addEventListener("resize", resetCanvas);
    window.addEventListener("keydown", keyDown);
    canvas.addEventListener("mousemove", mouseMove);
    canvas.addEventListener("mousedown", mouseDown);
    canvas.addEventListener("mouseup", mouseUp);

    return () => {
      window.removeEventListener("resize", resetCanvas);
      window.removeEventListener("keydown", keyDown);
      canvas.removeEventListener("mousemove", mouseMove);
      canvas.removeEventListener("mousedown", mouseDown);
      canvas.removeEventListener("mouseup", mouseUp);
    };
  }, [addToast]);

  return (
    <main className={styles.canvasArea}>
      <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
    </main>
  );
};

export default CircuitCanvas;