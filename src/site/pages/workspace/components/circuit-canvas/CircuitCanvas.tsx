import { useEffect, useRef } from "react";
import styles from "../../Workspace.module.css";
import { useToast } from "@/site/providers/ToastProvider";
import { clearCanvas, drawBackground } from "@/sim/render/canvas";
import { handleMouseDown, handleMouseMove, handleMouseUp } from "@/sim/input/mouse";
import { keyboard } from "@/sim/input/keyboard";
import { updateMovement } from "@/sim/actions/movement";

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

    const resizeCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      resetCanvas();
    }

    const resetCanvas = () => {
      clearCanvas(ctx, canvas.width, canvas.height);
      drawBackground(ctx, canvas);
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

    resizeCanvas();

    window.addEventListener("resize", resizeCanvas);
    canvas.addEventListener("mousemove", mouseMove);
    canvas.addEventListener("mousedown", mouseDown);
    canvas.addEventListener("mouseup", mouseUp);
    keyboard.start();

    let id: number;
    const update = (_: number) => {
      updateMovement();
      resetCanvas();

      id = requestAnimationFrame(update);
    };

    id = requestAnimationFrame(update);

    return () => {
      window.removeEventListener("resize", resizeCanvas);
      canvas.removeEventListener("mousemove", mouseMove);
      canvas.removeEventListener("mousedown", mouseDown);
      canvas.removeEventListener("mouseup", mouseUp);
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