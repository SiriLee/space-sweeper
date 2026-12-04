import { createRoot } from "react-dom/client";
import App from "./App";
import "./index.css";
import "./locales";

const container = document.getElementById("root");
if (!container) throw new Error("Root container is missing");

createRoot(container).render(<App />);
