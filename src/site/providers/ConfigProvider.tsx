import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
} from "react";
import { Config } from "../types/config";
import { useToast } from "./ToastProvider";
import { invoke } from "@tauri-apps/api/core";

interface ConfigContextValue {
  config: Config | null;
  isLoading: boolean;
  refreshConfig: (id: string) => Promise<void>;
}

const ConfigContext = createContext<ConfigContextValue | null>(null);

const ConfigProvider = ({ children }: { children: string }) => {
  const [config, setConfig] = useState<Config | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const { addToast } = useToast();

  const refreshConfig = useCallback(
    async (id: string) => {
      try {
        setIsLoading(true);
        const config = await invoke<Config>("get_project_config", {
          id,
        });
        setConfig(config);
      } catch (error) {
        console.error("Failed to fetch project configuration:", error);
        addToast("Failed to load project configuration", {
          variant: "error",
        });
      } finally {
        setIsLoading(false);
      }
    },
    [addToast],
  );

  const value = useMemo<ConfigContextValue>(
    () => ({
      config,
      isLoading,
      refreshConfig,
    }),
    [config, isLoading, refreshConfig],
  );

  return (
    <ConfigContext.Provider value={value}>{children}</ConfigContext.Provider>
  );
};

const useConfig = () => {
  const context = useContext(ConfigContext);

  if (!context) {
    throw new Error("useConfig must be used within a ConfigProvider");
  }

  return context;
};

export { ConfigProvider , useConfig };
