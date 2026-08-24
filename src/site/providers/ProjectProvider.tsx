import {
  createContext,
  ReactNode,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { useToast } from "./ToastProvider";

interface ProjectContextValue {
  getAllProjects: () => GlobalProject[];
  createProject: (projectName: string) => Promise<boolean>;
  hasProject: (projectName: string) => boolean;
}

const ProjectContext = createContext<ProjectContextValue | null>(null);

const ProjectProvider = ({ children }: { children: ReactNode }) => {
  const [projects, setProjects] = useState<GlobalProject[]>([]);
  const { addToast } = useToast();

  const fetchAllProjects = async () => {
    try {
      const allProjects: GlobalProject[] = await invoke("get_all_projects");
      setProjects(allProjects);
    } catch (err) {
      console.error(err);
    }
  };

  const getAllProjects = () => {
    return projects;
  };

  const createProject = async (projectName: string) => {
    try {
      if (hasProject(projectName)) {
        addToast(`Project with name '${projectName}' already exists`, {
          variant: "error",
        });
        return false;
      }

      await invoke("create_new_project", {
        name: projectName,
      });
      await fetchAllProjects();
      return true;
    } catch (err) {
      console.error(err);
      addToast(`Failed to create project '${projectName}'`, {
        variant: "error",
      });
      return false;
    }
  };

  const hasProject = (projectName: string) => {
    return Boolean(projects.find((p) => p.name === projectName));
  };

  useEffect(() => {
    fetchAllProjects();
  }, []);

  const value = useMemo(
    () => ({ getAllProjects, createProject, hasProject }),
    [getAllProjects, createProject, hasProject],
  );

  return (
    <ProjectContext.Provider value={value}>{children}</ProjectContext.Provider>
  );
};

const useProject = () => {
  const ctx = useContext(ProjectContext);
  if (!ctx) {
    throw new Error("useProject must be used within a ProjectProvider");
  }

  return ctx;
};

export { ProjectProvider, useProject };
