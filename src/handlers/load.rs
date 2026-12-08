use std::time::Duration;

use cef::{
    self, Browser, CefString, Errorcode, Frame, ImplBrowser, ImplFrame, ImplLoadHandler,
    LoadHandler, TransitionType, WrapLoadHandler, rc::Rc, wrap_load_handler,
};

use super::SharedRef;

const MAX_BACKOFF_MS: u64 = 60_000;

#[derive(Clone)]
pub struct ShellLoadHandler {
    shared: SharedRef,
}

impl ShellLoadHandler {
    pub fn new(shared: SharedRef) -> Self {
        Self { shared }
    }
}

wrap_load_handler! {
    pub struct ShellLoadHandlerBuilder {
        handler: ShellLoadHandler,
    }

    impl LoadHandler {
        fn on_load_start(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            // Main-frame navigation invalidates this account's cached
            // notification tags: the page is rebuilt, so a pending withdrawal
            // would hit a dead frame (M14 3.5). Other accounts (and the
            // DevTools view, which owns no account) are untouched.
            let is_main = frame.is_none_or(|f| f.is_main() == 1);
            if is_main {
                let browser_id = browser.map(|b| b.identifier()).unwrap_or(0);
                // New document: drop the old accessibility tree (#204, I15).
                super::accessibility::reset_browser(browser_id);
                if let Some(account_id) = crate::accounts::account_for_browser(browser_id) {
                    crate::notifications::tracker().on_load_start(&account_id);
                }
                // New page → re-apply spellcheck on first editable-field focus.
                self.handler.shared.lock().spellcheck_last = None;
            }
        }

        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            _can_go_back: ::std::os::raw::c_int,
            _can_go_forward: ::std::os::raw::c_int,
        ) {
            self.handler.shared.lock().is_loading = is_loading != 0;
            log::debug!("loading_state_change is_loading={}", is_loading != 0);
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            http_status_code: ::std::os::raw::c_int,
        ) {
            let (is_main, is_error_page, url) = frame
                .map(|f| {
                    let url = CefString::from(&f.url()).to_string();
                    (f.is_main() == 1, url.starts_with("chrome-error"), url)
                })
                .unwrap_or((true, false, String::new()));
            log::debug!(
                "on_load_end main={is_main} error_page={is_error_page} status={http_status_code} url={url}"
            );

            // A failed load still fires on_load_end on the main frame for the
            // Chromium error page. Not a success: ignore so the retry/backoff
            // survive and the offline overlay stays up.
            if is_error_page || !is_main {
                return;
            }

            {
                let mut s = self.handler.shared.lock();
                s.load_error_count = 0;
                if let Some(id) = s.pending_reload.take() {
                    id.remove();
                }
                s.offline = false;
            }

            // Spellcheck is applied by the first editable-field focus (see
            // `render.rs::on_virtual_keyboard_requested`); `on_load_end` is too
            // early to stick. Auto-correct IS pushed here (page `window` reset on
            // navigation).
            if let Some(browser) = browser {
                let is_popup = self.handler.shared.lock().is_popup;
                // `shared.size` is physical (#158); the integer display scale also
                // folds into the page zoom that emulates the HiDPI buffer.
                let (width_logical, display_scale) = {
                    let s = self.handler.shared.lock();
                    let scale = if s.scale_factor > 0.0 { s.scale_factor } else { 1.0 };
                    ((s.size.0 as f32 / scale).round() as i32, scale as f64)
                };
                // M18 4.1: restore this account's persisted zoom (floor-lifted),
                // scaled up by the display scale to fill the physical buffer.
                // Popup views have no account id and still get display-scale
                // compensation so HiDPI rendering stays 1:1.
                crate::web_view::apply_zoom_from_account(browser, display_scale);
                log::trace!(
                    "coord: J7 load_end browser_id={} display_scale={:.3} width_logical={}",
                    browser.identifier(),
                    display_scale,
                    width_logical
                );
                if !is_popup {
                    apply_autocorrect_from_settings(browser);
                    // M21: inject the mobile-responsive script when the layout is
                    // mobile for the current window width. Mirrors v3's inject-on-load.
                    crate::web_view::apply_mobile_layout(browser, width_logical);
                    // M14x: push the notif-sound mute flag so the bundle hook
                    // silences WhatsApp's ding when sounds are off (page `window`
                    // reset on navigation).
                    crate::web_view::apply_notif_sound_from_settings(browser);
                    // J2: English-only autocorrect follows the spellcheck language.
                    let (_, langs) = resolve_spellcheck_settings();
                    crate::web_view::apply_autocorrect_language(browser, &langs);
                }
                // F9: user stylesheet, re-injected on every load.
                let on_whatsapp = browser
                    .main_frame()
                    .map(|f| CefString::from(&f.url()).to_string())
                    .is_some_and(|u| super::request::is_whatsapp_web(&u));
                if on_whatsapp {
                    crate::web_view::apply_user_css(browser);
                }
            }
        }

        fn on_load_error(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            _error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            let is_main = frame.is_none_or(|f| f.is_main() == 1);
            let url = failed_url.map(CefString::to_string).unwrap_or_default();
            log::debug!("on_load_error code={error_code:?} main={is_main} url={url}");

            if error_code == Errorcode::ABORTED {
                return;
            }
            // Only the main-frame load drives retries + offline overlay; a
            // failing subframe or transient popup must not enter a retry loop.
            if !is_main || self.handler.shared.lock().is_popup {
                return;
            }
            // Backoff: 500 ms, 1000 ms, 2000 ms, … capped at 60 s.
            let delay_ms = {
                let mut s = self.handler.shared.lock();
                s.offline = true;
                if let Some(id) = s.pending_reload.take() {
                    id.remove();
                }
                let retry = s.load_error_count;
                s.load_error_count = retry.saturating_add(1);
                (500u64 << retry.min(20)).min(MAX_BACKOFF_MS)
            };
            log::warn!("load error {error_code:?} for {url}; reloading in {delay_ms} ms");

            let Some(browser) = browser else { return };
            let browser = browser.clone();
            let shared = self.handler.shared.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
                shared.lock().pending_reload = None;
                browser.reload_ignore_cache();
            });
            self.handler.shared.lock().pending_reload = Some(id);
        }
    }
}

impl ShellLoadHandlerBuilder {
    pub fn build(handler: ShellLoadHandler) -> LoadHandler {
        Self::new(handler)
    }
}

/// Resolve effective spellcheck `(enabled, languages)` from GSettings: explicit
/// list, else auto-detected locale; empty when disabled.
pub(crate) fn resolve_spellcheck_settings() -> (bool, Vec<String>) {
    use gtk::gio;
    use gtk::prelude::{SettingsExt, SettingsExtManual};

    let settings = gio::Settings::new(crate::application::APP_ID);
    let enabled = settings.boolean("enable-spell-checking");
    let langs = if enabled {
        let explicit: Vec<String> = settings
            .strv("spell-checking-languages")
            .iter()
            .map(|s| s.to_string())
            .collect();
        crate::spellcheck::resolve_languages(&explicit, settings.boolean("auto-detect-language"))
    } else {
        Vec::new()
    };
    (enabled, langs)
}

/// Seed the auto-correct bundle's runtime flag (`enable-auto-correct`) in the
/// main frame. Called on each successful main-frame load and on preference
/// change.
pub(crate) fn apply_autocorrect_from_settings(browser: &Browser) {
    use gtk::gio;
    use gtk::prelude::SettingsExt;

    let on = gio::Settings::new(crate::application::APP_ID).boolean("enable-auto-correct");
    let Some(frame) = browser.main_frame() else {
        return;
    };
    let js = format!("window.__karereAutoCorrect = {on};");
    frame.execute_java_script(
        Some(&CefString::from(js.as_str())),
        Some(&CefString::from("karere://autocorrect")),
        0,
    );
}
