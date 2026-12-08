use cef::{
    self, Browser, BrowserSettings, CefString, Client, DictionaryValue, Frame, ImplBrowser,
    ImplBrowserHost, ImplFrame, ImplLifeSpanHandler, LifeSpanHandler, PopupFeatures, RuntimeStyle,
    WindowInfo, WindowOpenDisposition, WrapLifeSpanHandler, rc::Rc, wrap_life_span_handler,
};
use parking_lot::Mutex;
use std::sync::Arc;

use super::request::{is_whatsapp_blob, is_whatsapp_web, route_target};

#[derive(Default)]
pub struct LifeSpanState {
    pub browser: Option<Browser>,
    pub closed: bool,
}

#[derive(Clone)]
pub struct ShellLifeSpanHandler {
    pub state: Arc<Mutex<LifeSpanState>>,
    /// Present when this handler owns a secondary OSR popup window (`popup_window`).
    pub popup_token: Option<u64>,
}

impl ShellLifeSpanHandler {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(LifeSpanState::default())),
            popup_token: None,
        }
    }

    pub fn new_popup(token: u64) -> Self {
        Self {
            state: Arc::new(Mutex::new(LifeSpanState::default())),
            popup_token: Some(token),
        }
    }
}

/// Whether an `on_before_popup` request should be hosted in a secondary OSR
/// popup window (e.g. WhatsApp Web's detached video call at
/// `https://web.whatsapp.com/call/popout`).
///
/// Restricted to explicit user-gesture `NEW_POPUP` requests from a primary
/// WhatsApp Web main frame targeting WhatsApp Web (or same-origin blank/blob
/// surfaces that inherit `window.opener`). Nested popups from a popup window
/// are rejected.
pub(crate) fn is_hostable_popup(
    url: &str,
    disposition: WindowOpenDisposition,
    from_whatsapp_main: bool,
    user_gesture: bool,
    opener_is_popup: bool,
) -> bool {
    !opener_is_popup
        && disposition == WindowOpenDisposition::NEW_POPUP
        && from_whatsapp_main
        && user_gesture
        && (is_whatsapp_web(url)
            || url.is_empty()
            || url.eq_ignore_ascii_case("about:blank")
            || is_whatsapp_blob(url))
}

wrap_life_span_handler! {
    pub struct ShellLifeSpanHandlerBuilder {
        handler: ShellLifeSpanHandler,
    }

    impl LifeSpanHandler {
        #[allow(clippy::too_many_arguments)]
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: ::std::os::raw::c_int,
            popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let url = target_url.map(CefString::to_string).unwrap_or_default();
            log::debug!(
                "on_before_popup url={url:?} disposition={target_disposition:?} gesture={user_gesture}"
            );

            let from_main = frame.as_ref().is_none_or(|f| f.is_main() == 1);
            let from_whatsapp_main = frame.as_ref().is_some_and(|f| {
                f.is_main() == 1
                    && is_whatsapp_web(&CefString::from(&f.url()).to_string())
            });

            // Host WhatsApp Web call pop-outs in a dedicated secondary OSR GTK
            // window so the call keeps its opener session and renders offscreen.
            if is_hostable_popup(
                &url,
                target_disposition,
                from_whatsapp_main,
                user_gesture != 0,
                self.handler.popup_token.is_some(),
            ) {
                let opener_id = browser.as_ref().map(|b| b.identifier()).unwrap_or(0);
                let size = crate::popup_window::resolve_popup_size(popup_features);
                if let Some((popup_client, shared_textures)) =
                    crate::popup_window::prepare_popup(opener_id, popup_id, size)
                {
                    if let Some(wi) = window_info {
                        wi.windowless_rendering_enabled = 1;
                        wi.shared_texture_enabled = i32::from(shared_textures);
                        wi.runtime_style = RuntimeStyle::ALLOY;
                    }
                    if let Some(s) = settings {
                        s.windowless_frame_rate = 60;
                    }
                    if let Some(c) = client {
                        *c = Some(popup_client);
                    }
                    if let Some(no_js) = no_javascript_access {
                        *no_js = 0;
                    }
                    return 0;
                }
                return 1;
            }

            // Other popups (non-WhatsApp NEW_POPUP, empty/about:/blob: without
            // a valid popup host trigger) must be suppressed: under OSR a native
            // popup renders blank and freezes the UI, and navigating the main
            // frame drops the session.
            let scheme = url.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
            let suppress = url.is_empty()
                || target_disposition == WindowOpenDisposition::NEW_POPUP
                || matches!(scheme.as_deref(), Some("about") | Some("blob"));
            if suppress {
                return 1;
            }

            // Everything else stays single-window (WhatsApp Web → main frame,
            // allowed external links from a main-frame gesture → system
            // browser, the rest dropped). Cancel the CEF popup.
            route_target(browser, &url, from_main && user_gesture != 0);
            1
        }

        fn on_before_popup_aborted(
            &self,
            browser: Option<&mut Browser>,
            popup_id: ::std::os::raw::c_int,
        ) {
            let opener_id = browser.as_ref().map(|b| b.identifier()).unwrap_or(0);
            crate::popup_window::on_popup_aborted(opener_id, popup_id);
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(b) = browser else { return };
            self.handler.state.lock().browser = Some(b.clone());
            log::info!(
                "browser created (id={}, popup={})",
                b.identifier(),
                self.handler.popup_token.is_some()
            );
            // Page accessibility tree for the screen-reader bridge (#204).
            if super::accessibility::wanted()
                && let Some(host) = b.host()
            {
                host.set_accessibility_state(cef::State::ENABLED);
            }
            if let Some(token) = self.handler.popup_token {
                crate::popup_window::on_popup_created(token, b.clone(), self.handler.clone());
            }
        }

        fn do_close(&self, _browser: Option<&mut Browser>) -> i32 {
            // Allow the close; CEF follows up with on_before_close.
            0
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            {
                let mut s = self.handler.state.lock();
                s.closed = true;
                s.browser = None;
            }
            log::info!("browser closed (popup={})", self.handler.popup_token.is_some());
            if let Some(token) = self.handler.popup_token {
                crate::popup_window::on_popup_closed(token);
            }
        }
    }
}

impl ShellLifeSpanHandlerBuilder {
    pub fn build(handler: ShellLifeSpanHandler) -> LifeSpanHandler {
        Self::new(handler)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_whatsapp_call_popout_with_user_gesture() {
        assert!(is_hostable_popup(
            "https://web.whatsapp.com/call/popout",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
        assert!(is_hostable_popup(
            "about:blank",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
        assert!(is_hostable_popup(
            "",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
        assert!(is_hostable_popup(
            "blob:https://web.whatsapp.com/1234-5678",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
    }

    #[test]
    fn rejects_external_non_gesture_subframe_nested_and_tab_popups() {
        // External URL in NEW_POPUP must never open an in-app browser window.
        assert!(!is_hostable_popup(
            "https://example.com/",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
        // Foreign blob URL must be rejected.
        assert!(!is_hostable_popup(
            "blob:https://evil.example/1234",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            false,
        ));
        // Missing user gesture must be rejected.
        assert!(!is_hostable_popup(
            "https://web.whatsapp.com/call/popout",
            WindowOpenDisposition::NEW_POPUP,
            true,
            false,
            false,
        ));
        // Subframe or non-WhatsApp opener must be rejected.
        assert!(!is_hostable_popup(
            "https://web.whatsapp.com/call/popout",
            WindowOpenDisposition::NEW_POPUP,
            false,
            true,
            false,
        ));
        // Nested popup from an existing popup must be rejected.
        assert!(!is_hostable_popup(
            "https://web.whatsapp.com/call/popout",
            WindowOpenDisposition::NEW_POPUP,
            true,
            true,
            true,
        ));
        // Normal link clicks (NEW_FOREGROUND_TAB) keep single-window routing.
        assert!(!is_hostable_popup(
            "https://web.whatsapp.com/send?phone=123",
            WindowOpenDisposition::NEW_FOREGROUND_TAB,
            true,
            true,
            false,
        ));
    }
}
