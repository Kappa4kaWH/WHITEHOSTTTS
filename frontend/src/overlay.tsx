import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { OverlayChat } from "./components/OverlayChat";
import "./index.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root is missing");
createRoot(root).render(
  <StrictMode>
    <OverlayChat />
  </StrictMode>,
);
