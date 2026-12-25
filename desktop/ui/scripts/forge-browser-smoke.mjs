// SPDX-License-Identifier: Apache-2.0
// Run with CHROME_BIN set to the installed Chromium browser to exercise.
import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const chrome = process.env.CHROME_BIN;
if (!chrome) throw Error("Set CHROME_BIN to an installed Chromium browser.");
const root = fileURLToPath(new URL("../", import.meta.url));
const SCENARIOS = {
  forge: "Passed account actions, reading preferences, keyboard navigation, profile selection, session start, history preview, revision-bound capture and adding a second agent.",
  permissions: "Passed scoped desktop review, mobile decision concurrency, transcript, drafts and diff navigation.",
  decisions: "Passed what a request shows, the fixed order, the keys, always with its file, a rule that was lost, the autonomy and its rules, the offer, an internal tool granted and one asked about, and the same on the phone.",
  polish: "Passed a still permission queue, no piled notices, no protocol in the conversation, the sending keys, the sidebar's width and the update notice.",
  fleet: "Passed the fleet as a tree: its roles and its one tab stop, the keys, what was folded, the panel of an agent with paths that break at their separators, a new configuration with its identifier and its refusals, its panel — renamed, removed, or pointing at its file — and the three empty states.",
  notices: "Passed the notices that leave by themselves: an error gone at ten seconds and kept in the tray, twelve permissions as one notice, nothing over the composer or a question, the finished turn, the way to the question, the pause, and the settings with their rehearsal.",
  conversation: "Passed the conversation that goes on: a paused conversation read as one thread and resumed in the same tab, a failed start said by its class with the agent's text and the message sent again, a report read and edited before it travels, pausing, and the same on the phone.",
  rules: "Passed the rules a repository brings: the notice that names the project, the section in words with its file, accept all naming the broad rule, the file that changed while it was read, one by one, leave, withdraw, the request that says why it asks with the way to the rules, the autonomy menu's count, and the phone that says it and accepts nothing.",
  full: "Passed the mode that stops asking: a session started in it, its warning, Enter and the first half second, the reach, the signal in three places, each grant, the account, the way back, and the two steps on the phone.",
  terminal: "Passed the person's terminal in the side panel: its chord and its tab in the session's folder, the first line that says whose it is, a selection sent to the composer as a quote with nothing sent, what is typed going to the shell and nowhere else, Escape, the digits and the shell's shortcuts kept by the terminal, its chord back to the composer, copy and paste with the platform's keys, the design system's colours in dark and light, the panel's width, a hidden panel that keeps the shell, numbered terminals up to the cap that is said, a paste of several lines shown and confirmed, the clipboard closed to programs, the tab's X that ends its shell and asks first when something runs or cannot be told, the shell chosen and reset in Settings without the surface ever naming a program to the host, the reading mode for screen readers and the cursor that follows the wish for less motion, and the window that asks before closing its terminals.",
  panels: "Passed the side panel of a session: born closed, its menu by keyboard, each tab by its chord and the way back to the composer, the changes, the files, the log, the tasks and the session, the header in one row, the edge and its bounds, the narrow window with the panel over the conversation and back, and what each conversation remembers.",
};
const scenario = process.argv[2] ?? "forge";
if (!SCENARIOS[scenario]) throw Error("Unknown scenario: " + scenario);
const entry = `/tests/${scenario}-browser.mjs`;
const pass = `${scenario.toUpperCase()}-BROWSER-PASS`;
const server = await createServer({
  root, configFile: false, logLevel: "error", plugins: [svelte(), {
    name: "forge-smoke",
    configureServer(vite) {
      vite.middlewares.use("/forge-smoke", (_, res) => {
        res.setHeader("Content-Type", "text/html");
        res.end(`<!doctype html><html lang="en"><head><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="home"></div><div id="session"></div><p id="result"></p><script type="module" src="${entry}"></script></body></html>`);
      });
    },
  }], server: { host: "127.0.0.1", port: 0 },
});
const userData = await mkdtemp(join(tmpdir(), "forge-ui-browser-"));
try {
  await server.listen();
  const { port } = server.httpServer.address();
  const browser = spawn(chrome, ["--headless", "--window-size=1280,840", "--disable-background-networking", "--no-first-run", "--disable-gpu",
    "--disable-dev-shm-usage", "--user-data-dir=" + userData, "--virtual-time-budget=180000", "--dump-dom",
    "http://127.0.0.1:" + port + "/forge-smoke"], { windowsHide: true, stdio: ["ignore", "pipe", "ignore"] });
  let html = "";
  browser.stdout.on("data", (chunk) => { html += chunk; });
  const timer = setTimeout(() => browser.kill(), 60000);
  try {
    const code = await new Promise((resolve, reject) => { browser.once("error", reject); browser.once("exit", resolve); });
    if (code || !html.includes(`id="result">${pass}`)) {
      throw Error(html.match(/id="result">([^<]*)/)?.[1] || "The browser did not complete the scenario.");
    }
    console.log(SCENARIOS[scenario]);
  } finally { clearTimeout(timer); }
} finally {
  await server.close();
  if (dirname(resolve(userData)) !== resolve(tmpdir()) || !basename(userData).startsWith("forge-ui-browser-")) throw Error("Unexpected temp browser directory");
  await rm(userData, { recursive: true, force: true, maxRetries: 4, retryDelay: 250 });
}
