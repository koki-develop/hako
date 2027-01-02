import { start } from "../../shared/page/start";
import { Card } from "./Card";

import "../parts.css";
import "./style.css";

// Which way it grows, as Rust has found its place (`card.rs`).
document.documentElement.dataset.grows = new URLSearchParams(location.search).get("grows") ?? "";
start(<Card />);
