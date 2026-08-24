import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ToastProvider } from "./site/providers/ToastProvider";
import { BrowserRouter } from "react-router-dom";
import { ProjectProvider } from "./site/providers/ProjectProvider";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ToastProvider>
      <ProjectProvider>
        <BrowserRouter>
          <App />
        </BrowserRouter>
      </ProjectProvider>
    </ToastProvider>
  </React.StrictMode>,
);
