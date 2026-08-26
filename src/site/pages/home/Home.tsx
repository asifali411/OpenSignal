import { useState } from "react";
import styles from "./Home.module.css";
import { ArrowRight, CircuitBoard, Settings } from "lucide-react";
import CreateProjectDialog from "../../components/dialog/create-project/CreateProjectDialog";
import { useToast } from "../../providers/ToastProvider";
import { useNavigate } from "react-router-dom";
import OpenProjectDialog from "@/site/components/dialog/open-project/OpenProjectDialog";
import { useProject } from "@/site/providers/ProjectProvider";
import { useConfig } from "@/site/providers/ConfigProvider";

const Home = () => {
  
  const { addToast } = useToast();
  const [openCreateDialog, setOpenCreateDialog] = useState<boolean>(false);
  const [openOpenDialog, setOpenOpenDialog] = useState<boolean>(false);
  const navigate = useNavigate();
  const { createProject } = useProject();
  const { loadConfig } = useConfig();

  const handleCreateProject = async (projectName: string) => {
    let projectId = await createProject(projectName);
    if (!projectId) {
      addToast("Invalid Project id", {
        variant: "error",
      });
      return;
    };

    if (!await loadConfig(projectId)) return;

    addToast(`Created Project ${projectName}`, {
      variant: "success",
      duration: 2000,
    });
    navigate("/workspace");
  };

  const handleOpenProject = async (projectId: string) => {
    if (!await loadConfig(projectId)) return;
    navigate("/workspace");
  };

  const Actions = [
    {
      title: "Create Project",
      desc: "Start a new circuit",
      icon: ArrowRight,
      isPrimary: true,
      onClick: () => {
        setOpenCreateDialog(true);
      },
    },
    {
      title: "Open Project",
      desc: "Continue an existing project",
      icon: CircuitBoard,
      onClick: () => {
        setOpenOpenDialog(true);
      },
    },
    {
      title: "Settings",
      desc: "Configure Open Signal",
      icon: Settings,
      onClick: () => {},
    },
  ];

  return (
    <div className={styles.container}>
      <main className={styles.main}>
        <section className={styles.hero}>
          <div className={styles.brandWrap}>
            <h1 className={styles.brand}>OPEN SIGNAL</h1>
            <p className={styles.subtitle}>
              Design, simulate, and explore electronic circuits.
            </p>
          </div>
        </section>

        <section className={styles.workspace}>
          <div className={`${styles.panel} ${styles.diagramPanel}`}></div>

          <div className={styles.controls}>
            <div className={styles.actions}>
              {Actions.map((a) => (
                <button
                  className={`${styles.action} ${a.isPrimary ? styles.primaryAction : ""}`}
                  onClick={a.onClick}
                  key={a.title}
                >
                  <span className={styles.actionContent}>
                    <strong>{a.title}</strong>
                    <small>{a.desc}</small>
                  </span>
                  <div className={styles.icon}>
                    <a.icon strokeWidth={2} />
                  </div>
                </button>
              ))}

              <CreateProjectDialog
                isOpen={openCreateDialog}
                onCreate={(projectName: string) => handleCreateProject(projectName)}
                onCancel={() => setOpenCreateDialog(false)}
              />

              <OpenProjectDialog 
                isOpen={openOpenDialog}
                onOpenProject={(projectId: string) => handleOpenProject(projectId)}
                onClose={() => setOpenOpenDialog(false)}
              />
            </div>
          </div>
        </section>
      </main>

      <footer className={styles.footer}>
        <span>OPEN SIGNAL</span>
        <span>v1.0.0</span>
      </footer>
    </div>
  );
};

export default Home;
