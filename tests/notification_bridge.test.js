// Regression harness for src/cdp.rs (SW_PATCH, PAGE_PATCH) and
// data/js/10-notification-observer.js. Uses only Node built-ins.
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const cdpSource = fs.readFileSync("src/cdp.rs", "utf8");
const observerSource = fs.readFileSync("data/js/10-notification-observer.js", "utf8");

function extractPatch(name) {
  const re = new RegExp(`const ${name}: &str = r#"([\\s\\S]*?)"#;`);
  const m = re.exec(cdpSource);
  assert.ok(m, `${name} not found in src/cdp.rs`);
  return m[1];
}

const SW_PATCH = extractPatch("SW_PATCH");
const PAGE_PATCH = extractPatch("PAGE_PATCH");

// All scripts must parse cleanly as classic scripts.
assert.doesNotThrow(() => new vm.Script(SW_PATCH), "SW_PATCH syntax error");
assert.doesNotThrow(() => new vm.Script(PAGE_PATCH), "PAGE_PATCH syntax error");
assert.doesNotThrow(() => new vm.Script(observerSource), "10-notification-observer.js syntax error");

const tick = () => new Promise((r) => setImmediate(r));
const flush = async () => {
  for (let i = 0; i < 20; i++) await tick();
};

function createFakeTimers(initialMs = 1_700_000_000_000) {
  let nowMs = initialMs;
  let nextId = 1;
  let clearedCount = 0;
  const active = new Map();

  function setTimeoutFn(cb, ms) {
    const id = nextId++;
    active.set(id, { id, at: nowMs + Math.max(0, Number(ms) || 0), cb });
    return id;
  }

  function clearTimeoutFn(id) {
    if (active.delete(id)) {
      clearedCount++;
    }
  }

  function advanceTime(deltaMs) {
    const target = nowMs + deltaMs;
    while (true) {
      let earliest = null;
      for (const entry of active.values()) {
        if (entry.at <= target && (!earliest || entry.at < earliest.at)) {
          earliest = entry;
        }
      }
      if (!earliest) break;
      active.delete(earliest.id);
      nowMs = earliest.at;
      earliest.cb();
    }
    nowMs = target;
  }

  const FakeDate = Object.assign(
    function (...args) {
      return args.length === 0 ? new Date(nowMs) : new Date(...args);
    },
    { now: () => nowMs }
  );

  return {
    FakeDate,
    setTimeout: setTimeoutFn,
    clearTimeout: clearTimeoutFn,
    advanceTime,
    activeCount: () => active.size,
    clearedCount: () => clearedCount,
  };
}

function makeFakeClasses() {
  const abortedControllers = [];
  class FakeAbortController {
    constructor() {
      this.aborted = false;
      this.signal = { aborted: false, listeners: [] };
      this.signal.addEventListener = (type, fn) => {
        if (type === "abort") this.signal.listeners.push(fn);
      };
    }
    abort() {
      if (this.aborted) return;
      this.aborted = true;
      this.signal.aborted = true;
      abortedControllers.push(this);
      for (const fn of this.signal.listeners) fn();
    }
  }

  class FakeFileReader {
    readAsDataURL(blob) {
      Promise.resolve().then(() => {
        if (blob && blob._error) {
          if (typeof this.onerror === "function") this.onerror(new Error("read error"));
        } else {
          this.result = (blob && blob._dataUrl) || "data:image/png;base64,iVBORw0KGgo=";
          if (typeof this.onloadend === "function") this.onloadend();
        }
      });
    }
  }

  class FakeEvent {
    constructor(type) {
      this.type = type;
    }
  }

  return { FakeAbortController, FakeFileReader, FakeEvent, abortedControllers };
}

function makePageEnv({
  withNotification = true,
  withSw = true,
  fetchImpl,
  nativeGetNotificationsImpl,
} = {}) {
  const timers = createFakeTimers();
  const { FakeAbortController, FakeFileReader, FakeEvent, abortedControllers } = makeFakeClasses();
  const consoleLogs = [];
  const ipcSent = [];
  const fetchCalls = [];
  let nativeNotifCalls = 0;
  let nativeSwShowCalls = 0;

  let OrigNotification = null;
  if (withNotification) {
    OrigNotification = function Notification(title, opts) {
      nativeNotifCalls++;
      this.title = title;
      this.opts = opts;
    };
    OrigNotification.permission = "granted";
    OrigNotification.maxActions = 2;
    OrigNotification.requestPermission = function () {
      assert.equal(this, OrigNotification, "requestPermission must preserve `this`");
      return Promise.resolve("granted");
    };
  }

  let ServiceWorkerRegistration = null;
  if (withSw) {
    ServiceWorkerRegistration = function ServiceWorkerRegistration() {};
    ServiceWorkerRegistration.prototype.showNotification = function () {
      nativeSwShowCalls++;
      return Promise.resolve();
    };
    ServiceWorkerRegistration.prototype.getNotifications =
      nativeGetNotificationsImpl || (() => Promise.resolve([]));
  }

  const windowObj = {
    location: { href: "https://web.whatsapp.com/" },
    karere_send(name, json) {
      ipcSent.push({ name, payload: json ? JSON.parse(json) : null });
    },
  };
  if (OrigNotification) windowObj.Notification = OrigNotification;
  if (ServiceWorkerRegistration) windowObj.ServiceWorkerRegistration = ServiceWorkerRegistration;

  const context = {
    window: windowObj,
    self: windowObj,
    location: windowObj.location,
    URL,
    Date: timers.FakeDate,
    setTimeout: timers.setTimeout,
    clearTimeout: timers.clearTimeout,
    AbortController: FakeAbortController,
    FileReader: FakeFileReader,
    Event: FakeEvent,
    fetch: (url, init) => {
      fetchCalls.push({ url, init });
      if (fetchImpl) return fetchImpl(url, init);
      return Promise.resolve({
        ok: true,
        blob: () => Promise.resolve({ _dataUrl: "data:image/png;base64,iVBORw0KGgo=" }),
      });
    },
    console: {
      log: (...args) => consoleLogs.push(args),
      warn: () => {},
      error: () => {},
    },
  };
  if (OrigNotification) context.Notification = OrigNotification;
  if (ServiceWorkerRegistration) context.ServiceWorkerRegistration = ServiceWorkerRegistration;

  vm.createContext(context);

  const notifsFromConsole = () =>
    consoleLogs
      .map((args) => args[0])
      .filter((s) => typeof s === "string" && s.startsWith("__KARERE_NOTIF__:"))
      .map((s) => JSON.parse(s.slice("__KARERE_NOTIF__:".length)));

  return {
    context,
    window: windowObj,
    OrigNotification,
    ServiceWorkerRegistration,
    timers,
    abortedControllers,
    fetchCalls,
    ipcSent,
    notifsFromConsole,
    nativeNotifCalls: () => nativeNotifCalls,
    nativeSwShowCalls: () => nativeSwShowCalls,
    runPagePatch: () => vm.runInContext(PAGE_PATCH, context, { filename: "cdp_page_patch.js" }),
    runObserver: () => vm.runInContext(observerSource, context, { filename: "10-notification-observer.js" }),
  };
}

function makeSwEnv({ fetchImpl } = {}) {
  const timers = createFakeTimers();
  const { FakeAbortController, FakeFileReader, abortedControllers } = makeFakeClasses();
  const consoleLogs = [];
  const fetchCalls = [];
  let nativeProtoShowCalls = 0;

  function SwReg() {}
  SwReg.prototype.showNotification = function () {
    nativeProtoShowCalls++;
    return Promise.resolve();
  };
  const regInstance = new SwReg();

  const selfObj = {
    location: { href: "https://web.whatsapp.com/serviceworker.js" },
    ServiceWorkerRegistration: SwReg,
    registration: regInstance,
  };

  const context = {
    self: selfObj,
    URL,
    Date: timers.FakeDate,
    setTimeout: timers.setTimeout,
    clearTimeout: timers.clearTimeout,
    AbortController: FakeAbortController,
    FileReader: FakeFileReader,
    fetch: (url, init) => {
      fetchCalls.push({ url, init });
      if (fetchImpl) return fetchImpl(url, init);
      return Promise.resolve({
        ok: true,
        blob: () => Promise.resolve({ _dataUrl: "data:image/jpeg;base64,/9j/4AAQ" }),
      });
    },
    console: {
      log: (...args) => consoleLogs.push(args),
      warn: () => {},
      error: () => {},
    },
  };
  vm.createContext(context);

  const notifsFromConsole = () =>
    consoleLogs
      .map((args) => args[0])
      .filter((s) => typeof s === "string" && s.startsWith("__KARERE_NOTIF__:"))
      .map((s) => JSON.parse(s.slice("__KARERE_NOTIF__:".length)));

  return {
    context,
    self: selfObj,
    SwReg,
    regInstance,
    timers,
    abortedControllers,
    fetchCalls,
    notifsFromConsole,
    nativeProtoShowCalls: () => nativeProtoShowCalls,
    runSwPatch: () => vm.runInContext(SW_PATCH, context, { filename: "cdp_sw_patch.js" }),
  };
}

(async () => {
  // 1. PAGE_PATCH: new Notification() emits __KARERE_NOTIF__, preserves static properties and requestPermission `this`.
  {
    const env = makePageEnv();
    assert.equal(env.runPagePatch(), "patched-page");
    assert.equal(env.window.Notification.permission, "granted");
    assert.equal(env.window.Notification.maxActions, 2);
    assert.equal(await env.window.Notification.requestPermission(), "granted");

    const stub = vm.runInContext(
      `new window.Notification("Alice", { body: "Hi there", tag: "chat-1", dir: "rtl", lang: "en", silent: false, renotify: true, requireInteraction: true })`,
      env.context
    );
    assert.equal(stub.title, "Alice");
    assert.equal(stub.body, "Hi there");
    assert.equal(stub.tag, "chat-1");
    assert.equal(stub.dir, "rtl");
    assert.equal(stub.lang, "en");
    assert.equal(stub.silent, false);
    assert.equal(stub.renotify, true);
    assert.equal(stub.requireInteraction, true);
    assert.equal(env.nativeNotifCalls(), 0);

    await flush();
    assert.deepEqual(env.notifsFromConsole(), [
      { title: "Alice", body: "Hi there", tag: "chat-1", icon: "" },
    ]);
  }

  // 2. PAGE_PATCH: ServiceWorkerRegistration.prototype.showNotification & getNotifications & deferred close.
  {
    const env = makePageEnv();
    assert.equal(env.runPagePatch(), "patched-page");
    const proto = env.ServiceWorkerRegistration.prototype;
    assert.equal(proto.showNotification.__karere, true);
    assert.equal(proto.getNotifications.__karere, true);

    const reg = new env.ServiceWorkerRegistration();
    // Create a page Notification stub as well; getNotifications must only return SW stubs.
    vm.runInContext(`new window.Notification("Page", { body: "p", tag: "page-tag" })`, env.context);
    const p = reg.showNotification("Bob", {
      body: "SW message",
      tag: "chat-2",
      data: { notificationBannerKey: "swbanner:abc:1" },
    });
    assert.ok(p && typeof p.then === "function");
    await p;
    assert.equal(env.nativeSwShowCalls(), 0);

    await flush();
    const emitted = env.notifsFromConsole();
    assert.equal(emitted.length, 2);
    assert.deepEqual(emitted[1], { title: "Bob", body: "SW message", tag: "chat-2", icon: "" });

    const matched = await reg.getNotifications({ tag: "chat-2" });
    assert.equal(matched.length, 1);
    assert.equal(matched[0].tag, "chat-2");
    assert.deepEqual(matched[0].data, { notificationBannerKey: "swbanner:abc:1" });

    const allSw = await reg.getNotifications();
    assert.equal(allSw.length, 1);
    assert.equal(allSw[0].tag, "chat-2");
    assert.deepEqual(await reg.getNotifications({ tag: "page-tag" }), []);

    // Close after TIDY_MS (10s) + deferred close report (1s) emits close event.
    env.timers.advanceTime(10_500);
    matched[0].close();
    assert.deepEqual(await reg.getNotifications({ tag: "chat-2" }), []);
    env.timers.advanceTime(1_000);
    await flush();
    const events = env.notifsFromConsole();
    assert.deepEqual(events[events.length - 1], { event: "close", tag: "chat-2" });
  }

  // 3. PAGE_PATCH: stalled fetch in resolveIcon aborts and still emits with icon: "".
  {
    const env = makePageEnv({
      fetchImpl: () => new Promise(() => {}),
    });
    env.runPagePatch();
    vm.runInContext(
      `new window.Notification("Carol", { body: "Slow avatar", tag: "chat-3", icon: "https://pps.whatsapp.net/v/a.jpg" })`,
      env.context
    );
    await flush();
    assert.equal(env.notifsFromConsole().length, 0);
    assert.equal(env.fetchCalls.length, 1);

    env.timers.advanceTime(1_500);
    await flush();
    assert.equal(env.abortedControllers.length, 1);
    assert.equal(env.abortedControllers[0].aborted, true);
    assert.deepEqual(env.notifsFromConsole(), [
      { title: "Carol", body: "Slow avatar", tag: "chat-3", icon: "" },
    ]);
  }

  // 4. PAGE_PATCH: resolveIcon allows blob: & whatsapp.net, short-circuits data:, blocks untrusted hosts.
  {
    const env = makePageEnv({
      fetchImpl: (url) =>
        Promise.resolve({
          ok: true,
          blob: () => Promise.resolve({ _dataUrl: `data:image/png;base64,FROM:${url}` }),
        }),
    });
    env.runPagePatch();
    const reg = new env.ServiceWorkerRegistration();

    await reg.showNotification("D1", { body: "b", tag: "t-data", icon: "data:image/png;base64,AA==" });
    await reg.showNotification("D2", { body: "b", tag: "t-evil", icon: "https://evil.example/a.png" });
    await reg.showNotification("D3", { body: "b", tag: "t-blob", icon: "blob:https://web.whatsapp.com/123" });
    await reg.showNotification("D4", { body: "b", tag: "t-wa", icon: "https://pps.whatsapp.net/avatar.png" });
    await flush();

    assert.deepEqual(
      env.fetchCalls.map((c) => c.url),
      ["blob:https://web.whatsapp.com/123", "https://pps.whatsapp.net/avatar.png"]
    );
    assert.equal(env.timers.clearedCount(), 2, "completed fetches must clear timeout timers");
    assert.equal(env.timers.activeCount(), 0);
    const byTag = new Map(env.notifsFromConsole().map((n) => [n.tag, n]));
    assert.equal(byTag.size, 4);
    assert.deepEqual(byTag.get("t-data"), { title: "D1", body: "b", tag: "t-data", icon: "data:image/png;base64,AA==" });
    assert.deepEqual(byTag.get("t-evil"), { title: "D2", body: "b", tag: "t-evil", icon: "" });
    assert.deepEqual(byTag.get("t-blob"), { title: "D3", body: "b", tag: "t-blob", icon: "data:image/png;base64,FROM:blob:https://web.whatsapp.com/123" });
    assert.deepEqual(byTag.get("t-wa"), { title: "D4", body: "b", tag: "t-wa", icon: "data:image/png;base64,FROM:https://pps.whatsapp.net/avatar.png" });
  }

  // 5. PAGE_PATCH: duplicate empty-body suppression (BODY_TTL_MS) & early-close suppression (TIDY_MS).
  {
    const env = makePageEnv();
    env.runPagePatch();

    const realStub = vm.runInContext(
      `new window.Notification("Eve", { body: "Real body", tag: "chat-5" })`,
      env.context
    );
    const dupStub = vm.runInContext(
      `new window.Notification("Eve", { body: "", tag: "chat-5" })`,
      env.context
    );
    await flush();
    assert.equal(env.notifsFromConsole().length, 1);

    // Closing the skipped duplicate or tidying up within TIDY_MS must NOT emit a close event.
    dupStub.close();
    realStub.close();
    env.timers.advanceTime(2_000);
    await flush();
    assert.equal(env.notifsFromConsole().length, 1);

    // Activation still works via __karereActivateNotif if still live; test fresh stub click & host close.
    const clicks = [];
    const liveStub = vm.runInContext(
      `new window.Notification("Frank", { body: "Ping", tag: "chat-6" })`,
      env.context
    );
    liveStub.onclick = () => clicks.push("clicked");
    env.window.__karereActivateNotif("chat-6");
    assert.deepEqual(clicks, ["clicked"]);
    env.window.__karereCloseNotif("chat-6");
    assert.equal(liveStub._closed, true);
  }

  // 6. PAGE_PATCH: idempotent on second run.
  {
    const env = makePageEnv();
    assert.equal(env.runPagePatch(), "patched-page");
    const notifBefore = env.window.Notification;
    const swShowBefore = env.ServiceWorkerRegistration.prototype.showNotification;
    const swGetBefore = env.ServiceWorkerRegistration.prototype.getNotifications;
    assert.equal(env.runPagePatch(), "already");
    assert.equal(env.window.Notification, notifBefore);
    assert.equal(env.ServiceWorkerRegistration.prototype.showNotification, swShowBefore);
    assert.equal(env.ServiceWorkerRegistration.prototype.getNotifications, swGetBefore);
  }

  // 7. Interaction: PAGE_PATCH first -> 10-notification-observer.js is a complete no-op.
  {
    const env = makePageEnv();
    assert.equal(env.runPagePatch(), "patched-page");
    const notifBefore = env.window.Notification;
    const swShowBefore = env.ServiceWorkerRegistration.prototype.showNotification;
    const closeBefore = env.window.__karereCloseNotif;
    const activateBefore = env.window.__karereActivateNotif;

    env.runObserver();
    assert.equal(env.window.Notification, notifBefore);
    assert.equal(env.ServiceWorkerRegistration.prototype.showNotification, swShowBefore);
    assert.equal(env.window.__karereCloseNotif, closeBefore);
    assert.equal(env.window.__karereActivateNotif, activateBefore);
    assert.equal(env.window.__karereNotifObserverInstalled, undefined);

    // Reverse order: observer runs first, then PAGE_PATCH cleanly takes over both surfaces.
    const rev = makePageEnv();
    rev.runObserver();
    assert.equal(rev.window.__karereNotifObserverInstalled, true);
    assert.equal(rev.runPagePatch(), "patched-page");
    assert.equal(rev.ServiceWorkerRegistration.prototype.showNotification.__karere, true);
    assert.equal(rev.ServiceWorkerRegistration.prototype.getNotifications.__karere, true);
    assert.equal(await rev.window.Notification.requestPermission(), "granted");

    const reg = new rev.ServiceWorkerRegistration();
    await reg.showNotification("Grace", { body: "Hi", tag: "chat-7" });
    await flush();
    assert.equal(rev.ipcSent.length, 0);
    assert.deepEqual(rev.notifsFromConsole(), [
      { title: "Grace", body: "Hi", tag: "chat-7", icon: "" },
    ]);
  }

  // 8. 10-notification-observer.js standalone fallback: intercepts both Notification and SW showNotification + timeouts.
  {
    const env = makePageEnv({
      fetchImpl: () => new Promise(() => {}),
    });
    env.runObserver();
    assert.equal(env.window.__karereNotifObserverInstalled, true);
    assert.equal(env.window.Notification.permission, "granted");
    assert.equal(await env.window.Notification.requestPermission(), "granted");

    const stub = vm.runInContext(
      `new window.Notification("Heidi", { body: "Fallback", tag: "fb-1" })`,
      env.context
    );
    const reg = new env.ServiceWorkerRegistration();
    await reg.showNotification("Ivan", {
      body: "SW fallback",
      tag: "fb-2",
      icon: "https://pps.whatsapp.net/slow.jpg",
      data: { key: "k1" },
    });
    await flush();

    // fb-1 resolved immediately (no icon); fb-2 is still waiting on fetch timeout.
    assert.deepEqual(env.ipcSent, [
      {
        name: "NotificationSeen",
        payload: { account_id: "", title: "Heidi", body: "Fallback", icon: null, tag: "fb-1" },
      },
    ]);

    env.timers.advanceTime(1_500);
    await flush();
    assert.equal(env.abortedControllers.length, 1);
    assert.equal(env.ipcSent.length, 2);
    assert.deepEqual(env.ipcSent[1], {
      name: "NotificationSeen",
      payload: { account_id: "", title: "Ivan", body: "SW fallback", icon: null, tag: "fb-2" },
    });

    const swNotifs = await reg.getNotifications({ tag: "fb-2" });
    assert.equal(swNotifs.length, 1);
    assert.deepEqual(swNotifs[0].data, { key: "k1" });

    stub.close();
    swNotifs[0].close();
    assert.deepEqual(env.ipcSent.slice(2), [
      { name: "NotificationClosed", payload: { tag: "fb-1" } },
      { name: "NotificationClosed", payload: { tag: "fb-2" } },
    ]);
  }

  // 9. SW_PATCH: prototype & instance patching, icon cases, timeout + abort, and unique fallback tags.
  {
    const env = makeSwEnv({
      fetchImpl: (url) => {
        if (url.includes("hang")) return new Promise(() => {});
        if (url.includes("reject")) return Promise.reject(new Error("network"));
        return Promise.resolve({
          ok: true,
          blob: () => Promise.resolve({ _dataUrl: `data:image/jpeg;base64,OK:${url}` }),
        });
      },
    });
    assert.equal(env.runSwPatch(), "patched:[proto]");
    assert.equal(env.SwReg.prototype.showNotification.__karere, true);
    assert.equal(env.regInstance.showNotification.__karere, true);
    assert.equal(env.runSwPatch(), "patched:[]");

    // Own-property fallback patching if prototype wasn't patched first.
    const ownEnv = makeSwEnv();
    ownEnv.regInstance.showNotification = function () {};
    assert.equal(ownEnv.runSwPatch(), "patched:[proto,instance]");

    await env.regInstance.showNotification("NoTag1", { body: "a" });
    await env.regInstance.showNotification("NoTag2", { body: "b", icon: "data:image/png;base64,ZZ==" });
    await env.regInstance.showNotification("Blob", { body: "c", tag: "sw-blob", icon: "blob:https://web.whatsapp.com/9" });
    await env.regInstance.showNotification("Evil", { body: "d", tag: "sw-evil", icon: "https://evil.example/x.png" });
    await env.regInstance.showNotification("Reject", { body: "e", tag: "sw-rej", icon: "https://pps.whatsapp.net/reject.jpg" });
    await env.regInstance.showNotification("Allowed", { body: "f", tag: "sw-ok", icon: "https://pps.whatsapp.net/ok.jpg" });
    await env.regInstance.showNotification("Hang", { body: "g", tag: "sw-hang", icon: "https://pps.whatsapp.net/hang.jpg" });
    await flush();

    // 6 finished immediately; Hang is still awaiting timeout.
    assert.equal(env.notifsFromConsole().length, 6);
    env.timers.advanceTime(1_500);
    await flush();
    assert.equal(env.abortedControllers.length, 1);
    assert.equal(env.nativeProtoShowCalls(), 0);
    assert.equal(env.timers.activeCount(), 0);

    const all = env.notifsFromConsole();
    assert.equal(all.length, 7);
    const byTitle = new Map(all.map((n) => [n.title, n]));
    const noTag1 = byTitle.get("NoTag1");
    const noTag2 = byTitle.get("NoTag2");
    assert.ok(noTag1 && noTag2);
    assert.notEqual(noTag1.tag, "");
    assert.notEqual(noTag2.tag, "");
    assert.notEqual(noTag1.tag, noTag2.tag, "omitted tags must get unique generated tags");
    assert.deepEqual(noTag1, { title: "NoTag1", body: "a", tag: noTag1.tag, icon: "" });
    assert.deepEqual(noTag2, { title: "NoTag2", body: "b", tag: noTag2.tag, icon: "data:image/png;base64,ZZ==" });
    assert.deepEqual(byTitle.get("Blob"), { title: "Blob", body: "c", tag: "sw-blob", icon: "data:image/jpeg;base64,OK:blob:https://web.whatsapp.com/9" });
    assert.deepEqual(byTitle.get("Evil"), { title: "Evil", body: "d", tag: "sw-evil", icon: "" });
    assert.deepEqual(byTitle.get("Reject"), { title: "Reject", body: "e", tag: "sw-rej", icon: "" });
    assert.deepEqual(byTitle.get("Allowed"), { title: "Allowed", body: "f", tag: "sw-ok", icon: "data:image/jpeg;base64,OK:https://pps.whatsapp.net/ok.jpg" });
    assert.deepEqual(byTitle.get("Hang"), { title: "Hang", body: "g", tag: "sw-hang", icon: "" });
    assert.deepEqual(
      env.fetchCalls.map((c) => c.url),
      [
        "blob:https://web.whatsapp.com/9",
        "https://pps.whatsapp.net/reject.jpg",
        "https://pps.whatsapp.net/ok.jpg",
        "https://pps.whatsapp.net/hang.jpg",
      ]
    );
  }

  console.log("notification bridge: ok");
})().catch((err) => {
  console.error(err);
  process.exit(1);
});
