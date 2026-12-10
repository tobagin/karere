// Drag handle on the right edge of WhatsApp's left column (chat list, calls,
// status, communities, settings...) so it can be made narrower or wider.
// Double-click the handle to restore WhatsApp's default width. From the
// keyboard: Tab to the handle, Left/Right resize (Shift for bigger steps),
// Home/End jump to the narrowest/widest, Enter restores the default. The width is
// stored in localStorage, so each account (own RequestContext) keeps its own.
//
// WhatsApp's class names are obfuscated and change often, so the column is
// found by structure and geometry, never by class: the ancestor of #side that
// is a narrow child of a flex/grid row, plus any visible panel that starts at
// the same left edge (the calls/status/settings panels overlay the chat list).
(function () {
  "use strict";

  if (window.top !== window) return;
  if (window.__karereSidebarResizeInstalled) return;
  window.__karereSidebarResizeInstalled = true;

  var STORAGE_KEY = "karere-sidebar-width";
  var TAG = "data-karere-sidebar";
  var ROOT_FLAG = "data-karere-sidebar-resized";
  var MIN_WIDTH = 220; // narrower than this, chat rows become unreadable
  var MIN_MAIN = 360; // keep the conversation pane usable
  var HANDLE_WIDTH = 6;
  var KEY_STEP = 16;
  var KEY_STEP_LARGE = 64;

  var column = null; // the chat-list column (anchor for geometry)
  var handle = null;
  var dragging = false;
  var width = readStored();

  function readStored() {
    try {
      var v = parseInt(localStorage.getItem(STORAGE_KEY), 10);
      return v > 0 ? v : null;
    } catch (_e) {
      return null;
    }
  }

  function store(v) {
    try {
      if (v == null) localStorage.removeItem(STORAGE_KEY);
      else if (Number.isFinite(v)) localStorage.setItem(STORAGE_KEY, String(Math.round(v)));
    } catch (_e) {}
  }

  function installStyle() {
    if (document.getElementById("karere-sidebar-resize")) return;
    var style = document.createElement("style");
    style.id = "karere-sidebar-resize";
    style.textContent =
      "html[" + ROOT_FLAG + "] [" + TAG + "] {" +
      "  box-sizing: border-box !important;" +
      "  flex: 0 0 var(--karere-sidebar-width) !important;" +
      "  width: var(--karere-sidebar-width) !important;" +
      "  min-width: var(--karere-sidebar-width) !important;" +
      "  max-width: var(--karere-sidebar-width) !important;" +
      "}" +
      "#karere-sidebar-handle {" +
      "  position: fixed; z-index: 2147483000; width: " + HANDLE_WIDTH + "px;" +
      "  cursor: col-resize; background: transparent; touch-action: none;" +
      "  transition: background-color 120ms;" +
      "}" +
      "#karere-sidebar-handle:focus { outline: none; }" +
      "#karere-sidebar-handle:hover, #karere-sidebar-handle.karere-dragging {" +
      "  background: rgba(127, 127, 127, 0.35);" +
      "}" +
      "#karere-sidebar-handle:focus-visible {" +
      "  background: rgba(127, 127, 127, 0.5);" +
      "  outline: 2px solid #25d366; outline: 2px solid AccentColor;" +
      "  outline-offset: -1px;" +
      "}" +
      "html.karere-sidebar-dragging, html.karere-sidebar-dragging * {" +
      "  cursor: col-resize !important; user-select: none !important;" +
      "}";
    (document.head || document.documentElement).appendChild(style);
  }

  // Single-pane mobile layout (js-deferred/mobile_responsive.js) manages the
  // columns itself; a resize handle would fight it.
  function disabled() {
    return window.__karereMobileApplied === true;
  }

  function usable() {
    return !!(column && column.isConnected && column.parentElement && !disabled());
  }

  function isRow(el) {
    var d = getComputedStyle(el).display;
    return d.indexOf("flex") !== -1 || d.indexOf("grid") !== -1;
  }

  function findColumn() {
    var side = document.getElementById("side") || document.getElementById("pane-side");
    if (!side) return column && column.isConnected ? column : null;
    if (column && column.isConnected && column.contains(side)) return column;
    var el = side;
    while (el && el.parentElement && el.parentElement !== document.body) {
      var parent = el.parentElement;
      if (el.getBoundingClientRect().width > 0 && isRow(parent) && hasVisibleSibling(el)) {
        return el;
      }
      el = parent;
    }
    return null;
  }

  // The conversation pane (or its placeholder) sits next to the column.
  function hasVisibleSibling(el) {
    var siblings = el.parentElement.children;
    for (var i = 0; i < siblings.length; i++) {
      var s = siblings[i];
      if (s === el || s.id === "karere-sidebar-handle") continue;
      var r = s.getBoundingClientRect();
      if (r.width > 100 && r.height > 0 && r.left >= el.getBoundingClientRect().right - 2) {
        return true;
      }
    }
    return false;
  }

  function visible(r) {
    return r.width > 0 && r.height > 0;
  }

  // Tag the column and every visible sibling panel that shares its left edge
  // and looks like a sidebar (not full-width, near full height). Descend one
  // level into a sibling that starts there but spans more than a sidebar.
  function tagPanels(col) {
    if (!col.hasAttribute(TAG)) col.setAttribute(TAG, "");
    var parent = col.parentElement;
    var cr = col.getBoundingClientRect();
    var pr = parent.getBoundingClientRect();
    if (!visible(cr)) return;
    var maxW = pr.width * 0.75;
    var minH = pr.height * 0.5;
    var check = function (el, depth) {
      if (el === col || el.id === "karere-sidebar-handle" || el.hasAttribute(TAG)) return;
      var r = el.getBoundingClientRect();
      if (!visible(r) || r.height < minH) return;
      if (r.width > maxW) {
        // A full-width layer (WhatsApp stacks one behind the chat list for
        // the calls/status panels) holds its own 30% panel; the 1px border
        // of the pane beside it shows through if that panel keeps its width.
        if (depth === 0) {
          for (var i = 0; i < el.children.length; i++) check(el.children[i], 1);
        }
        return;
      }
      if (Math.abs(r.left - cr.left) > 2 || r.width < 150) return;
      if (el.querySelector("#main")) return;
      el.setAttribute(TAG, "");
    };
    for (var i = 0; i < parent.children.length; i++) check(parent.children[i], 0);
  }

  function maxWidth() {
    var parent = column && column.isConnected ? column.parentElement : null;
    if (!parent) return null;
    var pr = parent.getBoundingClientRect();
    var cr = column.getBoundingClientRect();
    var max = pr.right - cr.left - MIN_MAIN;
    // A right-hand drawer shrinks #main, not the row.
    var main = document.getElementById("main");
    if (main && parent.contains(main)) {
      var mr = main.getBoundingClientRect();
      if (visible(mr)) max = Math.min(max, cr.width + mr.width - MIN_MAIN);
    }
    return max;
  }

  // Too narrow for both MIN_WIDTH and MIN_MAIN: leave the layout to WhatsApp.
  function cramped() {
    var max = maxWidth();
    return max != null && max < MIN_WIDTH;
  }

  function clamp(v) {
    if (typeof v !== "number" || !Number.isFinite(v)) return null;
    var max = maxWidth();
    if (max != null && max < MIN_WIDTH) return null;
    v = Math.max(v, MIN_WIDTH);
    return max == null ? v : Math.min(v, max);
  }

  function applyWidth() {
    var root = document.documentElement;
    var w = width == null ? null : clamp(width);
    if (w == null || disabled()) {
      root.removeAttribute(ROOT_FLAG);
      root.style.removeProperty("--karere-sidebar-width");
      return;
    }
    root.style.setProperty("--karere-sidebar-width", Math.round(w) + "px");
    root.setAttribute(ROOT_FLAG, "");
  }

  // #side stays mounted behind the media viewer, status viewer and modals.
  function edgeCovered(r) {
    if (document.fullscreenElement) return true;
    if (typeof document.elementsFromPoint !== "function") return false;
    var row = column.parentElement;
    var x = r.right + 1;
    var ys = [0.25, 0.5, 0.75];
    for (var i = 0; i < ys.length; i++) {
      var stack = document.elementsFromPoint(x, r.top + r.height * ys[i]);
      var top = null;
      for (var j = 0; j < stack.length; j++) {
        if (stack[j] !== handle) {
          top = stack[j];
          break;
        }
      }
      if (!top || !row.contains(top)) return true;
      if (top.closest && top.closest('[role="dialog"], [aria-modal="true"]')) return true;
    }
    return false;
  }

  function placeHandle() {
    if (!handle) return;
    var r = column && column.isConnected ? column.getBoundingClientRect() : null;
    if (disabled() || !r || !visible(r) || cramped() || (!dragging && edgeCovered(r))) {
      handle.style.display = "none";
      return;
    }
    handle.style.display = "block";
    // Sit mostly over the conversation pane so the chat list's scrollbar,
    // which hugs the column's right edge, stays clickable.
    handle.style.left = Math.round(r.right - 2) + "px";
    handle.style.top = Math.round(r.top) + "px";
    handle.style.height = Math.round(r.height) + "px";
    handle.setAttribute("aria-valuemin", String(MIN_WIDTH));
    handle.setAttribute("aria-valuemax", String(Math.round(Math.max(MIN_WIDTH, maxWidth()))));
    handle.setAttribute("aria-valuenow", String(Math.round(r.width)));
    handle.setAttribute("aria-valuetext", Math.round(r.width) + " pixels");
  }

  function setWidth(v) {
    var w = clamp(v);
    if (w == null) {
      if (cramped()) {
        applyWidth();
        placeHandle();
      }
      return;
    }
    width = w;
    applyWidth();
    placeHandle();
  }

  function resetWidth() {
    width = null;
    store(null);
    applyWidth();
    requestAnimationFrame(placeHandle);
  }

  function createHandle() {
    handle = document.createElement("div");
    handle.id = "karere-sidebar-handle";
    handle.setAttribute("role", "separator");
    handle.setAttribute("aria-orientation", "vertical");
    handle.setAttribute("aria-label", "Resize sidebar");
    handle.tabIndex = 0;
    handle.style.display = "none";

    var startX = 0;
    var startW = 0;

    handle.addEventListener("pointerdown", function (e) {
      if (e.button !== 0 || !usable()) return;
      var w = column.getBoundingClientRect().width;
      if (!(w > 0)) return;
      e.preventDefault();
      e.stopPropagation();
      // Capture first so a throw cannot leave `dragging` stuck.
      try {
        handle.setPointerCapture(e.pointerId);
      } catch (_e) {
        return;
      }
      dragging = true;
      startX = e.clientX;
      startW = w;
      handle.classList.add("karere-dragging");
      document.documentElement.classList.add("karere-sidebar-dragging");
    });
    handle.addEventListener("pointermove", function (e) {
      if (!dragging) return;
      setWidth(startW + (e.clientX - startX));
      if (cramped()) end(e);
    });
    var end = function (e) {
      if (!dragging) return;
      dragging = false;
      try {
        handle.releasePointerCapture(e.pointerId);
      } catch (_e) {}
      handle.classList.remove("karere-dragging");
      document.documentElement.classList.remove("karere-sidebar-dragging");
      store(width);
      scan();
    };
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
    handle.addEventListener("lostpointercapture", end);
    handle.addEventListener("dblclick", function (e) {
      e.preventDefault();
      resetWidth();
    });
    handle.addEventListener("keydown", function (e) {
      if (dragging || !usable() || e.ctrlKey || e.altKey || e.metaKey) return;
      var current = column.getBoundingClientRect().width;
      if (!(current > 0)) return;
      var step = e.shiftKey ? KEY_STEP_LARGE : KEY_STEP;
      if (e.key === "ArrowLeft") setWidth(current - step);
      else if (e.key === "ArrowRight") setWidth(current + step);
      else if (e.key === "Home") setWidth(MIN_WIDTH);
      else if (e.key === "End") setWidth(maxWidth());
      else if (e.key === "Enter") resetWidth();
      else return;
      e.preventDefault();
      e.stopPropagation();
      store(width); // null after Enter, which clears the saved width
    });
    document.body.appendChild(handle);
  }

  function scan() {
    if (dragging) return;
    try {
      if (!document.body) return;
      if (!handle || !handle.isConnected) createHandle();
      var col = disabled() ? null : findColumn();
      column = col;
      if (col) tagPanels(col);
      applyWidth();
      placeHandle();
    } catch (_e) {
      /* Layout sugar must never disturb the page. */
    }
  }

  function start() {
    installStyle();
    scan();
    window.addEventListener("resize", scan);
    // Panels (calls, status, settings) mount and unmount as the user
    // navigates; a mouse release is the cheap moment to look again.
    document.addEventListener("click", function () {
      requestAnimationFrame(scan);
      setTimeout(scan, 300);
    }, true);
    // ponytail: a 1 s poll covers login, account switches and keyboard
    // navigation; it reads a handful of rects, so it is cheaper than watching
    // every DOM mutation WhatsApp makes.
    setInterval(scan, 1000);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start, { once: true });
  } else {
    start();
  }
})();
