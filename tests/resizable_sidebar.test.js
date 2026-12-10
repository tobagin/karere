// Regression harness for data/js/95-resizable-sidebar.js, run against a fake
// DOM whose geometry follows the width the script sets. Uses only Node built-ins.
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const source = fs.readFileSync("data/js/95-resizable-sidebar.js", "utf8");

assert.doesNotThrow(() => new vm.Script(source), "script has a syntax error");

const ROW_W = 1200;
const ROW_H = 800;
const DEFAULT_W = 400;
const MIN_WIDTH = 220;
const MIN_MAIN = 360;
const VAR = "--karere-sidebar-width";

class Style {
  constructor() {
    this.vars = new Map();
  }
  setProperty(k, v) {
    this.vars.set(k, String(v));
  }
  removeProperty(k) {
    this.vars.delete(k);
  }
  getPropertyValue(k) {
    return this.vars.get(k) || "";
  }
}

class El {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.id = "";
    this.children = [];
    this.parentElement = null;
    this.attrs = new Map();
    this.style = new Style();
    this.listeners = new Map();
    this.display = "block";
    this.rect = null;
    this.textContent = "";
    this.tabIndex = -1;
    const classes = new Set();
    this.classList = {
      add: (c) => classes.add(c),
      remove: (c) => classes.delete(c),
      contains: (c) => classes.has(c),
    };
  }
  appendChild(c) {
    if (c.parentElement) c.parentElement.removeChild(c);
    c.parentElement = this;
    this.children.push(c);
    return c;
  }
  removeChild(c) {
    this.children = this.children.filter((x) => x !== c);
    c.parentElement = null;
    return c;
  }
  setAttribute(k, v) {
    this.attrs.set(k, String(v));
  }
  getAttribute(k) {
    return this.attrs.has(k) ? this.attrs.get(k) : null;
  }
  hasAttribute(k) {
    return this.attrs.has(k);
  }
  removeAttribute(k) {
    this.attrs.delete(k);
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  dispatch(type, init = {}) {
    const ev = {
      type,
      defaultPrevented: false,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {},
      ...init,
    };
    for (const fn of this.listeners.get(type) || []) fn(ev);
    return ev;
  }
  contains(o) {
    for (let e = o; e; e = e.parentElement) if (e === this) return true;
    return false;
  }
  get isConnected() {
    let e = this;
    while (e.parentElement) e = e.parentElement;
    return e === html;
  }
  matches(sel) {
    return sel.split(",").some((part) => {
      part = part.trim();
      if (part.startsWith("#")) return this.id === part.slice(1);
      const m = part.match(/^\[([\w-]+)(?:="([^"]*)")?\]$/);
      if (!m) throw new Error(`fake DOM: unsupported selector ${part}`);
      return m[2] === undefined ? this.hasAttribute(m[1]) : this.getAttribute(m[1]) === m[2];
    });
  }
  closest(sel) {
    for (let e = this; e; e = e.parentElement) if (e.matches(sel)) return e;
    return null;
  }
  querySelector(sel) {
    for (const c of this.children) {
      if (c.matches(sel)) return c;
      const d = c.querySelector(sel);
      if (d) return d;
    }
    return null;
  }
  getBoundingClientRect() {
    const r = this.rect && this.isConnected ? this.rect() : { left: 0, top: 0, width: 0, height: 0 };
    return { ...r, right: r.left + r.width, bottom: r.top + r.height };
  }
  setPointerCapture(id) {
    if (this.failCapture) throw new Error("NotFoundError");
    this.captured = id;
  }
  releasePointerCapture() {
    this.captured = null;
  }
}

let html;

// html > body > app > row(flex) > [column > side, mainWrap > main, drawer?]
function makeWorld({ stored } = {}) {
  html = new El("html");
  const head = html.appendChild(new El("head"));
  const body = html.appendChild(new El("body"));
  const app = body.appendChild(new El("div"));
  const row = app.appendChild(new El("div"));
  row.display = "flex";
  const column = row.appendChild(new El("div"));
  const side = column.appendChild(new El("div"));
  side.id = "side";
  const mainWrap = row.appendChild(new El("div"));
  const main = mainWrap.appendChild(new El("div"));
  main.id = "main";
  const drawer = new El("div");

  const world = {
    html,
    body,
    row,
    column,
    side,
    main,
    drawer,
    overlays: [],
    fullscreenElement: null,
    storage: new Map(),
    intervals: [],
    timeouts: [],
    windowListeners: new Map(),
    docListeners: new Map(),
  };
  if (stored !== undefined) world.storage.set("karere-sidebar-width", stored);

  const columnWidth = () => {
    const v = html.style.getPropertyValue(VAR);
    if (html.hasAttribute("data-karere-sidebar-resized") && world.column.hasAttribute("data-karere-sidebar") && v) {
      return parseFloat(v);
    }
    return DEFAULT_W;
  };
  const drawerWidth = () => (drawer.parentElement === row ? 300 : 0);
  const box = (left, width) => ({ left, top: 0, width, height: ROW_H });
  world.rowW = ROW_W;
  row.rect = () => box(0, world.rowW);
  app.rect = row.rect;
  body.rect = row.rect;
  column.rect = () => box(0, columnWidth());
  side.rect = column.rect;
  mainWrap.rect = () => box(columnWidth(), world.rowW - columnWidth() - drawerWidth());
  main.rect = mainWrap.rect;
  drawer.rect = () => box(world.rowW - 300, 300);
  world.columnWidth = columnWidth;

  const byId = (root, id) => {
    for (const c of root.children) {
      if (c.id === id) return c;
      const d = byId(c, id);
      if (d) return d;
    }
    return null;
  };

  const document = {
    readyState: "complete",
    documentElement: html,
    head,
    body,
    get fullscreenElement() {
      return world.fullscreenElement;
    },
    getElementById: (id) => byId(html, id),
    createElement: (tag) => new El(tag),
    addEventListener(type, fn) {
      world.docListeners.set(type, fn);
    },
    elementsFromPoint(x, y) {
      const hit = (el) => {
        if (!el.isConnected || el.style.display === "none") return false;
        const r = el.getBoundingClientRect();
        return x >= r.left && x < r.right && y >= r.top && y < r.bottom;
      };
      const out = [];
      const handle = byId(html, "karere-sidebar-handle");
      if (handle && handle.style.display === "block") {
        const left = parseFloat(handle.style.left);
        if (x >= left && x < left + 6) out.push(handle);
      }
      for (const o of world.overlays) if (hit(o)) out.push(o);
      for (const c of [world.column, mainWrap, drawer]) if (hit(c)) out.push(c);
      out.push(row, app, body, html);
      return out;
    },
  };

  const window = {
    document,
    localStorage: {
      getItem: (k) => (world.storage.has(k) ? world.storage.get(k) : null),
      setItem: (k, v) => world.storage.set(k, String(v)),
      removeItem: (k) => world.storage.delete(k),
    },
    getComputedStyle: (el) => ({ display: el.display, direction: "ltr" }),
    requestAnimationFrame: (fn) => fn(),
    setInterval: (fn) => world.intervals.push(fn),
    setTimeout: (fn) => world.timeouts.push(fn),
    addEventListener(type, fn) {
      world.windowListeners.set(type, fn);
    },
    Number,
    Math,
    String,
  };
  window.window = window;
  window.top = window;
  world.window = window;

  vm.runInNewContext(source, window);

  world.handle = byId(html, "karere-sidebar-handle");
  world.tick = () => world.intervals.forEach((fn) => fn());
  world.width = () => html.style.getPropertyValue(VAR);
  world.saved = () => world.storage.get("karere-sidebar-width");
  world.key = (key, extra = {}) => world.handle.dispatch("keydown", { key, ...extra });
  world.drag = (fromX, toX, { end = "pointerup" } = {}) => {
    const down = world.handle.dispatch("pointerdown", { button: 0, clientX: fromX, pointerId: 1 });
    world.handle.dispatch("pointermove", { clientX: toX, pointerId: 1 });
    world.handle.dispatch(end, { clientX: toX, pointerId: 1 });
    return down;
  };
  return world;
}

// --- Setup: handle created, placed on the column edge, no width forced.
{
  const w = makeWorld();
  assert.ok(w.handle, "handle not created");
  assert.equal(w.handle.getAttribute("role"), "separator");
  assert.equal(w.handle.tabIndex, 0, "handle must be focusable");
  assert.equal(w.handle.style.display, "block");
  assert.equal(w.handle.style.left, `${DEFAULT_W - 2}px`);
  assert.ok(w.column.hasAttribute("data-karere-sidebar"), "column not tagged");
  assert.equal(w.width(), "", "no width should be forced without a saved one");
  assert.equal(w.handle.getAttribute("aria-valuemin"), String(MIN_WIDTH));
  assert.equal(w.handle.getAttribute("aria-valuemax"), String(ROW_W - MIN_MAIN));
  assert.equal(w.handle.getAttribute("aria-valuenow"), String(DEFAULT_W));
}

// --- Dragging resizes, clamps to [MIN_WIDTH, row - MIN_MAIN] and persists.
{
  const w = makeWorld();
  const down = w.drag(400, 300);
  assert.ok(down.defaultPrevented);
  assert.equal(w.width(), "300px");
  assert.equal(w.saved(), "300");
  assert.equal(w.handle.style.left, "298px", "handle follows the edge");

  w.drag(300, 10);
  assert.equal(w.width(), `${MIN_WIDTH}px`, "min clamp");
  assert.equal(w.saved(), String(MIN_WIDTH));

  w.drag(MIN_WIDTH, 5000);
  assert.equal(w.width(), `${ROW_W - MIN_MAIN}px`, "max clamp");
  assert.equal(w.saved(), String(ROW_W - MIN_MAIN));
  assert.ok(!w.html.classList.contains("karere-sidebar-dragging"), "drag state not cleared");
}

// --- A right-hand drawer in the same row still leaves #main MIN_MAIN wide.
{
  const w = makeWorld();
  w.row.appendChild(w.drawer);
  w.tick();
  w.drag(400, 5000);
  const max = ROW_W - 300 - MIN_MAIN;
  assert.equal(w.width(), `${max}px`);
  assert.equal(w.main.getBoundingClientRect().width, MIN_MAIN);
  assert.equal(w.handle.getAttribute("aria-valuemax"), String(max));

  const v = makeWorld({ stored: String(ROW_W - MIN_MAIN) });
  assert.equal(v.width(), `${ROW_W - MIN_MAIN}px`);
  v.row.appendChild(v.drawer);
  v.tick();
  assert.equal(v.main.getBoundingClientRect().width, MIN_MAIN);
}

// --- No room for both MIN_WIDTH and MIN_MAIN: WhatsApp's own layout, saved width kept.
{
  const w = makeWorld({ stored: "300" });
  assert.equal(w.width(), "300px");
  w.rowW = 800;
  w.row.appendChild(w.drawer);
  w.tick();
  assert.equal(w.width(), "", "forced width must be released");
  assert.equal(w.handle.style.display, "none");
  w.key("End");
  w.drag(400, 600);
  assert.equal(w.width(), "");
  assert.equal(w.saved(), "300");

  w.row.removeChild(w.drawer);
  w.tick();
  assert.equal(w.width(), "300px", "width comes back when there is room");
  assert.equal(w.handle.style.display, "block");

  w.rowW = MIN_WIDTH + MIN_MAIN - 1;
  w.tick();
  assert.equal(w.width(), "");
  assert.equal(w.handle.style.display, "none");
  w.rowW = MIN_WIDTH + MIN_MAIN;
  w.tick();
  assert.equal(w.width(), `${MIN_WIDTH}px`);
}

// --- Running out of room mid-drag or before the next scan.
{
  const w = makeWorld({ stored: "300" });
  w.handle.dispatch("pointerdown", { button: 0, clientX: 300, pointerId: 1 });
  w.rowW = MIN_WIDTH + MIN_MAIN - 1;
  w.handle.dispatch("pointermove", { clientX: 320, pointerId: 1 });
  assert.equal(w.width(), "", "forced width must be released mid-drag");
  assert.equal(w.handle.style.display, "none");
  assert.ok(!w.handle.classList.contains("karere-dragging"), "drag must end");
  assert.ok(!w.html.classList.contains("karere-sidebar-dragging"));
  assert.equal(w.saved(), "300");
  w.rowW = ROW_W;
  w.tick();
  assert.equal(w.width(), "300px");

  const k = makeWorld({ stored: "300" });
  k.rowW = MIN_WIDTH + MIN_MAIN - 1;
  k.key("ArrowRight");
  assert.equal(k.width(), "");
  assert.equal(k.handle.style.display, "none");
  assert.equal(k.saved(), "300");
}

// --- Keyboard resizing goes through the same clamping and storage.
{
  const w = makeWorld();
  assert.ok(w.key("ArrowRight").defaultPrevented);
  assert.equal(w.width(), `${DEFAULT_W + 16}px`);
  assert.equal(w.saved(), String(DEFAULT_W + 16));
  w.key("ArrowLeft", { shiftKey: true });
  assert.equal(w.width(), `${DEFAULT_W + 16 - 64}px`);
  w.key("Home");
  assert.equal(w.width(), `${MIN_WIDTH}px`);
  w.key("ArrowLeft");
  assert.equal(w.width(), `${MIN_WIDTH}px`, "cannot go below the minimum");
  w.key("End");
  assert.equal(w.width(), `${ROW_W - MIN_MAIN}px`);
  assert.equal(w.saved(), String(ROW_W - MIN_MAIN));

  assert.ok(!w.key("ArrowLeft", { ctrlKey: true }).defaultPrevented);
  assert.ok(!w.key("a").defaultPrevented);
  assert.equal(w.width(), `${ROW_W - MIN_MAIN}px`);

  assert.ok(w.key("Enter").defaultPrevented);
  assert.equal(w.width(), "");
  assert.ok(!w.html.hasAttribute("data-karere-sidebar-resized"));
  assert.equal(w.saved(), undefined);
  assert.equal(w.columnWidth(), DEFAULT_W);
}

// --- Double-click resets too.
{
  const w = makeWorld({ stored: "300" });
  assert.equal(w.width(), "300px");
  assert.ok(w.handle.dispatch("dblclick").defaultPrevented);
  assert.equal(w.width(), "");
  assert.equal(w.saved(), undefined);
}

// --- Persistence: a saved width is applied at start, clamped, and junk is ignored.
{
  assert.equal(makeWorld({ stored: "500" }).width(), "500px");
  assert.equal(makeWorld({ stored: "99999" }).width(), `${ROW_W - MIN_MAIN}px`);
  assert.equal(makeWorld({ stored: "100" }).width(), `${MIN_WIDTH}px`);
  for (const junk of ["Infinity", "NaN", "abc", "-50", "0"]) {
    const w = makeWorld({ stored: junk });
    assert.equal(w.width(), "", `saved ${junk} must be ignored`);
  }
}

// --- Mobile layout: handle hidden, width released, input ignored.
{
  const w = makeWorld({ stored: "300" });
  w.window.__karereMobileApplied = true;
  w.tick();
  assert.equal(w.handle.style.display, "none");
  assert.equal(w.width(), "");
  assert.ok(!w.key("ArrowRight").defaultPrevented);
  assert.ok(!w.drag(400, 600).defaultPrevented);
  assert.equal(w.saved(), "300", "saved width untouched while disabled");

  w.window.__karereMobileApplied = false;
  w.tick();
  assert.equal(w.handle.style.display, "block");
  assert.equal(w.width(), "300px", "width comes back with the desktop layout");
}

// --- Stale column: WhatsApp remounted #side between two scans.
{
  const w = makeWorld({ stored: "300" });
  w.row.removeChild(w.column);
  assert.ok(!w.key("End").defaultPrevented, "End must not act on a detached column");
  assert.ok(!w.key("ArrowRight").defaultPrevented);
  assert.ok(!w.drag(300, 500).defaultPrevented, "drag must not start on a detached column");
  assert.equal(w.saved(), "300");
  assert.ok(!/Infinity|NaN/.test(w.width()), `bad width ${w.width()}`);

  const fresh = new El("div");
  fresh.rect = w.column.rect;
  w.side.parentElement.removeChild(w.side);
  fresh.appendChild(w.side);
  w.row.children.unshift(fresh);
  fresh.parentElement = w.row;
  w.column = fresh;
  w.tick();
  assert.ok(fresh.hasAttribute("data-karere-sidebar"));
  assert.equal(w.width(), "300px");
  w.key("End");
  assert.equal(w.saved(), String(ROW_W - MIN_MAIN));
}

// --- setPointerCapture failing must not wedge the drag state.
{
  const w = makeWorld();
  w.handle.failCapture = true;
  w.drag(400, 300);
  assert.equal(w.width(), "", "no drag without capture");
  assert.ok(!w.handle.classList.contains("karere-dragging"));
  w.key("ArrowRight");
  assert.equal(w.width(), `${DEFAULT_W + 16}px`);
  w.row.appendChild(w.drawer);
  w.tick();
  assert.equal(w.handle.getAttribute("aria-valuemax"), String(ROW_W - 300 - MIN_MAIN), "scan wedged");
}

// --- lostpointercapture ends a drag (and saves) like pointerup.
{
  const w = makeWorld();
  w.drag(400, 350, { end: "lostpointercapture" });
  assert.equal(w.saved(), "350");
  assert.ok(!w.handle.classList.contains("karere-dragging"));
  w.key("ArrowRight");
  assert.equal(w.width(), "366px", "drag state not cleared");
}

// --- Overlays: hidden behind a modal, a full-screen viewer or fullscreen.
{
  const w = makeWorld();
  const full = (el) => {
    el.rect = () => ({ left: 0, top: 0, width: ROW_W, height: ROW_H });
    return el;
  };

  const viewer = w.body.appendChild(full(new El("div")));
  w.overlays.push(viewer);
  w.tick();
  assert.equal(w.handle.style.display, "none", "handle shows through the media viewer");
  w.body.removeChild(viewer);
  w.overlays.length = 0;
  w.tick();
  assert.equal(w.handle.style.display, "block");

  const dialog = w.row.appendChild(full(new El("div")));
  dialog.setAttribute("role", "dialog");
  w.overlays.push(dialog);
  w.tick();
  assert.equal(w.handle.style.display, "none", "handle shows through a dialog");
  w.row.removeChild(dialog);
  w.overlays.length = 0;

  const low = w.body.appendChild(new El("div"));
  low.setAttribute("aria-modal", "true");
  low.rect = () => ({ left: 300, top: 500, width: 400, height: 200 });
  w.overlays.push(low);
  w.tick();
  assert.equal(w.handle.style.display, "none", "handle shows through a lower dialog");
  w.body.removeChild(low);
  w.overlays.length = 0;

  w.fullscreenElement = w.main;
  w.tick();
  assert.equal(w.handle.style.display, "none", "handle shows in fullscreen");
  w.fullscreenElement = null;
  w.tick();
  assert.equal(w.handle.style.display, "block");

  assert.equal(typeof w.docListeners.get("click"), "function");
  w.docListeners.get("click")();
  assert.equal(w.timeouts.length, 1, "click must schedule a delayed rescan");
}

// --- Keyboard focus is clearly visible.
{
  const w = makeWorld();
  const style = w.html.querySelector("#karere-sidebar-resize");
  assert.ok(style, "style not installed");
  const rule = style.textContent.match(/#karere-sidebar-handle:focus-visible \{([^}]*)\}/);
  assert.ok(rule, "no :focus-visible rule");
  assert.match(rule[1], /outline: 2px solid AccentColor/);
}

console.log("resizable_sidebar: ok");
