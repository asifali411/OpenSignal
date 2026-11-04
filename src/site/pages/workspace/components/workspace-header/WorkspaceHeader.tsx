import {
  ArrowLeft,
  CircuitBoard,
  Cpu,
  Info,
  Plus,
  Redo2,
  Settings,
  Undo2,
} from "lucide-react";
import styles from "../../Workspace.module.css";
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useChips } from "@/sim/render/chips";

const WorkspaceHeader = () => {

  const navigate = useNavigate();
  const [chipName, setChipName] = useState("unnamed-chip");
  const { saveChip, openDef, closeChip } = useChips();

  const handleSaveChip = () => {
    void saveChip(chipName);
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