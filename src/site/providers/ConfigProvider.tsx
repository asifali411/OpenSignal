import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useMemo,
  useState,
} from "react";
import { Config } from "../../types/config";
import { useToast } from "./ToastProvider";
import { invoke } from "@tauri-apps/api/core";

interface ConfigContextValue {
  config: Config | null;
  isLoading: boolean;
  loadConfig: (id: string) => Promise<boolean>;
}

const ConfigContext = createContext<ConfigContextValue | null>(null);

const ConfigProvider = ({ children }: { children: ReactNode }) => {
  const [config, setConfig] = useState<Config | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const { addToast } = useToast();

  const loadConfig = useCallback(
    async (id: string) => {
      let isSuccess = false;
      try {
        setIsLoading(true);
        const config_string: string = await invoke<string>("get_project_config", {
          id,
        });
        const config = JSON.parse(config_string);
        setConfig(config);
        isSuccess = true;
      } catch (error) {
        console.error("Failed to fetch project configuration:", error);
        addToast("Failed to load project configuration", {
          variant: "error",
        });
        isSuccess = false;
      } finally {
        setIsLoading(false);
        return isSuccess;
      }
    },
    [addToast],
  );

  const value = useMemo<ConfigContextValue>(
    () => ({
      config,
      isLoading,
      loadConfig,
    }),
    [config, isLoading, loadConfig],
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
