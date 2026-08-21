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
  ChevronUp,
  MoreHorizontal,
} from "lucide-react";
import { useToast } from "../../providers/ToastProvider";
import { clearCanvas, drawBackground } from "../../../sim/render/canvas";
import { ChipTrayItem, DEFAULT_TRAY_CATEGORIES } from "./default";
import { handleMouseMove } from "../../../sim/input/mouse";

const Workspace = () => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const trayRef = useRef<HTMLDivElement>(null);
  const { addToast } = useToast();

  const [chipName, setChipName] = useState("unnamed-chip");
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

  const toggleCategory = (id: string) => {
    setOpenCategoryId((current) => (current === id ? null : id));
  };

  const handleItemSelect = (_categoryLabel: string, item: ChipTrayItem) => {
    // TODO: wire this into placement-on-canvas logic
    addToast(`${item.name} selected`, { variant: "info" });
    setOpenCategoryId(null);
  };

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

      <footer className={styles.chipTray} ref={trayRef}>
        <button type="button" className={styles.chipTray__categoryBtn}><MoreHorizontal /></button>
        {DEFAULT_TRAY_CATEGORIES.map((category) => {
          const isOpen = openCategoryId === category.id;

          return (
            <div key={category.id} className={styles.chipTray__group}>
              {isOpen && (
                <div className={styles.chipTray__dropdown} role="menu">
                  {category.items.length === 0 ? (
                    <div className={styles.chipTray__dropdownEmpty}>
                      No chips saved yet
                    </div>
                  ) : (
                    category.items.map((item) => (
                      <button
                        key={item.name}
                        type="button"
                        role="menuitem"
                        className={styles.chipTray__dropdownItem}
                        onClick={() => handleItemSelect(category.label, item)}
                      >
                        {item.name}
                      </button>
                    ))
                  )}
                </div>
              )}

              <button
                type="button"
                className={`${styles.chipTray__categoryBtn} ${
                  isOpen ? styles.chipTray__categoryBtnActive : ""
                }`}
                aria-expanded={isOpen}
                onClick={() => toggleCategory(category.id)}
              >
                <span>{category.label}</span>
                <ChevronUp
                  strokeWidth={1.5}
                  size={14}
                  className={`${styles.chipTray__chevron} ${
                    isOpen ? styles.chipTray__chevronOpen : ""
                  }`}
                />
              </button>
            </div>
          );
        })}
      </footer>
    </div>
  );
};

export default Workspace;
