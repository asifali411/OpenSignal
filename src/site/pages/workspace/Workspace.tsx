import styles from "./Workspace.module.css";
import { CircuitBoard, Undo2, Redo2, Cpu, Settings, Info, Plus } from "lucide-react";

const Workspace = () => {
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
            value="unnamed-chip"
          />
        </form>

        <div className={styles.topbar__spacer} />

        <div className={styles.toolbar}>
          <button className={styles.toolbar__iconBtn} title="Undo">
            <Undo2 strokeWidth={1.5} size={18} />
          </button>
          <button className={styles.toolbar__iconBtn} title="Redo">
            <Redo2 strokeWidth={1.5} size={18} />
          </button>

          <div className={styles.toolbar__divider} />

          <button className={styles.toolbar__btn}>
            <Plus strokeWidth={1.5} size={18}/>
            <span>New chip</span>
          </button>

          <button className={`${styles.toolbar__btn} ${styles.toolbar__primaryBtn}`}>
            <Cpu strokeWidth={1.5} size={18} />
            <span>Save chip</span>
          </button>

          <div className={styles.toolbar__divider} />

          <button className={styles.toolbar__iconBtn} title="Settings">
            <Settings strokeWidth={1.5} size={18} />
          </button>
          <button className={styles.toolbar__iconBtn} title="Info">
            <Info strokeWidth={1.5} size={18} />
          </button>
        </div>
      </header>

      <main className={styles.canvasArea}>
        <canvas className={styles.canvasArea__canvas}></canvas>
      </main>

      <footer className={styles.chipTray}></footer>
    </div>
  );
};

export default Workspace;
