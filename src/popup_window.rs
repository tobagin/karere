//! Secondary OSR GTK windows for WhatsApp Web pop-outs (e.g. detached video calls).
//!
//! Under CEF windowless rendering (`windowless_rendering_enabled`), letting CEF
//! spawn a native popup creates a blank, unusable window. Instead,
//! `ShellLifeSpanHandler::on_before_popup` prepares an `adw::Window` hosting a
//! dedicated popup `KarereWebView`, hands CEF a windowless `WindowInfo` + fresh
//! `Client`, and defers GTK presentation/teardown onto GLib idles so GTK/GL work
//! never re-enters `cef::do_message_loop_work()`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cef::{self, Browser, ImplBrowser, ImplBrowserHost, PopupFeatures};
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;

use crate::handlers::ClientBuilder;
use crate::handlers::life_span::ShellLifeSpanHandler;
use crate::web_view::KarereWebView;

/// Default logical dimensions when the page does not specify popup size.
pub(crate) const DEFAULT_POPUP_WIDTH: i32 = 800;
pub(crate) const DEFAULT_POPUP_HEIGHT: i32 = 600;
pub(crate) const MIN_POPUP_WIDTH: i32 = 320;
pub(crate) const MIN_POPUP_HEIGHT: i32 = 240;
pub(crate) const MAX_POPUP_WIDTH: i32 = 3840;
pub(crate) const MAX_POPUP_HEIGHT: i32 = 2160;

/// Cap on simultaneously open secondary popup windows.
pub(crate) const MAX_POPUP_WINDOWS: usize = 4;

/// Grace period after clicking a popup window's close button before forcing
/// CEF to tear down a stalled page.
const POPUP_CLOSE_FORCE_TIMEOUT: Duration = Duration::from_secs(2);

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

struct PopupEntry {
    opener_id: i32,
    popup_id: i32,
    window: adw::Window,
    view: KarereWebView,
    life_span: ShellLifeSpanHandler,
    shared_textures: bool,
    closing: bool,
}

thread_local! {
    /// Live popup windows (pending creation or open), keyed by unique token.
    /// Main-thread (CEF UI thread) only.
    static POPUPS: RefCell<HashMap<u64, PopupEntry>> = RefCell::new(HashMap::new());
    /// Life-span handlers of popups asked to close during app quit, kept until
    /// each reports `on_before_close`.
    static CLOSING_LIFE_SPANS: RefCell<Vec<ShellLifeSpanHandler>> = const { RefCell::new(Vec::new()) };
}

/// Resolve initial logical `(width, height)` for a popup window from CEF's
/// `PopupFeatures`, clamped to sane desktop bounds.
pub(crate) fn resolve_popup_size(features: Option<&PopupFeatures>) -> (i32, i32) {
    let raw_w = features
        .filter(|f| f.width_set != 0 && f.width > 0)
        .map(|f| f.width)
        .unwrap_or(DEFAULT_POPUP_WIDTH);
    let raw_h = features
        .filter(|f| f.height_set != 0 && f.height > 0)
        .map(|f| f.height)
        .unwrap_or(DEFAULT_POPUP_HEIGHT);
    (
        raw_w.clamp(MIN_POPUP_WIDTH, MAX_POPUP_WIDTH),
        raw_h.clamp(MIN_POPUP_HEIGHT, MAX_POPUP_HEIGHT),
    )
}

/// Whether accelerated OSR should be requested for a newly created popup
/// browser. Follows the main window's active OSR mode so a runtime software
/// fallback on the main view is honoured immediately by popups too.
fn popup_shared_textures_enabled() -> bool {
    if let Some(app) = gio::Application::default().and_downcast::<gtk::Application>()
        && let Some(main) = crate::application::main_window(&app)
    {
        return main.shared_texture_enabled();
    }
    crate::web_view::accel_osr_enabled()
}

/// Prepare a secondary GTK window and CEF `Client` for an incoming popup.
/// Called synchronously from `on_before_popup` on the CEF UI / GTK main thread;
/// the window is NOT presented until `on_popup_created` schedules an idle.
///
/// Returns `(client, shared_textures_enabled)` on success, or `None` if the
/// popup cap is reached (caller should cancel the popup).
pub(crate) fn prepare_popup(
    opener_id: i32,
    popup_id: i32,
    size: (i32, i32),
) -> Option<(cef::Client, bool)> {
    let open_count = POPUPS.with(|p| p.borrow().len());
    if open_count >= MAX_POPUP_WINDOWS {
        log::warn!(
            "popup limit reached ({open_count}/{MAX_POPUP_WINDOWS}); suppressing new popup"
        );
        return None;
    }

    let token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
    let shared_textures = popup_shared_textures_enabled();
    let view = KarereWebView::new_popup(size, shared_textures);
    view.set_hexpand(true);
    view.set_vexpand(true);

    let header_bar = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header_bar);
    toolbar.set_content(Some(&view));

    let mut builder = adw::Window::builder()
        .title(gettextrs::gettext("Karere"))
        .default_width(size.0)
        .default_height(size.1)
        .content(&toolbar);
    if let Some(app) = gio::Application::default().and_downcast::<gtk::Application>() {
        builder = builder.application(&app);
    }
    let window = builder.build();

    if crate::application::PROFILE == "development" {
        window.add_css_class("devel");
    }

    // Hide the headerbar while fullscreen (e.g. fullscreen video call).
    window.connect_fullscreened_notify(glib::clone!(
        #[weak]
        header_bar,
        move |win| {
            header_bar.set_visible(!win.is_fullscreen());
        }
    ));

    install_window_actions(&window);

    // Sync view visibility and process-wide CEF pump idle mode.
    window.connect_visible_notify(glib::clone!(
        #[weak]
        view,
        move |win| {
            view.set_window_visible(win.is_visible());
            crate::application::sync_pump_idle_mode();
        }
    ));

    // User-initiated close (X button / Ctrl+W): ask CEF to close the popup
    // browser first so WhatsApp can cleanly restore the call to the main window.
    window.connect_close_request(move |_| request_close_popup(token));

    // Final cleanup if GTK destroys the window directly.
    window.connect_destroy(move |_| {
        POPUPS.with(|p| {
            p.borrow_mut().remove(&token);
        });
        crate::application::sync_pump_idle_mode();
    });

    // Follow page title changes and JS fullscreen requests from the popup view.
    start_popup_state_watch(&window, &view);

    let (client, life_span) = ClientBuilder::build_popup_for(view.shared(), token);

    POPUPS.with(|p| {
        p.borrow_mut().insert(
            token,
            PopupEntry {
                opener_id,
                popup_id,
                window,
                view,
                life_span,
                shared_textures,
                closing: false,
            },
        );
    });

    log::info!(
        "prepared popup window token={token} opener={opener_id} popup_id={popup_id} size={}x{} accel={shared_textures}",
        size.0,
        size.1
    );
    Some((client, shared_textures))
}

/// Called from the popup's `ShellLifeSpanHandler::on_after_created`. Records the
/// browser id immediately for paint gating, then adopts the browser and presents
/// the GTK window on an idle callback.
pub(crate) fn on_popup_created(token: u64, browser: Browser, life: ShellLifeSpanHandler) {
    let found = POPUPS.with(|p| {
        p.borrow()
            .get(&token)
            .map(|e| (e.window.clone(), e.view.clone(), e.shared_textures))
    });
    let Some((window, view, shared_textures)) = found else {
        log::warn!("on_popup_created: unknown popup token={token}; closing orphan browser");
        if let Some(host) = browser.host() {
            host.close_browser(1);
        }
        return;
    };

    // Publish the browser id synchronously (mutex only, no GTK) so paints that
    // arrive before the idle runs are accepted.
    view.shared().lock().foreground_browser_id = browser.identifier();

    glib::idle_add_local_once(move || {
        if life.state.lock().closed {
            return;
        }
        // Verify the entry is still registered (not aborted/quit meanwhile).
        let still_live = POPUPS.with(|p| p.borrow().contains_key(&token));
        if !still_live {
            return;
        }
        view.adopt_popup_browser(browser, life, shared_textures);
        window.present();
        crate::application::sync_pump_idle_mode();
    });
}

/// Called from the opener's `ShellLifeSpanHandler::on_before_popup_aborted` when
/// CEF cancels popup creation before `on_after_created`.
pub(crate) fn on_popup_aborted(opener_id: i32, popup_id: i32) {
    let removed = POPUPS.with(|p| {
        let mut map = p.borrow_mut();
        let token = map
            .iter()
            .find(|(_, e)| e.opener_id == opener_id && e.popup_id == popup_id)
            .map(|(&k, _)| k)?;
        map.remove(&token).map(|e| (token, e))
    });
    let Some((token, entry)) = removed else {
        return;
    };
    log::info!("popup aborted token={token} opener={opener_id} popup_id={popup_id}");
    glib::idle_add_local_once(move || {
        entry.view.detach_popup_browser();
        entry.window.destroy();
        crate::application::sync_pump_idle_mode();
    });
}

/// Called from the popup's `ShellLifeSpanHandler::on_before_close` (whether
/// initiated by JS `window.close()` or by the user closing the window).
pub(crate) fn on_popup_closed(token: u64) {
    let removed = POPUPS.with(|p| p.borrow_mut().remove(&token));
    let Some(entry) = removed else {
        return;
    };
    log::info!("popup closed token={token}");
    glib::idle_add_local_once(move || {
        entry.view.detach_popup_browser();
        entry.window.destroy();
        crate::application::sync_pump_idle_mode();
    });
}

/// Handle a user-initiated close request on a popup window.
fn request_close_popup(token: u64) -> glib::Propagation {
    let action = POPUPS.with(|p| {
        let mut map = p.borrow_mut();
        let entry = map.get_mut(&token)?;
        let state = entry.life_span.state.lock();
        if state.closed {
            return None;
        }
        let browser = state.browser.clone();
        drop(state);
        let force = entry.closing;
        entry.closing = true;
        Some((browser, force))
    });

    let Some((Some(browser), force)) = action else {
        // Browser already closed or never created — allow GTK to destroy now.
        POPUPS.with(|p| {
            p.borrow_mut().remove(&token);
        });
        return glib::Propagation::Proceed;
    };

    if let Some(host) = browser.host() {
        host.close_browser(i32::from(force));
    }

    if !force {
        // Guard against a page that stalls `beforeunload` forever.
        glib::timeout_add_local_once(POPUP_CLOSE_FORCE_TIMEOUT, move || {
            let stuck = POPUPS.with(|p| {
                p.borrow()
                    .get(&token)
                    .and_then(|e| {
                        let s = e.life_span.state.lock();
                        (!s.closed).then(|| s.browser.clone()).flatten()
                    })
            });
            if let Some(browser) = stuck
                && let Some(host) = browser.host()
            {
                log::warn!("popup token={token} did not close gracefully; forcing close");
                host.close_browser(1);
            }
        });
    }

    // Wait for `on_before_close` → `on_popup_closed` to destroy the window.
    glib::Propagation::Stop
}

/// Re-emulate `prefers-color-scheme` on every live popup view after a theme change.
pub(crate) fn reapply_web_color_scheme() {
    let views: Vec<KarereWebView> =
        POPUPS.with(|p| p.borrow().values().map(|e| e.view.clone()).collect());
    for view in views {
        view.reapply_color_scheme();
    }
}

/// App-quit path: ask every open popup browser to close and track its
/// life-span handler so `all_closed()` can wait for clean CEF teardown.
pub(crate) fn close_all_for_quit() {
    let entries: Vec<(u64, adw::Window, KarereWebView, ShellLifeSpanHandler)> = POPUPS.with(|p| {
        let mut map = p.borrow_mut();
        map.iter_mut()
            .map(|(&token, e)| {
                e.closing = true;
                (token, e.window.clone(), e.view.clone(), e.life_span.clone())
            })
            .collect()
    });

    for (token, window, view, life) in entries {
        let (closed, browser) = {
            let s = life.state.lock();
            (s.closed, s.browser.clone())
        };
        if closed {
            POPUPS.with(|p| {
                p.borrow_mut().remove(&token);
            });
            view.detach_popup_browser();
            window.destroy();
            continue;
        }
        if let Some(browser) = browser
            && let Some(host) = browser.host()
        {
            CLOSING_LIFE_SPANS.with(|c| c.borrow_mut().push(life));
            host.close_browser(0);
        } else {
            // Popup was prepared but never reached `on_after_created`.
            POPUPS.with(|p| {
                p.borrow_mut().remove(&token);
            });
            view.detach_popup_browser();
            window.destroy();
        }
    }
}

/// True once every popup browser asked to close has reported `on_before_close`.
pub(crate) fn all_closed() -> bool {
    CLOSING_LIFE_SPANS.with(|c| {
        c.borrow_mut().retain(|l| !l.state.lock().closed);
    });
    let closing_empty = CLOSING_LIFE_SPANS.with(|c| c.borrow().is_empty());
    let live_open = POPUPS.with(|p| {
        p.borrow()
            .values()
            .any(|e| !e.life_span.state.lock().closed)
    });
    closing_empty && !live_open
}

/// Final quit cleanup: destroy any lingering popup windows so `app.run()` exits.
pub(crate) fn destroy_all_remaining() {
    let remaining: Vec<PopupEntry> =
        POPUPS.with(|p| p.borrow_mut().drain().map(|(_, e)| e).collect());
    for entry in remaining {
        entry.view.detach_popup_browser();
        entry.window.destroy();
    }
}

/// Wire standard `win.*` keyboard shortcuts (`Ctrl+W`, `Ctrl+M`, `F11`,
/// `Alt+Enter`) onto a popup window so global app accelerators work inside it.
fn install_window_actions(window: &adw::Window) {
    let group = gio::SimpleActionGroup::new();

    let close = gio::SimpleAction::new("close", None);
    close.connect_activate(glib::clone!(
        #[weak]
        window,
        move |_, _| {
            window.close();
        }
    ));
    group.add_action(&close);

    let minimize = gio::SimpleAction::new("minimize", None);
    minimize.connect_activate(glib::clone!(
        #[weak]
        window,
        move |_, _| {
            window.minimize();
        }
    ));
    group.add_action(&minimize);

    let toggle_fullscreen = gio::SimpleAction::new("toggle-fullscreen", None);
    toggle_fullscreen.connect_activate(glib::clone!(
        #[weak]
        window,
        move |_, _| {
            window.set_fullscreened(!window.is_fullscreen());
        }
    ));
    group.add_action(&toggle_fullscreen);

    window.insert_action_group("win", Some(&group));
}

/// Drain page title changes and JS fullscreen requests for a popup window after
/// CEF message-loop work. Automatically unregisters once the window is gone.
fn start_popup_state_watch(window: &adw::Window, view: &KarereWebView) {
    let win_weak = window.downgrade();
    let view_weak = view.downgrade();
    let last_title = Rc::new(RefCell::new(String::new()));
    let drain_queued = Rc::new(Cell::new(false));

    let drain: Rc<dyn Fn()> = Rc::new({
        let win_weak = win_weak.clone();
        let view_weak = view_weak.clone();
        let last_title = last_title.clone();
        move || {
            let (Some(win), Some(view)) = (win_weak.upgrade(), view_weak.upgrade()) else {
                return;
            };
            let (title, fullscreen) = {
                let shared = view.shared();
                let mut s = shared.lock();
                (s.title.clone(), s.fullscreen_request.take())
            };
            if !title.is_empty() && *last_title.borrow() != title {
                *last_title.borrow_mut() = title.clone();
                win.set_title(Some(&title));
            }
            if let Some(on) = fullscreen {
                if on {
                    win.fullscreen();
                } else {
                    win.unfullscreen();
                }
            }
        }
    });

    crate::cef_pump::on_after_work(move || {
        let (Some(_win), Some(view)) = (win_weak.upgrade(), view_weak.upgrade()) else {
            return false;
        };
        if drain_queued.get() {
            return true;
        }
        let pending = {
            let shared = view.shared();
            let s = shared.lock();
            s.fullscreen_request.is_some()
                || (!s.title.is_empty() && s.title != *last_title.borrow())
        };
        if pending {
            drain_queued.set(true);
            let drain = drain.clone();
            let queued = drain_queued.clone();
            glib::idle_add_local_once(move || {
                queued.set(false);
                drain();
            });
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(width: i32, width_set: i32, height: i32, height_set: i32) -> PopupFeatures {
        PopupFeatures {
            size: std::mem::size_of::<PopupFeatures>(),
            x: 0,
            x_set: 0,
            y: 0,
            y_set: 0,
            width,
            width_set,
            height,
            height_set,
            is_popup: 1,
        }
    }

    #[test]
    fn popup_size_defaults_when_unset_or_non_positive() {
        assert_eq!(
            resolve_popup_size(None),
            (DEFAULT_POPUP_WIDTH, DEFAULT_POPUP_HEIGHT)
        );
        let unset = features(500, 0, 400, 0);
        assert_eq!(
            resolve_popup_size(Some(&unset)),
            (DEFAULT_POPUP_WIDTH, DEFAULT_POPUP_HEIGHT)
        );
        let zero = features(0, 1, -50, 1);
        assert_eq!(
            resolve_popup_size(Some(&zero)),
            (DEFAULT_POPUP_WIDTH, DEFAULT_POPUP_HEIGHT)
        );
    }

    #[test]
    fn popup_size_honours_and_clamps_features() {
        let normal = features(960, 1, 720, 1);
        assert_eq!(resolve_popup_size(Some(&normal)), (960, 720));

        let tiny = features(50, 1, 80, 1);
        assert_eq!(
            resolve_popup_size(Some(&tiny)),
            (MIN_POPUP_WIDTH, MIN_POPUP_HEIGHT)
        );

        let huge = features(10000, 1, 9000, 1);
        assert_eq!(
            resolve_popup_size(Some(&huge)),
            (MAX_POPUP_WIDTH, MAX_POPUP_HEIGHT)
        );
    }
}
