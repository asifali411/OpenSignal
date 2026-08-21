import { useEffect, useRef, useState } from "react";
import styles from "./Workspace.module.css";
import { useToast } from "../../providers/ToastProvider";
import { clearCanvas, drawBackground } from "../../../sim/render/canvas";
import { handleMouseMove } from "../../../sim/input/mouse";
import WorkspaceHeader from "./components/workspace-header/WorkspaceHeader";
import ChipTray from "./components/chip-tray/ChipTray";
import CircuitCanvas from "./components/circuit-canvas/CircuitCanvas";

const Workspace = () => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const trayRef = useRef<HTMLDivElement>(null);
  const { addToast } = useToast();

  const [openCategoryId, setOpenCategoryId] = useState<string | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;

    if (!canvas) {
      addToast("Error loading workspace", {
        variant: "error",
      });
      return;
    }

    const ctx = canvas.getContext("2d");

    if (!ctx) {
      addToast("Error loading workspace", {
        variant: "error",
      });
      return;
    }
    
    const resetCanvas = () => {
      clearCanvas(ctx, canvas.width, canvas.height);
      drawBackground(ctx, canvas.width, canvas.height);
    };

    const resizeCanvas = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;

      resetCanvas();
    };

    const mouseMove = (e: MouseEvent) => {
      handleMouseMove(e, canvas);
    };

    resizeCanvas();

    window.addEventListener("resize", resizeCanvas);
    window.addEventListener("mousemove", mouseMove);

    return () => {
      window.removeEventListener("resize", resizeCanvas);
      window.removeEventListener("mousemove", mouseMove);
    };
  }, [addToast]);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (trayRef.current && !trayRef.current.contains(event.target as Node)) {
        setOpenCategoryId(null);
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpenCategoryId(null);
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, []);

  return (
    <div className={styles.workspace}>
      <WorkspaceHeader />
      <CircuitCanvas canvasRef={canvasRef}/>
      <ChipTray 
        trayRef={trayRef}
        openCategoryId={openCategoryId}
        setOpenCategoryId={(id) => setOpenCategoryId(id)}
      />
    </div>
  );
};

export default Workspace;
