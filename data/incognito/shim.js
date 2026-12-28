// Karere compatibility shim for bundled third_party/whatsapp-web-incognito.
// Provides the minimal `chrome.storage.local` and `chrome.runtime` API surface
// that upstream's `core/extension_guard.js`, `core/toast.js`, and
// `core/privacy_screen.js` expect, backed by `localStorage` under a dedicated
// prefix. Also resolves extension asset URLs and injects `styles.css`.
(function () {
  "use strict";

  var PREFIX = "karere_incognito:";

  function readKey(key) {
    try {
      var raw = window.localStorage.getItem(PREFIX + key);
      if (raw === null) return undefined;
      return JSON.parse(raw);
    } catch (e) {
      return undefined;
    }
  }

  function writeKey(key, value) {
    window.localStorage.setItem(PREFIX + key, JSON.stringify(value));
  }

  function removeKey(key) {
    try {
      window.localStorage.removeItem(PREFIX + key);
    } catch (e) {
      /* storage unavailable */
    }
  }

  var storageLocal = {
    get: function (keys, callback) {
      var result = {};
      if (keys == null) {
        try {
          for (var i = 0; i < window.localStorage.length; i++) {
            var k = window.localStorage.key(i);
            if (k && k.indexOf(PREFIX) === 0) {
              var shortKey = k.slice(PREFIX.length);
              result[shortKey] = readKey(shortKey);
            }
          }
        } catch (e) {
          /* ignore */
        }
      } else if (typeof keys === "string") {
        var val = readKey(keys);
        if (val !== undefined) result[keys] = val;
      } else if (Array.isArray(keys)) {
        for (var j = 0; j < keys.length; j++) {
          var v = readKey(keys[j]);
          if (v !== undefined) result[keys[j]] = v;
        }
      } else if (typeof keys === "object") {
        var objKeys = Object.keys(keys);
        for (var m = 0; m < objKeys.length; m++) {
          var ok = objKeys[m];
          var stored = readKey(ok);
          result[ok] = stored !== undefined ? stored : keys[ok];
        }
      }
      if (typeof callback === "function") callback(result);
      return Promise.resolve(result);
    },

    set: function (items, callback) {
      try {
        if (items && typeof items === "object") {
          var keys = Object.keys(items);
          for (var i = 0; i < keys.length; i++) {
            writeKey(keys[i], items[keys[i]]);
          }
        }
        if (existingChrome.runtime) existingChrome.runtime.lastError = undefined;
        if (typeof callback === "function") callback();
        return Promise.resolve();
      } catch (e) {
        if (existingChrome.runtime) {
          existingChrome.runtime.lastError = {
            message: String(e && e.message ? e.message : e),
          };
        }
        if (typeof callback === "function") callback();
        return Promise.reject(e);
      }
    },

    remove: function (keys, callback) {
      var list = Array.isArray(keys) ? keys : [keys];
      for (var i = 0; i < list.length; i++) {
        removeKey(list[i]);
      }
      if (typeof callback === "function") callback();
      return Promise.resolve();
    },
  };

  function getDefaults() {
    return typeof window.defaultOptions === "function"
      ? window.defaultOptions()
      : {};
  }

  function handleMessage(messageEvent, callback) {
    if (!messageEvent || !messageEvent.name) {
      if (typeof callback === "function") callback(undefined);
      return;
    }

    var defaults = getDefaults();

    if (messageEvent.name === "setOptions") {
      var toStore = {};
      var defKeys = Object.keys(defaults);
      for (var i = 0; i < defKeys.length; i++) {
        var k = defKeys[i];
        if (k in messageEvent) toStore[k] = messageEvent[k];
      }
      if (Object.keys(toStore).length > 0) {
        storageLocal
          .set(toStore)
          .then(function () {
            if (typeof callback === "function") callback(true);
          })
          .catch(function (e) {
            console.warn("karere incognito shim: failed to save options", e);
            if (typeof callback === "function") callback(false);
          });
      } else if (typeof callback === "function") {
        callback(true);
      }
    } else if (messageEvent.name === "getOptions") {
      storageLocal.get(Object.keys(defaults)).then(function (storage) {
        var options = {};
        var keys = Object.keys(defaults);
        for (var i = 0; i < keys.length; i++) {
          var key = keys[i];
          options[key] =
            storage[key] !== undefined ? storage[key] : defaults[key];
        }
        if (typeof callback === "function") callback(options);
      });
    } else if (messageEvent.name === "getContactRules") {
      storageLocal.get(["contactRules"]).then(function (storage) {
        if (typeof callback === "function") callback(storage.contactRules || {});
      });
    } else if (messageEvent.name === "setContactRule") {
      storageLocal.get(["contactRules"]).then(function (storage) {
        var rules = storage.contactRules || {};
        if (typeof window.applyContactRule === "function") {
          rules = window.applyContactRule(
            rules,
            messageEvent.jid,
            messageEvent.field,
            messageEvent.value
          );
        }
        storageLocal.set({ contactRules: rules }).then(function () {
          if (typeof callback === "function") callback(rules);
        });
      });
    } else if (messageEvent.name === "clearContactRules") {
      storageLocal.get(["contactRules"]).then(function (storage) {
        var rules = storage.contactRules || {};
        if (typeof window.clearContactRules === "function") {
          rules = window.clearContactRules(rules, messageEvent.jids || []);
        }
        storageLocal.set({ contactRules: rules }).then(function () {
          if (typeof callback === "function") callback(rules);
        });
      });
    } else if (typeof callback === "function") {
      callback(undefined);
    }
  }

  var existingChrome = window.chrome || {};
  var runtime = existingChrome.runtime || {};

  runtime.id = "karere-wa-incognito";
  runtime.lastError = undefined;
  runtime.getURL = function (path) {
    var assets = window.__karereIncognitoAssets || {};
    return assets[path] || "";
  };
  runtime.sendMessage = function (message, callback) {
    // Match Chrome's async callback semantics.
    Promise.resolve().then(function () {
      try {
        handleMessage(message, callback);
      } catch (e) {
        console.warn("karere incognito shim: message handler failed", e);
        if (typeof callback === "function") callback(undefined);
      }
    });
  };
  runtime.onMessage = runtime.onMessage || {
    addListener: function () {},
    removeListener: function () {},
  };

  existingChrome.runtime = runtime;
  existingChrome.storage = existingChrome.storage || {};
  existingChrome.storage.local = storageLocal;
  window.chrome = existingChrome;

  window.__karereIncognitoInjectStyles = function (cssText) {
    try {
      var id = "karere-incognito-styles";
      if (document.getElementById(id)) return;
      var style = document.createElement("style");
      style.id = id;
      var assets = window.__karereIncognitoAssets || {};
      var iconUrl = assets["images/incognito_gray.svg"];
      var resolved = cssText;
      if (iconUrl) {
        resolved = resolved
          .replace(
            /chrome-extension:\/\/__MSG_@@extension_id__\/images\/incognito_gray\.svg/g,
            iconUrl
          )
          .replace(
            /moz-extension:\/\/__MSG_@@extension_id__\/images\/incognito_gray\.svg/g,
            iconUrl
          );
      }
      style.textContent = resolved;
      (document.head || document.documentElement).appendChild(style);
    } catch (e) {
      console.warn("karere incognito shim: style injection failed", e);
    }
  };
})();
