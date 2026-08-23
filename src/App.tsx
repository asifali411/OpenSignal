import { useEffect } from "react";
import RouteManager from "./site/route/RouteManager";
import "./site/styles/index.css";
import "./site/styles/theme.css";
import "./site/styles/variables.css";
import { invoke } from "@tauri-apps/api/core";

function App() {

  useEffect(() => {
    const loadProjects = async () => {
      try {
        const projects = await invoke<string[]>("get_all_projects");
        console.log(projects);
      } catch(err) {
        console.error(err);
      }
    }

    loadProjects();
  }, []);

  return (
    <>
      <RouteManager />
    </>
  );
}

export default App;
