// A worker of the game's. The first runs it and draws; each other runs one thread after another.
import init, * as game from "./pkg/last_one_dry_web.js";
import { compileBeside, compiled } from "./pipelines.js";

const tell = (kind, told = {}, given = []) => self.postMessage({ kind, ...told }, given);

let small = null;
let language = "";
let marks = {};
// The file the frame being drawn is kept in, once it is.
let photo = "";

// What the game asks of the browser (`#[wasm_bindgen(js_namespace = shoal)]`), from any worker.
self.shoal = {
  say: (line) => tell("say", { line }),
  moreWorkers: () => tell("worker"),
  read(url) {
    const inside = /^@(\d+)\+(\d+)$/.exec(url);
    if (inside) return new Uint8Array(small, Number(inside[1]), Number(inside[2]));
    // Asked again once: a connection dropped is no reason to end the game.
    for (let again = 0; again < 3; again++) {
      try {
        const asked = new XMLHttpRequest();
        asked.open("GET", new URL(url, self.location.href), false);
        asked.responseType = "arraybuffer";
        asked.send();
        if (asked.status === 200) {
          tell("read", { url, bytes: asked.response.byteLength });
          return new Uint8Array(asked.response);
        }
      } catch (why) {
        tell("say", { line: `${url}: ${why}` });
      }
    }
    return undefined;
  },
  keep: (path, bytes) => tell("keep", { path, bytes: bytes.slice() }),
  forget: (path) => tell("forget", { path }),
  grab: (on) => tell("grab", { on }),
  fullscreen: (on) => tell("fullscreen", { on }),
  rumble: (strong, weak) => tell("rumble", { strong, weak }),
  screenOn: (on) => tell("screenOn", { on }),
  keyMark: (code) => marks[code],
  language: () => language,
  photo: (name) => (photo = name),
  shown: () => tell("shown"),
  over: (why) => tell("over", { why }),
  dial: (wire, url) => tell("dial", { wire, url }),
  send: (wire, bytes) => tell("send", { wire, bytes: bytes.slice() }),
  hangUp: (wire) => tell("hangUp", { wire }),
};

const events = {
  key: (m) => game.page_key(m.code, m.down, m.again, m.text),
  button: (m) => game.page_button(m.button, m.down),
  wheel: (m) => game.page_wheel(m.lines),
  cursor: (m) => game.page_cursor(m.x, m.y),
  cursorLeft: () => game.page_cursor_left(),
  moved: (m) => game.page_moved(m.x, m.y),
  focus: (m) => game.page_focus(m.focused),
  size: (m) => game.page_size(m.width, m.height),
  hidden: (m) => game.page_hidden(m.hidden),
  pad: (m) => game.page_pad(m.held, m.sticks, m.sony),
  padGone: () => game.page_pad_gone(),
  wireOpened: (m) => game.wire_opened(m.wire),
  wireCame: (m) => game.wire_came(m.wire, new Uint8Array(m.bytes)),
  wireClosed: (m) => game.wire_closed(m.wire),
};

const STACK = 4 << 20;

async function start(m) {
  ({ small, language, marks } = m);
  compileBeside();
  const { memory } = await init({ module_or_path: m.module, thread_stack_size: 2 * STACK });
  tell("memory", { memory, ring: game.speaker_ring(m.rate), frames: game.speaker_frames() });
  game.begin(m.shipped, m.kept, m.cores, m.workers);
  await game.play(m.canvas, m.width, m.height, m.gpu, m.args.join("\n"));
  const keep = async (name) => tell("photo", { name, picture: await m.canvas.convertToBlob() });
  const frame = async () => {
    const compiling = compiled();
    if (compiling) await compiling;
    const on = game.page_frame();
    // Before the frame's end: a canvas forgets what it showed after.
    if (photo) keep(photo);
    photo = "";
    if (on) self.requestAnimationFrame(() => frame().catch(fell));
  };
  await frame();
}

async function serve(m) {
  ({ small, language, marks } = m);
  await init({ module_or_path: m.module, memory: m.memory, thread_stack_size: STACK });
  game.serve();
}

const fell = (why) => tell("fell", { why: String(why?.stack ?? why) });

self.addEventListener("message", ({ data }) => {
  if (data.kind === "start") start(data).catch(fell);
  else if (data.kind === "serve") serve(data).catch(fell);
  else events[data.kind]?.(data);
});
