// The page the game runs on. It holds what a worker may not: the canvas's place, the keys, the
// mouse, the pads, the speaker, the sockets and what is kept for the next visit.

const canvas = document.getElementById("game");
const cover = document.getElementById("cover");
const told = document.getElementById("told");
const small = document.getElementById("small");
const play = document.getElementById("play");
const bar = document.getElementById("bar");

// Workers made before they are asked for: one takes a while to come up.
const AHEAD = 12;

let game = null;
let shared = null;
let speaker = null;
let ended = false;

const tellGame = (kind, said = {}, given = []) => game?.postMessage({ kind, ...said }, given);

// ---- Whether this browser can.

let gpuName = "";

async function lacks() {
  if (!navigator.gpu) {
    return "This browser has no WebGPU. A current Chrome or Edge on a computer has it.";
  }
  const gpu = await navigator.gpu.requestAdapter({ powerPreference: "high-performance" });
  if (!gpu) {
    return "This browser found no graphics card it can use.";
  }
  gpuName = `${gpu.info.vendor} ${gpu.info.architecture}`;
  if (isSmall(gpu.info)) {
    small.textContent =
      "Your browser draws on the processor's own small graphics chip, so this may be slow.\n" +
      "Is there a graphics card too? In Windows: Settings, System, Display, Graphics, " +
      "set your browser to High performance, then start it again.";
  }
  if (!self.crossOriginIsolated) {
    return "This page was served without the headers that let a game use several cores.";
  }
  if (!canvas.transferControlToOffscreen) {
    return "This browser cannot draw from a worker.";
  }
  return "";
}

// A laptop's browser is given the chip in its processor (Windows' default, crbug.com/369219127).
const isSmall = ({ vendor, architecture }) =>
  vendor === "intel" && !/^xe-\d?hp/.test(architecture);

// ---- What is kept for the next visit: settings, keys, replays.

const kept = new Promise((resolve) => {
  const asked = indexedDB.open("last-one-dry", 1);
  asked.onupgradeneeded = () => asked.result.createObjectStore("files");
  asked.onsuccess = () => resolve(asked.result);
  // A private window may have none: the game plays on, and forgets.
  asked.onerror = () => resolve(null);
});

async function files(mode) {
  return (await kept)?.transaction("files", mode).objectStore("files");
}

async function keptFiles() {
  const store = await files("readonly");
  if (!store) return [];
  return new Promise((resolve) => {
    const all = [];
    const walk = store.openCursor();
    walk.onsuccess = () => {
      const at = walk.result;
      if (!at) return resolve(all);
      all.push(at.key, at.value);
      at.continue();
    };
    walk.onerror = () => resolve([]);
  });
}

// ---- The pointer: taken for looking round, given back for the menus.

let wantsPointer = false;
const hasPointer = () => document.pointerLockElement === canvas;

async function takePointer() {
  if (!wantsPointer || hasPointer()) return;
  try {
    await canvas.requestPointerLock({ unadjustedMovement: true });
  } catch {
    // Refused without a click, or for a second after Escape: the next click asks again.
  }
}

function grab(on) {
  wantsPointer = on;
  if (on) {
    takePointer();
    setTimeout(takePointer, 1300);
  } else if (hasPointer()) {
    document.exitPointerLock();
  }
}

document.addEventListener("pointerlockchange", () => {
  // Given after the game let it go again: a request takes a while to be answered.
  if (hasPointer() && !wantsPointer) return document.exitPointerLock();
  if (hasPointer() || !wantsPointer) return;
  // The browser keeps Escape to itself as it gives the pointer back: the game is told of it here.
  if (document.hasFocus()) {
    tellGame("key", { code: "Escape", down: true, again: false, text: "" });
    tellGame("key", { code: "Escape", down: false, again: false, text: "" });
  }
});

// ---- Keys and mouse.

// The browser's own: reload, its tools, the whole screen.
const BROWSERS = new Set(["F5", "F11", "F12"]);

function key(event, down) {
  if (BROWSERS.has(event.code) || event.metaKey) return;
  // Copy and the like are left alone in the menus, where Ctrl moves no one.
  // AltGr, which types an @ on some keyboards, is told as Ctrl too.
  const ctrl = event.ctrlKey && !event.getModifierState("AltGraph");
  // A key let go is always told: pressed before Ctrl was, it would be held for good.
  if (down && ctrl && event.code.startsWith("Key") && !wantsPointer) return;
  event.preventDefault();
  const text = down && event.key.length === 1 && !ctrl ? event.key : "";
  tellGame("key", { code: event.code, down, again: event.repeat, text });
}

function place(event) {
  const shown = canvas.getBoundingClientRect();
  const x = ((event.clientX - shown.left) / shown.width) * size.width;
  const y = ((event.clientY - shown.top) / shown.height) * size.height;
  tellGame("cursor", { x, y });
}

function listen() {
  window.addEventListener("keydown", (event) => key(event, true));
  window.addEventListener("keyup", (event) => key(event, false));
  canvas.addEventListener("pointermove", (event) => {
    if (hasPointer()) tellGame("moved", { x: event.movementX, y: event.movementY });
    else place(event);
  });
  canvas.addEventListener("pointerleave", () => tellGame("cursorLeft"));
  canvas.addEventListener("mousedown", (event) => {
    event.preventDefault();
    canvas.focus();
    if (wantsWhole) fullscreen({ on: true });
    // This click takes the pointer; it shoves no one.
    if (wantsPointer && !hasPointer()) return takePointer();
    if (!hasPointer()) place(event);
    tellGame("button", { button: event.button, down: true });
  });
  window.addEventListener("mouseup", (event) => {
    tellGame("button", { button: event.button, down: false });
  });
  canvas.addEventListener("contextmenu", (event) => event.preventDefault());
  canvas.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      const line = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 1 : 100;
      tellGame("wheel", { lines: -event.deltaY / line });
    },
    { passive: false },
  );
  window.addEventListener("blur", () => tellGame("focus", { focused: false }));
  window.addEventListener("focus", () => tellGame("focus", { focused: true }));
  document.addEventListener("visibilitychange", () => {
    tellGame("hidden", { hidden: document.hidden });
    if (!document.hidden) speaker?.resume();
  });
  // A tab closed by a slip in the middle of a match is a match lost.
  window.addEventListener("beforeunload", (event) => {
    if (wantsPointer && !ended) event.preventDefault();
  });
}

// ---- The canvas's size, in the screen's own pixels.

let size = { width: 1280, height: 720 };

function measured() {
  const by = window.devicePixelRatio || 1;
  return {
    width: Math.max(1, Math.round(canvas.clientWidth * by)),
    height: Math.max(1, Math.round(canvas.clientHeight * by)),
  };
}

function watchSize() {
  new ResizeObserver(() => {
    const now = measured();
    if (now.width === size.width && now.height === size.height) return;
    size = now;
    tellGame("size", size);
  }).observe(canvas);
}

// ---- Pads: the one touched last is the player's.

let hand = null;
let last = "";
const TOUCHED = 0.5;

function readPads() {
  requestAnimationFrame(readPads);
  const pads = navigator.getGamepads().filter((pad) => pad?.connected);
  for (const pad of pads) {
    const touched = pad.buttons.some((b) => b.pressed) || pad.axes.some((a) => Math.abs(a) >= TOUCHED);
    if (touched) hand = pad.index;
  }
  const pad = pads.find((p) => p.index === hand);
  if (!pad) {
    if (last) tellGame("padGone");
    last = "";
    return;
  }
  const held = pad.buttons.reduce((all, b, n) => (n < 16 && (b.pressed || b.value > 0.5) ? all | (1 << n) : all), 0);
  const sticks = Float32Array.from({ length: 4 }, (_, n) => pad.axes[n] ?? 0);
  const now = `${held} ${sticks.join(" ")}`;
  if (now === last) return;
  last = now;
  tellGame("pad", { held, sticks, sony: /054c|dualsense|dualshock/i.test(pad.id) });
}

function rumble({ strong, weak }) {
  const motors = navigator.getGamepads()[hand]?.vibrationActuator;
  if (!motors) return;
  const asked =
    strong || weak
      ? motors.playEffect("dual-rumble", { duration: 1000, strongMagnitude: strong, weakMagnitude: weak })
      : motors.reset();
  asked?.catch(() => {});
}

// ---- The speaker.

async function openSpeaker({ memory, ring, frames }) {
  await speaker.audioWorklet.addModule("speaker.js");
  const node = new AudioWorkletNode(speaker, "speaker", {
    numberOfInputs: 0,
    outputChannelCount: [2],
    processorOptions: { memory, ring, frames },
  });
  node.connect(speaker.destination);
}

// ---- Sockets, one a server dialled.

const wires = new Map();

function dial({ wire, url }) {
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  wires.set(wire, socket);
  socket.onopen = () => tellGame("wireOpened", { wire });
  socket.onmessage = ({ data }) => tellGame("wireCame", { wire, bytes: data }, [data]);
  socket.onclose = () => {
    wires.delete(wire);
    tellGame("wireClosed", { wire });
  };
}

// ---- The screen kept on while a match goes on.

let awake = null;

async function screenOn({ on }) {
  try {
    if (on) awake = await navigator.wakeLock?.request("screen");
    else await awake?.release();
  } catch {
    // Refused on a low battery: the screen goes off as it would.
  }
}

// Asked for and not had: only a click gives it.
let wantsWhole = false;

async function fullscreen({ on }) {
  wantsWhole = on && !document.fullscreenElement;
  try {
    if (on && !document.fullscreenElement) {
      await document.documentElement.requestFullscreen({ navigationUI: "hide" });
      wantsWhole = false;
      // Escape is then the game's; held, it still leaves the whole screen.
      await navigator.keyboard?.lock?.(["Escape"]);
    } else if (!on && document.fullscreenElement) {
      await document.exitFullscreen();
    }
  } catch {
    // The next click asks again.
  }
}

// ---- What the workers ask.

let fetched = 0;
const counted = new Set();

// Two workers may read one file: it is counted once.
function fetchedMore(url, bytes) {
  if (counted.has(url)) return;
  counted.add(url);
  fetched += bytes;
  bar.value = fetched;
  small.textContent = `Loading: ${Math.round(fetched / 1e6)} of ${Math.round(bar.max / 1e6)} MB`;
}

function over(why) {
  if (ended) return;
  ended = true;
  wantsPointer = false;
  document.exitPointerLock();
  speaker?.suspend();
  cover.hidden = false;
  bar.hidden = true;
  told.textContent = why || "You left the ship. Dry, for once.";
  small.textContent = "";
  play.hidden = false;
  play.disabled = false;
  play.textContent = why ? "Start again" : "Play again";
  play.onclick = () => location.reload();
  play.focus();
}

const asked = {
  say: ({ line }) => console.log(line),
  worker: () => addWorker(),
  memory(m) {
    shared = m.memory;
    for (let n = 0; n < AHEAD; n++) addWorker();
    openSpeaker(m).catch((why) => console.warn("no sound:", why));
  },
  read: ({ url, bytes }) => fetchedMore(url, bytes),
  async keep({ path, bytes }) {
    (await files("readwrite"))?.put(bytes, path);
  },
  async forget({ path }) {
    (await files("readwrite"))?.delete(path);
  },
  grab: ({ on }) => grab(on),
  fullscreen,
  rumble,
  screenOn,
  photo({ name, picture }) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(picture);
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
  },
  shown() {
    cover.hidden = true;
    canvas.focus();
  },
  over: ({ why }) => over(why),
  fell({ why }) {
    console.error(why);
    over(`The game has crashed.\n${why.split("\n")[0]}`);
  },
  dial,
  send: ({ wire, bytes }) => wires.get(wire)?.send(bytes),
  hangUp({ wire }) {
    wires.get(wire)?.close();
  },
};

const start = {};

function newWorker() {
  const worker = new Worker("worker.js", { type: "module" });
  worker.onmessage = ({ data }) => asked[data.kind]?.(data);
  worker.onerror = (event) => asked.fell({ why: event.message || "a worker did not start" });
  return worker;
}

function addWorker() {
  const { module, small, language, marks } = start;
  newWorker().postMessage({ kind: "serve", memory: shared, module, small, language, marks });
}

async function fetchedWhole(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer;
}

async function keyMarks() {
  const layout = await navigator.keyboard?.getLayoutMap?.().catch(() => null);
  return Object.fromEntries(layout ?? []);
}

async function begin() {
  play.hidden = true;
  bar.hidden = false;
  // Here, in the click: a browser plays no sound before one.
  speaker = new AudioContext({ latencyHint: "interactive" });
  speaker.resume();
  small.textContent = "Loading";
  const module = WebAssembly.compileStreaming(fetchedWhole("pkg/last_one_dry_web_bg.wasm"));
  const list = await (await fetchedWhole("files.txt")).text();
  const cut = list.indexOf("\n");
  const [bundled, all] = list.slice(0, cut).split(" ");
  bar.max = Number(all);
  const bundle = await (await fetchedWhole(`files/${bundled}`)).arrayBuffer();
  fetchedMore(bundled, bundle.byteLength);
  const inside = new SharedArrayBuffer(bundle.byteLength);
  new Uint8Array(inside).set(new Uint8Array(bundle));
  Object.assign(start, {
    module: await module,
    small: inside,
    language: navigator.language,
    marks: await keyMarks(),
  });
  size = measured();
  const offscreen = canvas.transferControlToOffscreen();
  game = newWorker();
  const said = {
    ...start,
    ...size,
    shipped: list.slice(cut + 1),
    kept: await keptFiles(),
    cores: navigator.hardwareConcurrency || 4,
    workers: AHEAD,
    rate: speaker.sampleRate,
    canvas: offscreen,
    gpu: gpuName,
    // `?play&ship=tug` as `--play --ship tug` on a command line.
    args: [...new URLSearchParams(location.search)].flatMap(([k, v]) => (v ? [`--${k}`, v] : [`--${k}`])),
  };
  game.postMessage({ kind: "start", ...said }, [offscreen]);
  listen();
  watchSize();
  readPads();
}

const why = await lacks();
if (why) {
  told.textContent = why;
  play.hidden = true;
} else {
  play.disabled = false;
  play.onclick = () => begin().catch((failed) => asked.fell({ why: String(failed) }));
}
