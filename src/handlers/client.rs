#![allow(clippy::too_many_arguments)] // generated WrapClient constructor mirrors CEF's handlers

use cef::{
    self, CefString, Client, ContextMenuHandler, DisplayHandler, DownloadHandler, FindHandler,
    ImplBrowser, ImplClient, ImplFrame, LifeSpanHandler, LoadHandler, PermissionHandler,
    RenderHandler, RequestHandler, WrapClient, rc::Rc, wrap_client,
};

use super::SharedRef;
use super::display::{ShellDisplayHandler, ShellDisplayHandlerBuilder};
use super::download::{ShellDownloadHandler, ShellDownloadHandlerBuilder};
use super::find::{ShellFindHandler, ShellFindHandlerBuilder};
use super::life_span::{ShellLifeSpanHandler, ShellLifeSpanHandlerBuilder};
use super::load::{ShellLoadHandler, ShellLoadHandlerBuilder};
use super::permission::ShellPermissionHandlerBuilder;
use super::render::{ShellRenderHandler, ShellRenderHandlerBuilder};
use super::{ShellContextMenuHandlerBuilder, ShellRequestHandler, ShellRequestHandlerBuilder};
use base64::Engine;

// The CEF macro generates a constructor with one argument per registered handler.
#[allow(clippy::too_many_arguments)]
mod generated_client {
    use super::*;

    wrap_client! {
    pub struct ClientBuilder {
        render_handler: RenderHandler,
        life_span_handler: LifeSpanHandler,
        display_handler: DisplayHandler,
        load_handler: LoadHandler,
        permission_handler: PermissionHandler,
        request_handler: RequestHandler,
        context_menu_handler: ContextMenuHandler,
        find_handler: FindHandler,
        download_handler: DownloadHandler,
    }

    impl Client {
        fn render_handler(&self) -> Option<cef::RenderHandler> {
            Some(self.render_handler.clone())
        }
        fn life_span_handler(&self) -> Option<cef::LifeSpanHandler> {
            Some(self.life_span_handler.clone())
        }
        fn display_handler(&self) -> Option<cef::DisplayHandler> {
            Some(self.display_handler.clone())
        }
        fn load_handler(&self) -> Option<cef::LoadHandler> {
            Some(self.load_handler.clone())
        }
        fn permission_handler(&self) -> Option<cef::PermissionHandler> {
            Some(self.permission_handler.clone())
        }
        fn request_handler(&self) -> Option<cef::RequestHandler> {
            Some(self.request_handler.clone())
        }
        fn context_menu_handler(&self) -> Option<cef::ContextMenuHandler> {
            Some(self.context_menu_handler.clone())
        }
        fn find_handler(&self) -> Option<cef::FindHandler> {
            Some(self.find_handler.clone())
        }
        fn download_handler(&self) -> Option<cef::DownloadHandler> {
            Some(self.download_handler.clone())
        }

        // Browser-process receiver for renderer -> browser messages.
        fn on_process_message_received(
            &self,
            browser: Option<&mut cef::Browser>,
            frame: Option<&mut cef::Frame>,
            _source_process: cef::ProcessId,
            message: Option<&mut cef::ProcessMessage>,
        ) -> ::std::os::raw::c_int {
            use crate::ipc::{IpcError, RendererMessage};
            let Some(message) = message else { return 0 };
            // Only the primary WhatsApp Web main frame may drive the bridge;
            // drop anything else (popup windows, other origins, subframes).
            let is_popup = browser.as_ref().is_some_and(|b| b.is_popup() != 0);
            let from_whatsapp = !is_popup
                && frame.as_ref().is_some_and(|f| {
                    let url = CefString::from(&f.url()).to_string();
                    f.is_main() == 1 && crate::handlers::request::is_whatsapp_web(&url)
                });
            if !from_whatsapp {
                log::debug!("browser: dropped renderer message from a non-WhatsApp frame");
                return 1;
            }
            // Attribute message to its account via the sending browser's id.
            let cef_id = browser.as_ref().map(|b| b.identifier()).unwrap_or(0);
            let account_id = crate::accounts::account_for_browser(cef_id);
            let decoded = RendererMessage::try_from_cef_message(message);
            // The page may only write the host clipboard right after the user
            // did something in the web view (key, click, drag, touch, menu
            // Copy); otherwise a script could replace it at any time. (S9)
            let gesture_window = match decoded.as_ref() {
                Ok(RendererMessage::SetClipboard { .. }) => Some(CLIPBOARD_GESTURE_WINDOW_MS),
                // The page fetches and encodes the image before sending it.
                Ok(RendererMessage::SetClipboardImage { .. }) => {
                    Some(6 * CLIPBOARD_GESTURE_WINDOW_MS)
                }
                _ => None,
            };
            if let Some(window) = gesture_window
                && !crate::web_view::recent_user_input(window)
            {
                log::debug!("clipboard write without recent user input, dropping");
                return 1;
            }
            // Clipboard messages take the production-used narrow adapter after
            // the real CEF decoder. Other renderer messages continue through the
            // full client match below.
            if let Ok(message) = decoded.as_ref()
                && dispatch_renderer_message_with(message, write_host_clipboard).is_some()
            {
                return 1;
            }
            match decoded {
                Ok(RendererMessage::ConsoleLog { level, msg }) => {
                    // Page output can carry chat content: errors at warn,
                    // everything else only at debug, always capped + escaped.
                    if level == "error" {
                        log::warn!("[page] {}", log_safe(&msg));
                    } else {
                        log::debug!("[page] {}", log_safe(&msg));
                    }
                    1
                }
                Ok(RendererMessage::NotificationSeen {
                    account_id: _payload_account,
                    title,
                    body,
                    icon,
                    tag,
                }) => {
                    let id = account_id.as_deref().unwrap_or("");
                    crate::notifications::tracker().on_seen(
                        &tag,
                        &title,
                        &body,
                        icon.as_deref(),
                        id,
                    );
                    1
                }
                Ok(RendererMessage::NotificationClosed { tag }) => {
                    match account_id.as_deref() {
                        Some(id) => crate::notifications::tracker().on_closed_for(id, &tag),
                        None => crate::notifications::tracker().on_closed(&tag),
                    }
                    1
                }
                // Paste payloads are always inline; the ack has nothing to clean up.
                Ok(RendererMessage::PasteConsumed { .. }) => 1,
                // Handled by dispatch_renderer_message_with above.
                Ok(RendererMessage::SetClipboard { .. }) => 1,
                Ok(RendererMessage::SetClipboardImage { base64_png }) => {
                    write_host_clipboard_image(&base64_png);
                    1
                }
                Ok(RendererMessage::PageBackground { color }) => {
                    crate::application::set_page_background(&color);
                    1
                }
                Ok(RendererMessage::ProfileIdentity { wid, pushname, source: _ }) => {
                    if !identity_is_sane(wid.as_deref(), &pushname) {
                        log::warn!("ProfileIdentity: oversized or malformed fields, dropping");
                    } else if let Some(id) = account_id.as_deref() {
                        // Identity = page connected → clear awaiting-pairing. A
                        // Store-sourced identity means the hook attached.
                        crate::accounts::set_awaiting_pairing(id, false);
                        let manager = crate::accounts::manager();
                        let unchanged = manager.get(id).is_some_and(|a| {
                            (wid.is_none() || a.wid == wid)
                                && a.pushname.as_deref() == Some(pushname.as_str())
                        });
                        if !unchanged {
                            manager.update_identity(id, wid, Some(pushname));
                        }
                    } else {
                        log::warn!("ProfileIdentity for unknown browser id {cef_id}");
                    }
                    1
                }
                Ok(RendererMessage::ProfileAvatar { base64_png, source: _ }) => {
                    if let Some(id) = account_id.as_deref() {
                        // Cap the page-supplied blob before decoding (≈6 MB raw).
                        const MAX_AVATAR_B64: usize = 8 * 1024 * 1024;
                        if base64_png.is_empty() {
                            // The user removed their profile picture.
                            crate::accounts::manager().clear_avatar(id);
                        } else if base64_png.len() > MAX_AVATAR_B64 {
                            log::warn!(
                                "ProfileAvatar: oversized base64 ({} bytes), dropping",
                                base64_png.len()
                            );
                        } else {
                            match base64::engine::general_purpose::STANDARD
                                .decode(base64_png.as_bytes())
                            {
                                Ok(bytes) if !is_png(&bytes) && !is_jpeg(&bytes) => {
                                    log::warn!("ProfileAvatar: not a PNG/JPEG, dropping");
                                }
                                Ok(bytes) => {
                                    let manager = crate::accounts::manager();
                                    let unchanged = manager
                                        .get(id)
                                        .is_some_and(|a| a.avatar_png.as_ref() == Some(&bytes));
                                    if !unchanged {
                                        manager.update_avatar(id, bytes);
                                    }
                                }
                                Err(e) => log::warn!("ProfileAvatar: bad base64: {e}"),
                            }
                        }
                    }
                    1
                }
                Ok(RendererMessage::AwaitingPairing) => {
                    if let Some(id) = account_id.as_deref() {
                        // On the logout transition (paired → QR), drop the cached
                        // identity so the switcher stops showing a stale avatar.
                        if crate::accounts::set_awaiting_pairing(id, true) {
                            crate::accounts::manager().clear_identity(id);
                        }
                    }
                    1
                }
                #[cfg(debug_assertions)]
                Ok(RendererMessage::Pong) => {
                    log::info!("IPC verify: Pong received from renderer");
                    1
                }
                Err(IpcError::UnknownVariant(name)) => {
                    log::warn!("browser: unknown renderer message {name:?}");
                    0
                }
                Err(e) => {
                    log::warn!("browser: failed to parse renderer message: {e}");
                    0
                }
            }
        }
        }
    }
}

pub use generated_client::ClientBuilder;

/// Cap on page-supplied text echoed into the log.
const MAX_LOG_CHARS: usize = 500;

/// Make page-supplied text safe for a single log line: newlines and other
/// control characters escaped (no forged log lines), length capped.
fn log_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(MAX_LOG_CHARS));
    for (i, c) in text.chars().enumerate() {
        if i == MAX_LOG_CHARS {
            out.push_str("...");
            break;
        }
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// Upper bounds for page-reported identity fields. Real values are far
/// smaller (a WhatsApp push name is at most 25 characters).
const MAX_PUSHNAME_CHARS: usize = 128;
const MAX_WID_BYTES: usize = 64;

/// Reject identity reports that are oversized or carry control characters.
fn identity_is_sane(wid: Option<&str>, pushname: &str) -> bool {
    let wid_ok = wid.is_none_or(|w| w.len() <= MAX_WID_BYTES && !w.chars().any(char::is_control));
    wid_ok
        && pushname.chars().count() <= MAX_PUSHNAME_CHARS
        && !pushname.chars().any(char::is_control)
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

const MAX_CLIPBOARD_BYTES: usize = 1024 * 1024;

/// Validate and sanitize a page clipboard payload. Returning `None` means the
/// existing destination clipboard must be preserved.
fn prepare_clipboard_write(text: &str) -> Option<String> {
    if text.is_empty() || text.len() > MAX_CLIPBOARD_BYTES {
        return None;
    }
    let sanitized = sanitize_clipboard(text);
    (!sanitized.is_empty()).then_some(sanitized)
}

/// Cap and clean the `text/html` flavor of a page copy: same size limit as the
/// text, NUL bytes removed. `None` means the flavor is dropped (text still goes).
fn prepare_clipboard_html(html: &str) -> Option<String> {
    if html.len() > MAX_CLIPBOARD_BYTES {
        return None;
    }
    let cleaned: String = html.chars().filter(|&c| c != '\0').collect();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Consume the typed message produced by the real client CEF decoder. `None`
/// means the message belongs to another client concern; `Some(false)` is a
/// rejected empty/oversized clipboard payload.
pub(crate) fn dispatch_renderer_message_with(
    message: &crate::ipc::RendererMessage,
    write: impl FnOnce(&str, Option<&str>, bool),
) -> Option<bool> {
    match message {
        crate::ipc::RendererMessage::SetClipboard {
            text,
            primary,
            html,
        } => Some(dispatch_clipboard_write(
            text,
            html.as_deref(),
            *primary,
            write,
        )),
        _ => None,
    }
}

/// Production SetClipboard adapter with an injectable destination writer. The
/// browser-process handler uses this with GDK; regression tests use an in-memory
/// writer while exercising the identical cap, sanitizer, and CLIPBOARD/PRIMARY
/// destination decision.
pub(crate) fn dispatch_clipboard_write(
    text: &str,
    html: Option<&str>,
    primary: bool,
    write: impl FnOnce(&str, Option<&str>, bool),
) -> bool {
    match prepare_clipboard_write(text) {
        Some(text) => {
            // PRIMARY stays text-only.
            let html = if primary {
                None
            } else {
                html.and_then(prepare_clipboard_html)
            };
            write(&text, html.as_deref(), primary);
            true
        }
        None => {
            if text.len() > MAX_CLIPBOARD_BYTES {
                log::warn!(
                    "SetClipboard: oversized text ({} bytes), dropping",
                    text.len()
                );
            }
            false
        }
    }
}

/// Strip control characters from a page-supplied clipboard write so a hostile
/// page can't smuggle terminal escape sequences (ANSI/OSC) that execute commands
/// or spoof output when the victim pastes into a terminal. Tab/newline/CR are
/// kept so legitimate multi-line copies survive; every other C0 control, DEL,
/// and the C1 range is dropped (all flagged by `char::is_control`).
fn sanitize_clipboard(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .collect()
}

/// Host-originated text copy (e.g. "Copy Link Address") through the same cap
/// and sanitizer as page copies. CEF UI thread only.
pub(crate) fn write_regular_clipboard(text: &str) {
    dispatch_clipboard_write(text, None, false, write_host_clipboard);
}

/// How long regular-clipboard writes are held so one gesture claims the
/// selection once.
const CLIPBOARD_COALESCE_MS: u64 = 40;

thread_local! {
    /// Regular-clipboard write waiting for its coalescing timer.
    static PENDING_CLIPBOARD: std::cell::RefCell<Option<(String, Option<String>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Fold `new` into the pending regular-clipboard write. The newest text wins;
/// a text-only repeat of the same text keeps the HTML already queued. Returns
/// true when no write was pending, i.e. the caller must arm the timer.
fn queue_clipboard_write(
    pending: &mut Option<(String, Option<String>)>,
    text: &str,
    html: Option<&str>,
) -> bool {
    let first = pending.is_none();
    let html = match (pending.take(), html) {
        (_, Some(html)) => Some(html.to_owned()),
        (Some((old_text, old_html)), None) if old_text == text => old_html,
        _ => None,
    };
    *pending = Some((text.to_owned(), html));
    first
}

/// Mirror page-reported selection/copy text onto the host GDK clipboard. Runs on
/// the CEF UI thread (= glib main thread under the external pump), so GDK access
/// is safe here.
///
/// One Ctrl+C reports the copy twice (the host-requested live selection and the
/// page's own `copy` event). Claiming the Wayland selection twice within a
/// millisecond leaves other apps pasting stale content on GNOME 51 (#205), so
/// regular-clipboard writes are coalesced into a single claim.
fn write_host_clipboard(text: &str, html: Option<&str>, primary: bool) {
    if primary {
        set_host_clipboard(text, None, true);
        return;
    }
    let arm = PENDING_CLIPBOARD.with_borrow_mut(|p| queue_clipboard_write(p, text, html));
    if arm {
        gtk::glib::timeout_add_local_once(
            std::time::Duration::from_millis(CLIPBOARD_COALESCE_MS),
            || {
                if let Some((text, html)) = PENDING_CLIPBOARD.take() {
                    set_host_clipboard(&text, html.as_deref(), false);
                }
            },
        );
    }
}

fn set_host_clipboard(text: &str, html: Option<&str>, primary: bool) {
    use gtk::prelude::*;
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let clipboard = if primary {
        display.primary_clipboard()
    } else {
        display.clipboard()
    };
    let Some(html) = html else {
        clipboard.set_text(text);
        return;
    };
    // Plain string (offered as text/plain;charset=utf-8 and friends) plus HTML.
    let providers = [
        gtk::gdk::ContentProvider::for_value(&text.to_value()),
        gtk::gdk::ContentProvider::for_bytes(
            "text/html",
            &gtk::glib::Bytes::from_owned(html.as_bytes().to_vec()),
        ),
    ];
    let union = gtk::gdk::ContentProvider::new_union(&providers);
    if let Err(e) = clipboard.set_content(Some(&union)) {
        log::warn!("SetClipboard: failed to set rich clipboard content: {e}");
        clipboard.set_text(text);
    }
}

/// How long after host-observed user input a page clipboard write is accepted.
const CLIPBOARD_GESTURE_WINDOW_MS: i64 = 5_000;

/// Cap on a page-supplied clipboard image, checked before decoding (≈48 MB raw).
const MAX_CLIPBOARD_IMAGE_B64: usize = 64 * 1024 * 1024;

/// Put a decoded image texture on the host GDK regular clipboard. Clears any
/// pending text-coalescing write so a stale timer cannot overwrite the image.
/// CEF UI thread (= glib main thread) only.
pub(crate) fn write_clipboard_texture(texture: &gtk::gdk::Texture) {
    use gtk::prelude::*;
    PENDING_CLIPBOARD.take();
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_texture(texture);
    }
}

/// Put a page-copied PNG on the host GDK clipboard (#196). CEF OSR keeps
/// `navigator.clipboard.write` images in Chromium's internal clipboard, so the
/// copy bridge forwards them. GDK decodes the bytes, so anything that isn't a
/// valid image is dropped rather than offered to other apps.
fn write_host_clipboard_image(base64_png: &str) {
    use base64::Engine;
    if base64_png.len() > MAX_CLIPBOARD_IMAGE_B64 {
        log::warn!(
            "SetClipboardImage: oversized base64 ({} bytes), dropping",
            base64_png.len()
        );
        return;
    }
    let bytes = match base64::engine::general_purpose::STANDARD.decode(base64_png.as_bytes()) {
        Ok(b) => b,
        Err(e) => {
            log::warn!("SetClipboardImage: bad base64: {e}");
            return;
        }
    };
    // The copy bridge only forwards `image/png`; don't hand anything else to
    // the image decoders.
    if !is_png(&bytes) {
        log::warn!("SetClipboardImage: not a PNG, dropping");
        return;
    }
    let texture = match gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_owned(bytes)) {
        Ok(t) => t,
        Err(e) => {
            log::warn!("SetClipboardImage: not a decodable image: {e}");
            return;
        }
    };
    write_clipboard_texture(&texture);
}

impl ClientBuilder {
    pub fn build_for(shared: SharedRef) -> (Client, ShellLifeSpanHandler) {
        Self::build_inner(shared, false, ShellLifeSpanHandler::new())
    }

    /// Client for the embedded DevTools view: identical, except the request
    /// handler keeps every navigation in-view (DevTools frontend, not routed out).
    pub fn build_devtools_for(shared: SharedRef) -> (Client, ShellLifeSpanHandler) {
        Self::build_inner(shared, true, ShellLifeSpanHandler::new())
    }

    /// Client for a secondary OSR popup window (e.g. detached WhatsApp call):
    /// keeps the standard WhatsApp request policy (external links still open in
    /// the default browser) and routes lifecycle events through `popup_window`.
    pub fn build_popup_for(shared: SharedRef, popup_token: u64) -> (Client, ShellLifeSpanHandler) {
        Self::build_inner(shared, false, ShellLifeSpanHandler::new_popup(popup_token))
    }

    fn build_inner(
        shared: SharedRef,
        permissive: bool,
        life: ShellLifeSpanHandler,
    ) -> (Client, ShellLifeSpanHandler) {
        let request = if permissive {
            ShellRequestHandler::new_permissive(shared.clone())
        } else {
            ShellRequestHandler::new(shared.clone())
        };
        let client = Self::new(
            ShellRenderHandlerBuilder::build(ShellRenderHandler::new(shared.clone())),
            ShellLifeSpanHandlerBuilder::build(life.clone()),
            ShellDisplayHandlerBuilder::build(ShellDisplayHandler::new(shared.clone())),
            ShellLoadHandlerBuilder::build(ShellLoadHandler::new(shared.clone())),
            ShellPermissionHandlerBuilder::build(),
            ShellRequestHandlerBuilder::build(request),
            ShellContextMenuHandlerBuilder::build(),
            ShellFindHandlerBuilder::build(ShellFindHandler::new(shared.clone())),
            ShellDownloadHandlerBuilder::build(ShellDownloadHandler::new(shared)),
        );
        (client, life)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_CLIPBOARD_BYTES, MAX_LOG_CHARS, dispatch_renderer_message_with, identity_is_sane,
        is_jpeg, is_png, log_safe, prepare_clipboard_html, prepare_clipboard_write, sanitize_clipboard,
    };

    #[test]
    fn log_safe_escapes_newlines_and_caps_length() {
        assert_eq!(log_safe("a\nb\r\x1b"), "a\\nb\\r\\u{1b}");
        assert_eq!(log_safe("héllo"), "héllo");
        let long = log_safe(&"x".repeat(MAX_LOG_CHARS * 2));
        assert_eq!(long.chars().count(), MAX_LOG_CHARS + 3);
        assert!(long.ends_with("..."));
    }

    #[test]
    fn identity_rejects_oversized_or_control_fields() {
        assert!(identity_is_sane(Some("10000000000@c.us"), "Ada"));
        assert!(identity_is_sane(None, "Ada"));
        assert!(!identity_is_sane(None, "Ada\nINFO forged"));
        assert!(!identity_is_sane(None, &"a".repeat(1000)));
        assert!(!identity_is_sane(Some(&"1".repeat(200)), "Ada"));
    }

    #[test]
    fn image_magic_checks() {
        assert!(is_png(b"\x89PNG\r\n\x1a\nrest"));
        assert!(!is_png(b"GIF89a"));
        assert!(is_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0]));
        assert!(!is_jpeg(b"<html>"));
    }

    #[test]
    fn strips_escape_and_control_chars() {
        // ESC-based ANSI/OSC injection is the real threat; it must not survive.
        assert_eq!(sanitize_clipboard("\x1b]0;pwned\x07ls"), "]0;pwnedls");
        assert_eq!(sanitize_clipboard("a\x00b\x07c\x7fd"), "abcd");
    }

    #[test]
    fn keeps_legitimate_whitespace_and_unicode() {
        // Multi-line copies from the chat must round-trip unchanged.
        assert_eq!(
            sanitize_clipboard("line1\nline2\tx\r\n"),
            "line1\nline2\tx\r\n"
        );
        assert_eq!(sanitize_clipboard("héllo 相片 🙂"), "héllo 相片 🙂");
    }

    #[test]
    fn duplicate_copy_reports_coalesce_into_one_write() {
        let mut pending = None;
        assert!(super::queue_clipboard_write(&mut pending, "a", Some("<b>a</b>")));
        // Same text again without HTML: one write, HTML kept.
        assert!(!super::queue_clipboard_write(&mut pending, "a", None));
        assert_eq!(pending, Some(("a".into(), Some("<b>a</b>".into()))));
        // Different text: newest wins, stale HTML dropped.
        assert!(!super::queue_clipboard_write(&mut pending, "b", None));
        assert_eq!(pending, Some(("b".into(), None)));
    }

    #[test]
    fn clipboard_adapter_preserves_existing_value_for_empty_or_oversized_input() {
        assert_eq!(prepare_clipboard_write(""), None);
        assert_eq!(prepare_clipboard_write("\x1b\x07"), None);
        assert_eq!(
            prepare_clipboard_write(&"x".repeat(MAX_CLIPBOARD_BYTES + 1)),
            None
        );
    }

    #[test]
    fn clipboard_adapter_accepts_repeated_unicode_multiline_copy() {
        let text = "first line\nZażółć 🙂";
        assert_eq!(prepare_clipboard_write(text).as_deref(), Some(text));
        assert_eq!(prepare_clipboard_write(text).as_deref(), Some(text));
        assert_eq!(prepare_clipboard_write("a\x1bb").as_deref(), Some("ab"));
    }

    #[test]
    fn html_flavor_is_capped_and_stripped_of_nul() {
        assert_eq!(prepare_clipboard_html("<b>a\0b</b>").as_deref(), Some("<b>ab</b>"));
        assert_eq!(prepare_clipboard_html("\0"), None);
        assert_eq!(prepare_clipboard_html(&"x".repeat(MAX_CLIPBOARD_BYTES + 1)), None);
    }

    #[test]
    fn production_dispatch_selects_destination_and_sanitizes_before_write() {
        let mut writes = Vec::new();
        for message in [
            crate::ipc::RendererMessage::SetClipboard {
                text: "regular\x1b text".to_owned(),
                primary: false,
                html: Some("<b>reg\0ular</b>".to_owned()),
            },
            crate::ipc::RendererMessage::SetClipboard {
                text: "primary\ntext".to_owned(),
                primary: true,
                html: Some("<i>x</i>".to_owned()),
            },
        ] {
            assert_eq!(
                dispatch_renderer_message_with(&message, |text, html, primary| {
                    writes.push((primary, text.to_owned(), html.map(str::to_owned)));
                }),
                Some(true)
            );
        }
        let empty = crate::ipc::RendererMessage::SetClipboard {
            text: String::new(),
            primary: false,
            html: None,
        };
        assert_eq!(
            dispatch_renderer_message_with(&empty, |_, _, _| unreachable!()),
            Some(false)
        );
        assert_eq!(
            writes,
            vec![
                (false, "regular text".to_owned(), Some("<b>regular</b>".to_owned())),
                (true, "primary\ntext".to_owned(), None),
            ]
        );
    }
}
