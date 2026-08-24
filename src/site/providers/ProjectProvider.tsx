import { createContext, ReactNode, useContext, useMemo, useState } from "react";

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
