import {
  ChevronDown,
  CircuitBoard,
  Cpu,
  Info,
  Pause,
  Play,
  Plus,
  Redo2,
  Save,
  Settings,
  StepForward,
  Undo2,
} from "lucide-react";
import styles from "../../Workspace.module.css";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useChips } from "@/sim/render/chips";
import { ConfirmDialog } from "@/site/components/dialog/confirm-dialog/ConfirmDialog";

const SPEED_OPTIONS = [1, 5, 10, 20, 50];

const WorkspaceHeader = () => {

  const navigate = useNavigate();
  const [chipName, setChipName] = useState("unnamed-chip");
  const [speed, setSpeed] = useState(5);
  const [speedMenuOpen, setSpeedMenuOpen] = useState(false);
  const [confirmNewChip, setConfirmNewChip] = useState(false);
  const speedRef = useRef<HTMLDivElement>(null);
  const {
    newChip,
    saveChip,
    saveProject,
    openDef,
    simState,
    setSimSpeed,
    stepSim,
    undo,
    redo,
    canUndo,
    canRedo,
  } = useChips();

  const handleSaveChip = () => {
    void saveChip(chipName);
  };

  const handleNewChip = async () => {
    setConfirmNewChip(false);
    await newChip();
    setChipName("unnamed-chip");
  };

  const toggleRunning = () => {
    void setSimSpeed(simState.running ? 0 : speed);
  };

  const handleSpeedChange = (ticksPerSecond: number) => {
    setSpeed(ticksPerSecond);

    if (simState.running) {
      void setSimSpeed(ticksPerSecond);
    }
  };

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        speedRef.current &&
        !speedRef.current.contains(event.target as Node)
      ) {
        setSpeedMenuOpen(false);
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSpeedMenuOpen(false);
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, []);

  return (
    <>
      <header className={styles.topbar}>
        <div className={styles.topbar__brand} onClick={() => navigate("/")}>
          <CircuitBoard
            strokeWidth={1.5}
            size={24}
            className={styles.topbar__brandIcon}
          />
          <span className={styles.topbar__brandName}>OpenSignal</span>
        </div>

        <div className={styles.crumb} />

        <form onSubmit={(event) => event.preventDefault()}>
          <input
            className={styles.topbar__chipNameInput}
            type="text"
            value={openDef ? openDef.name : chipName}
            onChange={(event) => setChipName(event.target.value)}
          />
        </form>

        <div className={styles.topbar__spacer} />

        <div className={styles.toolbar}>
          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title={simState.running ? "Pause simulation" : "Run simulation"}
            onClick={toggleRunning}
          >
            {simState.running ? (
              <Pause strokeWidth={1.5} size={18} />
            ) : (
              <Play strokeWidth={1.5} size={18} />
            )}
          </button>

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Step one tick"
            onClick={() => void stepSim(1)}
          >
            <StepForward strokeWidth={1.5} size={18} />
          </button>

          <div className={styles.speedControlWrapper} ref={speedRef}>
            <button
              type="button"
              className={`${styles.chipTray__categoryBtn} ${
                speedMenuOpen ? styles.chipTray__categoryBtnActive : ""
              }`}
              aria-expanded={speedMenuOpen}
              title="Simulation speed (ticks per second)"
              onClick={() => setSpeedMenuOpen(!speedMenuOpen)}
            >
              <span>{speed} tps</span>
              <ChevronDown
                strokeWidth={1.5}
                size={14}
                className={`${styles.chipTray__chevron} ${
                  speedMenuOpen ? styles.chipTray__chevronOpen : ""
                }`}
              />
            </button>

            {speedMenuOpen && (
              <div className={styles.speedControl__dropdown} role="menu">
                {SPEED_OPTIONS.map((value) => (
                  <button
                    key={value}
                    type="button"
                    role="menuitem"
                    className={`${styles.chipTray__dropdownItem} ${
                      value === speed ? styles.chipTray__dropdownItemActive : ""
                    }`}
                    onClick={() => {
                      handleSpeedChange(value);
                      setSpeedMenuOpen(false);
                    }}
                  >
                    {value} tps
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className={styles.toolbar__divider} />

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Undo (Ctrl+Z)"
            disabled={!canUndo}
            onClick={() => void undo()}
          >
            <Undo2 strokeWidth={1.5} size={18} />
          </button>

          <button
            type="button"
            className={styles.toolbar__iconBtn}
            title="Redo (Ctrl+Shift+Z)"
            disabled={!canRedo}
            onClick={() => void redo()}
          >
            <Redo2 strokeWidth={1.5} size={18} />
          </button>

          <div className={styles.toolbar__divider} />

          <button
            type="button"
            className={styles.toolbar__btn}
            onClick={() => void saveProject()}
          >
            <Save strokeWidth={1.5} size={18} />
            <span>Save</span>
          </button>

          <button
            type="button"
            className={styles.toolbar__btn}
            onClick={() => setConfirmNewChip(true)}
          >
            <Plus strokeWidth={1.5} size={18} />
            <span>New chip</span>
          </button>

          <button
            type="button"
            className={`${styles.toolbar__btn} ${styles.toolbar__primaryBtn}`}
            onClick={handleSaveChip}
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

      <ConfirmDialog
        isOpen={confirmNewChip}
        title="Start a new chip?"
        description="This clears the current canvas so you can design a new chip from a blank slate. Existing saved chips are kept."
        confirmText="New chip"
        cancelText="Cancel"
        onConfirm={() => void handleNewChip()}
        onCancel={() => setConfirmNewChip(false)}
      />
    </>
  );
};

export default WorkspaceHeader;
