// SPDX-License-Identifier: Apache-2.0
// Takes pictures of the person's terminal on the real shell over the fake
// daemon and host of its scenario (terminal-en-el-panel). Evidence for a person
// to look at, not a test: nothing here asserts.
//
//   CHROME_BIN=<chromium> node scripts/terminal-shots.mjs <folder> [shot ...]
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

/** A shot: the state to reach, the window and the theme. */
const SHOTS = {
  "terminal-dark": ["tab", 1440, 900, "dark"],
  "terminal-light": ["tab", 1440, 900, "light"],
  "terminal-paste-dark": ["paste", 1440, 900, "dark"],
  "terminal-paste-light": ["paste", 1440, 900, "light"],
};
const wanted = asked.length ? asked : Object.keys(SHOTS);
for (const name of wanted) if (!SHOTS[name]) throw Error("Unknown shot: " + name);

const server = await createServer({
  root, configFile: false, logLevel: "error", plugins: [svelte(), {
    name: "terminal-shots",
    configureServer(vite) {
      vite.middlewares.use("/terminal-shot", (_, res) => {
        res.setHeader("Content-Type", "text/html");
        res.end(`<!doctype html><html lang="es"><head><meta name="viewport" content="width=device-width, initial-scale=1"><style>html,body{margin:0;height:100%}#session{height:100%}</style></head><body><div id="session"></div><p id="result" hidden></p><script type="module" src="/tests/terminal-shots.mjs"></script></body></html>`);
      });
    },
  }], server: { host: "127.0.0.1", port: 0 },
});
await mkdir(folder, { recursive: true });
const userData = await mkdtemp(join(tmpdir(), "terminal-shots-"));
try {
  await server.listen();
  const { port } = server.httpServer.address();
  for (const name of wanted) {
    const [state, width, height, theme] = SHOTS[name];
    const file = resolve(folder, name + ".png");
    const url = `http://127.0.0.1:${port}/terminal-shot?state=${state}&theme=${theme}`;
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
  if (dirname(resolve(userData)) !== resolve(tmpdir()) || !basename(userData).startsWith("terminal-shots-")) throw Error("Unexpected temp browser directory");
  await rm(userData, { recursive: true, force: true, maxRetries: 4, retryDelay: 250 });
}
