import { Route, Routes } from "react-router-dom";
import Home from "../pages/home/Home";
import Workspace from "../pages/workspace/Workspace";

const Error404 = () => <div> PAGE NOT FOUND 404 </div>;

const RouteManager = () => {
  return (
    <Routes>
      <Route path="/" element={<Home />} />
      <Route path="/workspace" element={<Workspace />} />
      <Route path="*" element={<Error404 />} />
    </Routes>
  );
};

export default RouteManager;