import { useState } from "react";
import styles from "./Workspace.module.css";
import WorkspaceHeader from "./components/workspace-header/WorkspaceHeader";
import ChipTray from "./components/chip-tray/ChipTray";
import CircuitCanvas from "./components/circuit-canvas/CircuitCanvas";

const Workspace = () => {

  const [openCategoryId, setOpenCategoryId] = useState<string | null>(null);

  return (
    <div className={styles.workspace}>
      <WorkspaceHeader />
      <CircuitCanvas />
      <ChipTray 
        openCategoryId={openCategoryId}
        setOpenCategoryId={(id) => setOpenCategoryId(id)}
      />
    </div>
  );
};

export default Workspace;
