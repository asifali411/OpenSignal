import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ToastProvider } from "./site/providers/ToastProvider";
import { BrowserRouter } from "react-router-dom";
import { ProjectProvider } from "./site/providers/ProjectProvider";
import { ConfigProvider } from "./site/providers/ConfigProvider";
import { WorldProvider } from "@/sim/render/world";
import { CanvasProvider } from "./sim/render/canvas";
import { ActionProvider } from "./sim/actions/actions";
import { MovementProvider } from "./sim/actions/movement";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ToastProvider>
      <ProjectProvider>
        <ConfigProvider>
          <WorldProvider>
            <CanvasProvider>
              <ActionProvider>
                <MovementProvider>
                  <BrowserRouter>
                    <App />
                  </BrowserRouter>
                </MovementProvider>
              </ActionProvider>
            </CanvasProvider>
          </WorldProvider>
        </ConfigProvider>
      </ProjectProvider>
    </ToastProvider>
  </React.StrictMode>,
);
