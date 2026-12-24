// SPDX-License-Identifier: Apache-2.0
// The notice popup: a window of its own, outside the main one, that shows what
// the main webview hands it and nothing else (avisos-que-se-van design D6).
import { mount } from "svelte";
import Popup from "./Popup.svelte";
import "./app.css";

const app = mount(Popup, {
  target: document.getElementById("app")!,
});

export default app;
