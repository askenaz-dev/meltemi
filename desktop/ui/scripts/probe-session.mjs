// SPDX-License-Identifier: Apache-2.0
// Measures whether an open session stays still (pantalla-quieta).
//
// It drives a running desktop client over the Chrome DevTools Protocol, opens
// one session, and watches it without touching anything: how many times the
// log was read, how far the transcript and the document scrolled, and every
// layout shift the engine reported. A screen nobody touches should answer with
// zeros.
//
// The client has to be a throwaway one started with a debugging port on its own
// endpoint and data directory; docs/qa/2026-12-04-pantalla-quieta-smoke.md has
// the recipe. Node's own WebSocket is all this needs.
//
// Usage: node desktop/ui/scripts/probe-session.mjs <session-id-prefix>
//   [--port 9377] [--seconds 20] [--width 1200] [--height 800]
//   [--park <0..1>]   read from this fraction of the transcript, not the end
//   [--shot out.png]  save a picture of what is on screen at the end

import { writeFileSync } from "node:fs";

const [prefix, ...rest] = process.argv.slice(2);
if (!prefix || prefix.startsWith("--")) {
  console.error("usage: probe-session.mjs <session-id-prefix> [--port n] [--seconds n] …");
  process.exit(2);
}
const option = (name, fallback) => {
  const at = rest.indexOf(`--${name}`);
  return at === -1 ? fallback : rest[at + 1];
};
const port = Number(option("port", 9377));
const seconds = Number(option("seconds", 20));
const width = Number(option("width", 1200));
const height = Number(option("height", 800));
const park = option("park", null);
const shot = option("shot", null);

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((target) => target.type === "page");
if (!page) throw new Error("the client exposes no page to inspect");
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = () => reject(new Error("the debugging port refused the connection"));
});

let seq = 0;
const waiting = new Map();
let logReads = 0;
socket.onmessage = ({ data }) => {
  const message = JSON.parse(data);
  if (message.id) {
    const { resolve, reject } = waiting.get(message.id);
    waiting.delete(message.id);
    if (message.error) reject(new Error(message.error.message));
    else resolve(message.result);
  } else if (
    message.method === "Network.requestWillBeSent" &&
    message.params.request.postData?.includes('"session/log"')
  ) {
    logReads += 1;
  }
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    seq += 1;
    waiting.set(seq, { resolve, reject });
    socket.send(JSON.stringify({ id: seq, method, params }));
  });
const evaluate = async (expression) => {
  const { result, exceptionDetails } = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? "page error");
  return result.value;
};

await send("Network.enable", { maxPostDataSize: 65536 });
await send("Emulation.setDeviceMetricsOverride", {
  width,
  height,
  deviceScaleFactor: 1,
  mobile: false,
});

// The panel in front, whichever tab it belongs to.
const PANEL = `[...document.querySelectorAll(".panel")].find((p) => !p.hidden && p.querySelector(".transcript"))`;

await evaluate(`(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  for (let i = 0; i < 100; i += 1) {
    const open = ${PANEL};
    if (open?.querySelector("header code")?.textContent === ${JSON.stringify(prefix.slice(0, 8))}) return;
    const row = [...document.querySelectorAll("main button")]
      .find((el) => (el.textContent + (el.title ?? "")).includes(${JSON.stringify(prefix.slice(0, 8))}));
    row?.click();
    await wait(100);
  }
  throw new Error("no row opens session ${prefix}");
})()`);
await sleep(3000);

if (park !== null) {
  await evaluate(`(() => {
    const box = ${PANEL}.querySelector(".transcript");
    box.scrollTop = (box.scrollHeight - box.clientHeight) * ${Number(park)};
  })()`);
  await sleep(500);
}

await evaluate(`(() => {
  const box = ${PANEL}.querySelector(".transcript");
  const probe = (window.__probe = { shifts: 0, score: 0, from: box.scrollTop, moved: 0, jumps: 0, side: 0 });
  let last = box.scrollTop;
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) { probe.shifts += 1; probe.score += entry.value; }
  }).observe({ type: "layout-shift" });
  probe.timer = setInterval(() => {
    const top = box.scrollTop;
    if (Math.abs(top - last) > 1) probe.jumps += 1;
    probe.moved = Math.max(probe.moved, Math.abs(top - probe.from));
    probe.side = Math.max(probe.side, document.scrollingElement.scrollLeft);
    last = top;
  }, 50);
})()`);
logReads = 0;
await sleep(seconds * 1000);
const seen = await evaluate(`(() => {
  const probe = window.__probe;
  clearInterval(probe.timer);
  const panel = ${PANEL};
  const box = panel.querySelector(".transcript");
  const header = panel.querySelector("header").getBoundingClientRect();
  return {
    transcriptJumps: probe.jumps,
    transcriptMovedPx: Math.round(probe.moved),
    layoutShifts: probe.shifts,
    layoutShiftScore: Number(probe.score.toFixed(4)),
    documentScrollLeft: probe.side,
    documentOverflowPx: document.scrollingElement.scrollWidth - innerWidth,
    headerHeight: Math.round(header.height),
    headerOverflowPx: panel.querySelector("header").scrollWidth - Math.round(header.width),
    footerOverflowPx: (() => { const f = document.querySelector("footer"); return f.scrollWidth - f.clientWidth; })(),
    transcriptTurns: box.querySelectorAll(".turn").length,
    atEnd: box.scrollTop + box.clientHeight >= box.scrollHeight - 8,
  };
})()`);
if (shot) {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(shot, Buffer.from(data, "base64"));
}
console.log(JSON.stringify({ width, seconds, logReads, ...seen }, null, 2));
socket.close();
