// notification_observer.js — re-brand Web Notifications as Karere.
//
// `new Notification()` and page-side `registration.showNotification()` would be
// attributed to "Chromium". Replace window.Notification with a Proxy and patch
// ServiceWorkerRegistration.prototype.showNotification/getNotifications in the
// page realm so banners are suppressed, forwarded via NotificationSeen (browser
// re-emits a branded gio::Notification), and backed by Notification-shaped
// stubs so onclick/close()/addEventListener keep working. Host drives the stub
// via __karereCloseNotif(tag) (withdraw) and __karereActivateNotif(tag) (open chat).
//
// SCOPE: fallback for the page realm (`new Notification()` and page-originated
// `ServiceWorkerRegistration.prototype.showNotification`); service-worker-realm
// calls are intercepted by src/cdp.rs, which also supersedes this script when
// `window.__karereNotifPatched` is already set.
(function () {
  "use strict";

  if (window.__karereNotifPatched || window.__karereNotifObserverInstalled) return;
  window.__karereNotifObserverInstalled = true;

  var ICON_TIMEOUT_MS = 1500;

  // Reuse the bootstrap bridge; fall back to the raw native binding.
  function send(name, payload) {
    try {
      if (window.karere && typeof window.karere.send === "function") {
        window.karere.send(name, payload === undefined ? "" : JSON.stringify(payload));
      } else if (typeof window.karere_send === "function") {
        window.karere_send(name, payload === undefined ? "" : JSON.stringify(payload));
      }
    } catch (e) {
      /* channel unavailable — drop silently */
    }
  }

  try {
    var OrigNotification = window.Notification;
    var hasNotif = typeof OrigNotification === "function";
    var swCtor = window.ServiceWorkerRegistration;
    var swProto = swCtor && swCtor.prototype;
    var hasSwShow = !!(swProto && typeof swProto.showNotification === "function");
    if (!hasNotif && !hasSwShow) {
      // no Notification API here
      return;
    }

    // Live stubs keyed by tag (host closes/activates by tag; repeat tags
    // collapse onto one entry).
    var liveByTag = new Map();
    var tagSeq = 0;

    // Notification-shaped stand-in (we never construct the real Notification).
    function NotifStub(title, opts) {
      opts = opts || {};
      this.title = title == null ? "" : String(title);
      this.body = opts.body == null ? "" : String(opts.body);
      this.icon = opts.icon == null ? "" : String(opts.icon);
      this.tag = opts.tag == null ? "__karere_" + (++tagSeq) : String(opts.tag);
      this.data = opts.data;
      this.dir = opts.dir == null ? "auto" : String(opts.dir);
      this.lang = opts.lang == null ? "" : String(opts.lang);
      this.silent = opts.silent == null ? null : !!opts.silent;
      this.renotify = !!opts.renotify;
      this.requireInteraction = !!opts.requireInteraction;
      this.onclick = null;
      this.onclose = null;
      this.onerror = null;
      this.onshow = null;
      this._listeners = { click: [], close: [], show: [], error: [] };
      this._closed = false;
      this._fromSw = false;
    }
    NotifStub.prototype.addEventListener = function (type, cb) {
      if (this._listeners[type] && typeof cb === "function") {
        this._listeners[type].push(cb);
      }
    };
    NotifStub.prototype.removeEventListener = function (type, cb) {
      var list = this._listeners[type];
      if (!list) return;
      var i = list.indexOf(cb);
      if (i >= 0) list.splice(i, 1);
    };
    NotifStub.prototype.dispatchEvent = function (event) {
      var type = event && event.type;
      var handler = this["on" + type];
      try {
        if (typeof handler === "function") handler.call(this, event);
      } catch (e) {}
      var list = this._listeners[type] || [];
      for (var i = 0; i < list.length; i++) {
        try {
          list[i].call(this, event);
        } catch (e) {}
      }
      return true;
    };
    NotifStub.prototype._fire = function (type) {
      var event;
      try {
        event = new Event(type);
      } catch (e) {
        event = { type: type, target: this };
      }
      this.dispatchEvent(event);
    };
    NotifStub.prototype.close = function () {
      if (this._closed) return;
      this._closed = true;
      liveByTag.delete(this.tag);
      send("NotificationClosed", { tag: this.tag });
      this._fire("close");
    };

    // Only resolve icons we trust: same-origin blobs and WhatsApp avatar hosts.
    // A notification's `icon` is page/sender-influenceable; fetching an arbitrary
    // URL here would be a credentialed cross-origin fetch (SSRF/cache-probe) and
    // would feed attacker bytes to the host image decoder. Reject everything else.
    function iconAllowed(url) {
      if (/^blob:/i.test(url)) return true;
      try {
        var base = typeof location !== "undefined" && location.href ? location.href : undefined;
        return /(^|\.)whatsapp\.(net|com)$/i.test(new URL(url, base).hostname);
      } catch (e) {
        return false;
      }
    }

    // Resolve avatar URL to an inline data URL: the browser can't re-fetch a
    // blob:/authenticated URL. Falls back to null on failure or timeout.
    function resolveIcon(url) {
      if (!url) return Promise.resolve(null);
      var s = String(url);
      if (/^data:/i.test(s)) return Promise.resolve(s);
      if (!iconAllowed(s)) return Promise.resolve(null);
      return new Promise(function (resolve) {
        var settled = false;
        var ac = typeof AbortController === "function" ? new AbortController() : null;
        var timer = setTimeout(function () {
          if (ac) {
            try {
              ac.abort();
            } catch (e) {}
          }
          finish(null);
        }, ICON_TIMEOUT_MS);
        function finish(val) {
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          resolve(typeof val === "string" ? val : null);
        }
        try {
          (ac ? fetch(s, { signal: ac.signal }) : fetch(s))
            .then(function (r) {
              return r && r.ok ? r.blob() : null;
            })
            .then(function (blob) {
              if (!blob) {
                finish(null);
                return;
              }
              var reader = new FileReader();
              reader.onloadend = function () {
                finish(typeof reader.result === "string" ? reader.result : null);
              };
              reader.onerror = function () {
                finish(null);
              };
              reader.readAsDataURL(blob);
            })
            .catch(function () {
              finish(null);
            });
        } catch (e) {
          finish(null);
        }
      });
    }

    function construct(title, opts, fromSw) {
      var stub = new NotifStub(title, opts);
      stub._fromSw = !!fromSw;
      // Overwrite any prior stub for this tag (WhatsApp reuses tags per chat).
      liveByTag.set(stub.tag, stub);

      resolveIcon(stub.icon).then(function (icon) {
        send("NotificationSeen", {
          // Empty: the browser side resolves the account from its own browser id.
          account_id: "",
          title: stub.title,
          body: stub.body,
          icon: icon,
          tag: stub.tag,
        });
      });
      return stub;
    }

    if (hasNotif) {
      // Proxy: `construct` re-brands; get/set/has forward so .permission and
      // requestPermission() keep native behaviour without losing `this`.
      var ProxyNotification = new Proxy(OrigNotification, {
        construct: function (_target, args) {
          return construct(args[0], args[1], false);
        },
        get: function (target, prop) {
          var val = Reflect.get(target, prop, target);
          return prop === "requestPermission" && typeof val === "function" ? val.bind(target) : val;
        },
        set: function (target, prop, value) {
          return Reflect.set(target, prop, value, target);
        },
        has: function (target, prop) {
          return Reflect.has(target, prop);
        },
      });

      try {
        Object.defineProperty(window, "Notification", {
          configurable: true,
          writable: true,
          value: ProxyNotification,
        });
      } catch (e) {
        window.Notification = ProxyNotification;
      }
    }

    if (
      hasSwShow &&
      !swProto.showNotification.__karere &&
      !swProto.showNotification.__karereObserver
    ) {
      var swShow = function (title, opts) {
        construct(title, opts, true);
        return Promise.resolve();
      };
      swShow.__karereObserver = true;
      try {
        Object.defineProperty(swProto, "showNotification", {
          configurable: true,
          writable: true,
          value: swShow,
        });
      } catch (e) {
        swProto.showNotification = swShow;
      }

      if (
        typeof swProto.getNotifications === "function" &&
        !swProto.getNotifications.__karere &&
        !swProto.getNotifications.__karereObserver
      ) {
        var origGet = swProto.getNotifications;
        var swGet = function (filter) {
          var nativePromise;
          try {
            nativePromise = Promise.resolve(origGet.apply(this, arguments)).catch(function () {
              return [];
            });
          } catch (e) {
            nativePromise = Promise.resolve([]);
          }
          return nativePromise.then(function (list) {
            var out = Array.isArray(list) ? list.slice() : [];
            var tagFilter = filter && filter.tag != null ? String(filter.tag) : null;
            liveByTag.forEach(function (s) {
              if (s._fromSw && !s._closed && (tagFilter === null || s.tag === tagFilter)) {
                out.push(s);
              }
            });
            return out;
          });
        };
        swGet.__karereObserver = true;
        swGet.__karereOrigGet = origGet;
        try {
          Object.defineProperty(swProto, "getNotifications", {
            configurable: true,
            writable: true,
            value: swGet,
          });
        } catch (e) {
          swProto.getNotifications = swGet;
        }
      }
    }

    // Host -> page: withdraw banner for `tag` (closes its stub).
    window.__karereCloseNotif = function (tag) {
      var stub = liveByTag.get(String(tag));
      if (stub) stub.close();
    };

    // Host -> page: banner clicked — fire the stub's click to open the chat.
    window.__karereActivateNotif = function (tag) {
      var stub = liveByTag.get(String(tag));
      if (stub) stub._fire("click");
    };
  } catch (err) {
    var msg = "karere notification observer failed: " + (err && err.stack ? err.stack : err);
    try {
      send("ConsoleLog", { level: "error", msg: msg });
    } catch (e) {}
  }
})();
