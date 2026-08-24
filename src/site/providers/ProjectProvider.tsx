import {
  createContext,
  ReactNode,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";

interface ProjectContextValue {
  getAllProjects: () => GlobalProject[];
  createProject: (projectName: string) => void;
}

const ProjectContext = createContext<ProjectContextValue | null>(null);

const ProjectProvider = ({ children }: { children: ReactNode }) => {
  const [projects, setProjects] = useState<GlobalProject[]>([]);

  const getAllProjects = () => {
    return projects;
  };

  const createProject = (projectName: string) => {};

  useEffect(() => {
    const fetchAllProjects = async () => {
      try {
        const allProjects: GlobalProject[] = await invoke("get_all_projects");
        setProjects(allProjects);

        console.log(allProjects);
      } catch (err) {
        console.error(err);
      }
    };

    fetchAllProjects();
  }, []);

  const value = useMemo(
    () => ({ getAllProjects, createProject }),
    [getAllProjects, createProject],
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
