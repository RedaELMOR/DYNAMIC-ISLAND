import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/island.css";
import { Island } from "./components/Island";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Island />
  </StrictMode>
);
