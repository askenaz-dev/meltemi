// SPDX-License-Identifier: Apache-2.0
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
const server = await createServer({
  root, configFile: false, logLevel: "error", plugins: [svelte(), {
    name: "mobile-smoke",
    configureServer(vite) {
      vite.middlewares.use("/mobile-smoke", (_, res) => {
        res.setHeader("Content-Type", "text/html");
        res.end('<!doctype html><html lang="en"><body><div id="app"></div><p id="result"></p><script type="module" src="/tests/mobile-browser.mjs"></script></body></html>');
      });
    },
  }], server: { host: "127.0.0.1", port: 0 },
});
const userData = await mkdtemp(join(tmpdir(), "mobile-ui-browser-"));
try {
  await server.listen();
  const { port } = server.httpServer.address();
  const browser = spawn(chrome, ["--headless", "--window-size=390,840",
    "--disable-background-networking", "--no-first-run", "--disable-gpu",
    "--disable-dev-shm-usage", "--user-data-dir=" + userData,
    "--virtual-time-budget=90000", "--dump-dom",
    "http://127.0.0.1:" + port + "/mobile-smoke"], {
    windowsHide: true, stdio: ["ignore", "pipe", "ignore"],
  });
  let html = "";
  browser.stdout.setEncoding("utf8").on("data", (chunk) => { html += chunk; });
  const timer = setTimeout(() => browser.kill(), 60000);
  try {
    const code = await new Promise((resolve, reject) => {
      browser.once("error", reject);
      browser.once("close", resolve);
    });
    if (code || !html.includes('id="result">MOBILE-BROWSER-PASS')) {
      throw Error(html.match(/id="result">([^<]+)/)?.[1] || "The browser did not complete the scenario.");
    }
    console.log("Passed LAN setup, session replay after a simulated link cut, draft preservation, permission refresh errors, double taps, the notices that leave by themselves, and the changes, the log and the tasks of a session as sheets with their way back, stopping a worker only after confirming (native IPC simulated).");
  } finally {
    clearTimeout(timer);
  }
} finally {
  await server.close();
  if (dirname(resolve(userData)) !== resolve(tmpdir()) || !basename(userData).startsWith("mobile-ui-browser-")) {
    throw Error("Unexpected temporary browser directory");
  }
  await rm(userData, { recursive: true, force: true, maxRetries: 4, retryDelay: 250 });
}
