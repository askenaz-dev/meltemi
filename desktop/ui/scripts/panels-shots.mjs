// SPDX-License-Identifier: Apache-2.0
// Takes pictures of the side panel of a session on the real shell over the
// fake daemon of its scenarios (paneles-a-un-gesto 5.1). Evidence for a person
// to look at, not a test: nothing here asserts.
//
//   CHROME_BIN=<chromium> node scripts/panels-shots.mjs <folder> [shot ...]
//
// Each shot is a state `tests/panels-shots.mjs` knows how to reach, in a window
// and a theme of its own. With no shot named, every one is taken.
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const chrome = process.env.CHROME_BIN;
if (!chrome) throw Error("Set CHROME_BIN to an installed Chromium browser.");
const [, , folder, ...asked] = process.argv;
if (!folder) throw Error("Name the folder the pictures go to.");
const root = fileURLToPath(new URL("../", import.meta.url));

/** A shot: the state to reach, the window, the theme, and whether it is the phone. */
const SHOTS = {
  "closed-dark": ["closed", 1280, 840, "dark"],
  "menu-dark": ["menu", 1280, 840, "dark"],
  "menu-light": ["menu", 1280, 840, "light"],
  "log-dark": ["log", 1280, 840, "dark"],
  "log-light": ["log", 1280, 840, "light"],
  "files-dark": ["files", 1440, 900, "dark"],
  "files-light": ["files", 1440, 900, "light"],
  "changes-dark": ["changes", 1440, 900, "dark"],
  "changes-light": ["changes", 1440, 900, "light"],
  "changes-no-point-dark": ["changes-no-point", 1280, 840, "dark"],
  "tasks-dark": ["tasks", 1280, 840, "dark"],
  "tasks-light": ["tasks", 1280, 840, "light"],
  "session-dark": ["session", 1280, 840, "dark"],
  "over-dark": ["over", 900, 640, "dark"],
  "over-light": ["over", 900, 640, "light"],
  "wide-dark": ["changes", 1600, 900, "dark"],
  "phone-menu-dark": ["phone-menu", 390, 800, "dark", "mobile"],
  "phone-changes-dark": ["phone-changes", 390, 800, "dark", "mobile"],
  "phone-changes-light": ["phone-changes", 390, 800, "light", "mobile"],
  "phone-diff-dark": ["phone-diff", 390, 800, "dark", "mobile"],
  "phone-log-dark": ["phone-log", 390, 800, "dark", "mobile"],
  "phone-tasks-dark": ["phone-tasks", 390, 800, "dark", "mobile"],
};
const wanted = asked.length ? asked : Object.keys(SHOTS);
for (const name of wanted) if (!SHOTS[name]) throw Error("Unknown shot: " + name);

const server = await createServer({
  root, configFile: false, logLevel: "error", plugins: [svelte(), {
    name: "panels-shots",
    configureServer(vite) {
      vite.middlewares.use("/panels-shot", (_, res) => {
        res.setHeader("Content-Type", "text/html");
        res.end(`<!doctype html><html lang="es"><head><meta name="viewport" content="width=device-width, initial-scale=1"><style>html,body{margin:0;height:100%}#session{height:100%}</style></head><body><div id="session"></div><p id="result" hidden></p><script type="module" src="/tests/panels-shots.mjs"></script></body></html>`);
      });
    },
  }], server: { host: "127.0.0.1", port: 0 },
});
await mkdir(folder, { recursive: true });
const userData = await mkdtemp(join(tmpdir(), "panels-shots-"));
try {
  await server.listen();
  const { port } = server.httpServer.address();
  for (const name of wanted) {
    const [state, width, height, theme, surface = "desktop"] = SHOTS[name];
    const file = resolve(folder, name + ".png");
    const url = `http://127.0.0.1:${port}/panels-shot?state=${state}&theme=${theme}&surface=${surface}`;
    const browser = spawn(chrome, ["--headless", `--window-size=${width},${height}`, "--hide-scrollbars",
      "--disable-background-networking", "--no-first-run", "--disable-gpu", "--disable-dev-shm-usage",
      "--user-data-dir=" + userData, "--virtual-time-budget=20000", "--screenshot=" + file, url],
      { windowsHide: true, stdio: "ignore" });
    const timer = setTimeout(() => browser.kill(), 60000);
    const code = await new Promise((done, failed) => { browser.once("error", failed); browser.once("exit", done); });
    clearTimeout(timer);
    console.log((code ? "failed " : "saved ") + file);
  }
} finally {
  await server.close();
  if (dirname(resolve(userData)) !== resolve(tmpdir()) || !basename(userData).startsWith("panels-shots-")) throw Error("Unexpected temp browser directory");
  await rm(userData, { recursive: true, force: true, maxRetries: 4, retryDelay: 250 });
}
