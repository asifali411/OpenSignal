import {
  ArrowLeft,
  CircuitBoard,
  Cpu,
  Info,
  Pause,
  Play,
  Plus,
  Redo2,
  Settings,
  StepForward,
  Undo2,
} from "lucide-react";
import styles from "../../Workspace.module.css";
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useChips } from "@/sim/render/chips";

const WorkspaceHeader = () => {

  const navigate = useNavigate();
  const [chipName, setChipName] = useState("unnamed-chip");
  const [speed, setSpeed] = useState(5);
  const { saveChip, openDef, closeChip, simState, setSimSpeed, stepSim } =
    useChips();

  const handleSaveChip = () => {
    void saveChip(chipName);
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

  return (
    <header className={styles.topbar}>
      <div className={styles.topbar__brand} onClick={() => navigate("/")}>
        <CircuitBoard
          strokeWidth={1.5}
          size={24}
          className={styles.topbar__brandIcon}
        />
        <span className={styles.topbar__brandName}>OpenSignal</span>
      </div>

      {openDef && (
        <button
          type="button"
          className={styles.toolbar__btn}
          onClick={() => void closeChip()}
        >
          <ArrowLeft strokeWidth={1.5} size={18} />
          <span>{openDef.name}</span>
        </button>
      )}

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

        <div className={styles.speedControlWrapper}>
          <select
            id="clock-speed-control"
            className={styles.toolbar__speed}
            value={speed}
            title="Simulation speed (ticks per second)"
            onChange={(event) => handleSpeedChange(Number(event.target.value))}
          >
            {[1, 5, 10, 20, 50].map((value) => (
              <option key={value} value={value}>
                {value} tps
              </option>
            ))}
          </select>
        </div>

        <div className={styles.toolbar__divider} />

        <button type="button" className={styles.toolbar__iconBtn} title="Undo">
          <Undo2 strokeWidth={1.5} size={18} />
        </button>

        <button type="button" className={styles.toolbar__iconBtn} title="Redo">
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

        <button type="button" className={styles.toolbar__iconBtn} title="Info">
          <Info strokeWidth={1.5} size={18} />
        </button>
      </div>
    </header>
  );
};

export default WorkspaceHeader;