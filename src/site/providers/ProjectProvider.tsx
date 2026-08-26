import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { useToast } from "./ToastProvider";
import { GlobalProject } from "../../types/project";

interface ProjectContextValue {
  projects: GlobalProject[];
  isLoading: boolean;
  createProject: (projectName: string) => Promise<string | undefined>;
  deleteProject: (projectId: string) => Promise<boolean>;
  hasProject: (projectName: string) => boolean;
  refreshProjects: () => Promise<void>;
}

const ProjectContext = createContext<ProjectContextValue | null>(null);

interface ProjectProviderProps {
  children: ReactNode;
}

const normalizeProjectName = (name: string) => name.trim();

const ProjectProvider = ({ children }: ProjectProviderProps) => {
  const [projects, setProjects] = useState<GlobalProject[]>([]);
  const [isLoading, setIsLoading] = useState(true);

  const { addToast } = useToast();

  const refreshProjects = useCallback(async () => {
    try {
      const allProjects = await invoke<GlobalProject[]>("get_all_projects");
      setProjects(allProjects);
    } catch (error) {
      console.error("Failed to fetch projects:", error);

      addToast("Failed to load projects", {
        variant: "error",
      });
    } finally {
      setIsLoading(false);
    }
  }, [addToast]);

  const hasProject = useCallback(
    (projectName: string) => {
      const normalizedName = normalizeProjectName(projectName);

      return projects.some((project) => project.name === normalizedName);
    },
    [projects],
  );

  const createProject = useCallback(
    async (projectName: string) => {
      const normalizedName = normalizeProjectName(projectName);

      if (!normalizedName) {
        addToast("Project name cannot be empty", {
          variant: "error",
        });

        return;
      }

      if (hasProject(normalizedName)) {
        addToast(`Project with name '${normalizedName}' already exists`, {
          variant: "error",
        });

        return;
      }

      try {
        let projectId: string = await invoke("create_new_project", {
          name: normalizedName,
        });

        await refreshProjects();

        return projectId;
      } catch (error) {
        console.error("Failed to create project:", error);

        addToast(`Failed to create project '${normalizedName}'`, {
          variant: "error",
        });

        return;
      }
    },
    [addToast, hasProject, refreshProjects],
  );

  const deleteProject = useCallback(
    async (projectId: string) => {
      try {
        await invoke("delete_project", {
          id: projectId,
        });

        await refreshProjects();

        return true;
      } catch (error) {
        console.error("Failed to delete project:", error);

        addToast(`Failed to delete project`, {
          variant: "error",
        });
        
        return false;
      }
    },
    [addToast, refreshProjects],
  );

  useEffect(() => {
    void refreshProjects();
  }, [refreshProjects]);

  const value = useMemo<ProjectContextValue>(
    () => ({
      projects,
      isLoading,
      createProject,
      deleteProject,
      hasProject,
      refreshProjects,
    }),
    [
      projects,
      isLoading,
      createProject,
      deleteProject,
      hasProject,
      refreshProjects,
    ],
  );

  return (
    <ProjectContext.Provider value={value}>{children}</ProjectContext.Provider>
  );
};

const useProject = () => {
  const context = useContext(ProjectContext);

  if (!context) {
    throw new Error("useProject must be used within a ProjectProvider");
  }

  return context;
};

export { ProjectProvider, useProject };
