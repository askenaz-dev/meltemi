// SPDX-License-Identifier: Apache-2.0
// Screenshots of the conversation that goes on (conversacion-que-continua 4.6),
// light and dark, from the same page `npm run test:conversation-ui` runs: at
// each `shot()` of `tests/conversation-browser.mjs` the screen is captured over
// the Chrome DevTools Protocol. Not part of CI; Node's own WebSocket, no
// dependency. Usage: CHROME_BIN=… node scripts/conversation-shots.mjs <out-dir>
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const chrome = process.env.CHROME_BIN;
if (!chrome) throw Error("Set CHROME_BIN to an installed Chromium browser.");
const out = process.argv[2];
if (!out) throw Error("Say where the screenshots go.");
await mkdir(out, { recursive: true });
const root = fileURLToPath(new URL("../", import.meta.url));
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const server = await createServer({
  root, configFile: false, logLevel: "error", plugins: [svelte(), {
    name: "conversation-shots",
    configureServer(vite) {
      vite.middlewares.use("/conversation-shots", (_, res) => {
        res.setHeader("Content-Type", "text/html");
        res.end(`<!doctype html><html lang="es"><head><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="home"></div><div id="session"></div><p id="result"></p><script type="module" src="/tests/conversation-browser.mjs"></script></body></html>`);
      });
    },
  }], server: { host: "127.0.0.1", port: 0 },
});

async function run(theme, url) {
  const userData = await mkdtemp(join(tmpdir(), "conversation-shots-"));
  const browser = spawn(chrome, ["--headless", "--window-size=1280,840", "--disable-background-networking",
    "--no-first-run", "--disable-gpu", "--remote-debugging-port=0", "--user-data-dir=" + userData, "about:blank"],
  { windowsHide: true, stdio: "ignore" });
  try {
    let port = null;
    for (let i = 0; i < 100 && !port; i++) {
      await pause(100);
      port = await readFile(join(userData, "DevToolsActivePort"), "utf-8").then((text) => text.split("\n")[0]).catch(() => null);
    }
    if (!port) throw Error("Chrome did not open its debugging port");
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = targets.find((target) => target.type === "page");
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
    let seq = 0;
    const waiting = new Map();
    const send = (method, params = {}) => new Promise((resolve, reject) => {
      const id = ++seq;
      waiting.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params }));
    });
    const evaluate = async (expression) =>
      (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
    const taken = [];
    socket.onmessage = async ({ data }) => {
      const message = JSON.parse(data);
      if (message.id && waiting.has(message.id)) {
        const { resolve, reject } = waiting.get(message.id);
        waiting.delete(message.id);
        if (message.error) reject(Error(message.error.message));
        else resolve(message.result);
        return;
      }
      if (message.method !== "Runtime.bindingCalled" || message.params.name !== "meltemiShot") return;
      const { name, selector } = JSON.parse(message.params.payload);
      await pause(250);
      const rect = selector
        ? await evaluate(`(() => { const r = document.querySelector(${JSON.stringify(selector)})?.getBoundingClientRect();
            return r ? { x: r.left, y: r.top, width: r.width, height: r.height } : null; })()`)
        : null;
      const shot = await send("Page.captureScreenshot", {
        format: "png",
        ...(rect && rect.width > 0 ? { clip: { ...rect, scale: 1 }, captureBeyondViewport: true } : {}),
      });
      const file = join(out, `${theme}-${name}.png`);
      await writeFile(file, Buffer.from(shot.data, "base64"));
      taken.push(file);
      await evaluate("window.__shotDone && window.__shotDone()");
    };
    await send("Page.enable");
    await send("Runtime.enable");
    await send("Runtime.addBinding", { name: "meltemiShot" });
    await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
    await send("Page.navigate", { url });
    let result = "";
    for (let i = 0; i < 360 && !/PASS|FAIL/.test(result); i++) {
      await pause(500);
      result = (await evaluate("document.getElementById('result')?.textContent ?? ''").catch(() => "")) ?? "";
    }
    socket.close();
    if (!result.includes("PASS")) throw Error(`${theme}: ${result || "the scenario did not finish"}`);
    return taken;
  } finally {
    browser.kill();
    await pause(300);
    await rm(userData, { recursive: true, force: true, maxRetries: 4, retryDelay: 250 });
  }
}

try {
  await server.listen();
  const { port } = server.httpServer.address();
  const url = `http://127.0.0.1:${port}/conversation-shots`;
  for (const theme of ["dark", "light"]) {
    for (const file of await run(theme, url)) console.log(file);
  }
} finally {
  await server.close();
}
