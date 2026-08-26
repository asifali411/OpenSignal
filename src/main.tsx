import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ToastProvider } from "./site/providers/ToastProvider";
import { BrowserRouter } from "react-router-dom";
import { ProjectProvider } from "./site/providers/ProjectProvider";
import { ConfigProvider } from "./site/providers/ConfigProvider";
import { WorldProvider } from "@/sim/render/world";
import { CanvasProvider } from "./sim/render/canvas";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ToastProvider>
      <ProjectProvider>
        <ConfigProvider>
          <WorldProvider>
            <CanvasProvider>
              <BrowserRouter>
                <App />
              </BrowserRouter>
            </CanvasProvider>
          </WorldProvider>
        </ConfigProvider>
      </ProjectProvider>
    </ToastProvider>
  </React.StrictMode>,
);
