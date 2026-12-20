# Changelog

All notable changes to Karere will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.7.1] - 2026-12-20

### Fixed
- Opening Karere after background startup no longer reloads the default WhatsApp Web page (#227).
- KDE Plasma tray icons follow the panel text colour and use Breeze spacing (#228).
- Wayland users can type accents and Compose sequences when the desktop input method leaves those keys unhandled (#220).
- Valid WhatsApp group invite links now open the join dialog in Karere (#226).

### Changed
- Diagnostics show whether the desktop tray service is available (#218).
- Restored editable vector icon sources and regenerated the PNG icons (#219).
- Added an opt-in full repaint mode for diagnosing software rendering issues (#223).

## [4.7.0] - 2026-12-08

### Added
- **Detached video call windows (#217)**: clicking WhatsApp Web's "Open in a separate window" button during a call now opens a dedicated secondary Karere window (with HiDPI scaling, fullscreen support, theme syncing, and clean bidirectional close) instead of triggering an "Allow pop-ups" dialog. The call window stays active even when the main window is hidden or minimized to the tray.

### Changed
- **Browser engine updated to CEF 156.0.31 / Chromium 156.0.8078.100** (from CEF 156.0.26 / Chromium 156.0.8078.88): includes upstream CEF #4313 (accelerated-frame completion fix) alongside Karere's proprietary-codec and OSR patches.

## [4.6.5] - 2026-12-06

### Fixed
- **Page-realm `ServiceWorkerRegistration.showNotification` bypassed Karere (#216)**: intercept `ServiceWorkerRegistration.prototype.showNotification` and `getNotifications` in the page realm (not only inside the service worker), so page-originated service-worker notifications are routed through Karere's portal pipeline instead of being dropped inside the Flatpak sandbox.
- **Stalled notification icon fetches (#216)**: bound avatar `fetch()` + `FileReader` resolution in both the page and service-worker bridges to 1.5 s with `AbortController`, falling back to the app icon rather than silently dropping the notification.
- **Notification shim double-wrapping and proxy binding (#216)**: prevent the renderer fallback observer (`10-notification-observer.js`) from overwriting CDP's `PAGE_PATCH`, and bind `Notification.requestPermission` to the underlying constructor on the proxy.

## [4.6.4] - 2026-11-27

### Added
- **Copy Image in the context menu (#215)**: right-clicking a photo (including in the full-screen media viewer) now offers "Copy Image" and puts the image on the system clipboard, using CEF's `download_image` with a renderer-side `fetch` → PNG fallback.

### Changed
- **Screen reader message reading (#204)**: expose page node text through `GtkAccessibleText` (with Unicode offsets, text-change notifications, and typed values on text inputs) and synthesize spoken labels for unnamed focusable message rows so Orca reads individual chat messages via keyboard navigation and Flat Review.
- **Lower retained heap memory (#213)**: periodically return unused glibc heap pages to the operating system in the browser and renderer processes. Contributed by @mendsec.

### Fixed
- **Shared data deletion outside Flatpak (#211)**: skip the legacy-data purge on native launches, preserving shared WebKit and CEF directories.
- Keep the sidebar toggle icon in sync when opening a chat hides the sidebar (#214).
- **Oversized text in the narrow-window layout**: below 768 px the injected mobile layout raised the font size of every `span` to 107 % (and `.copyable-text` to 106 %). Percentages compound through nested spans, so chat text came out far larger than in WhatsApp Web in a browser. Those rules are gone and the text keeps WhatsApp Web's own size.
- **Invisible sidebar button in the narrow-window layout**: the button that brings the account menu back drew nothing, because its icon was coloured with a WhatsApp variable that no longer exists. It now shows a sidebar icon that switches between "open" and "close" with the menu state, and follows the light and dark themes.
- **Back button invisible on the dark theme**: the chevron that returns to the chat list was hard-coded black. It now takes the text colour, so it shows on both themes.

## [4.6.3] - 2026-11-19

### Fixed
- **Screen reader not detected in the Flatpak (#204)**: Karere asked the accessibility bus launcher on the session bus whether a screen reader was running, which the sandbox cannot reach, so WhatsApp was only read with the screen reader preference turned on. It now asks the AT-SPI registry on the accessibility bus the sandbox already has, the way GTK does, both at startup and when a screen reader is started later. This replaces the 4.6.2 approach and needs no extra permission.

## [4.6.2] - 2026-11-18

Not published on Flathub: the permission it added was not accepted. Superseded by 4.6.3.

### Fixed
- **Screen reader not detected in the Flatpak (#204)**: the sandbox could not reach the accessibility bus launcher, so Karere never saw that a screen reader was running and WhatsApp was only read with the screen reader preference turned on. The Flatpak now has access to `org.a11y.Bus`, so detection works at startup and when the screen reader is started later.

## [4.6.1] - 2026-11-17

### Fixed
- **False "GPU rendering is not working" after a background start (#210)**: with GPU rendering and start in background both on, opening the window showed that message and switched to software rendering, because the browsers had been started on software rendering before GPU support was checked. The check now runs before a background start creates them, so they use GPU rendering from the start, and the watchdog only applies to browsers that were actually created for GPU rendering.

### Changed
- **About dialog credits**: added loxoron218, sknowledge1 and valen, and fixed Pascal Dietrich's link.

## [4.6.0] - 2026-11-16

### Added
- **Live reload for the GTK stylesheet (#208)**: Karere's window chrome follows changes to `gtk-4.0/gtk.css` and the files it imports without a restart, so theme switchers such as Noctalia restyle it straight away. Contributed by [@riccardomarotti](https://github.com/riccardomarotti).

### Fixed
- **Renderer crash loop on systems with a large stack limit (#209)**: with a stack limit of 64 MiB or more, every Chromium thread reserved that much memory and the sandboxed renderer ran into its memory cap, failing with `pthread_create: Resource temporarily unavailable` and V8 out-of-memory errors every few seconds. Karere now caps the default thread stack at 8 MiB.
- **Screen reader detection (#204)**: the page is exposed to a screen reader that is started while Karere is already running, without a restart, and detection works again on current at-spi2-core, which no longer reports `ScreenReaderEnabled`.

## [4.5.0] - 2026-11-15

### Added
- **Live reload for custom CSS (#207)**: saving `user.css` updates every account straight away, with no page reload. Deleting the file removes the styling, and an unreadable or oversized file leaves the last good styling in place. Contributed by [@riccardomarotti](https://github.com/riccardomarotti).
- **Custom CSS switch**: the Custom CSS row in Preferences can turn the stylesheet off without deleting the file, and Copy Diagnostic Info reports whether custom CSS is in effect.

### Changed
- **Match WhatsApp Colors follows the page**: the window tint now uses the colour the page actually shows instead of two fixed colours, so it keeps matching under a custom `user.css` theme.

## [4.4.1] - 2026-11-14

### Fixed
- **Misleading message when Run on Startup cannot be enabled (#206)**: on desktops without a Background portal, such as Cinnamon on Linux Mint 21, Karere said to allow background running in the system settings, which those desktops do not offer. It now says to add Karere to the startup applications with the `--background` option, which keeps Start in Background working.

## [4.4.0] - 2026-11-13

### Added
- **Chromium sandbox in the Flatpak**: WhatsApp Web's renderer processes run sandboxed again. The Flatpak ships zypak, which starts them in nested Flatpak sandboxes with Chromium's seccomp filter, instead of running every process with `--no-sandbox`.
- **Screen reader access to the page (#204)**: with a screen reader running, WhatsApp Web's accessibility tree is mirrored as accessible objects under the web view, so roles, names, values, states and focus changes reach AT-SPI. Nothing is exported when no assistive technology is in use.
- **`whatsapp://` and `wa.me` links**: a link given on the command line opens the chat in the running instance, and Karere registers as a handler for `whatsapp://`.
- **Do Not Disturb**: from the tray menu or Ctrl+Shift+N. Notification banners also offer Mute Account when several accounts exist.
- **Real unread counts**: per-account counts feed the account switcher badge and the tray total.
- **Account reordering**: accounts can be moved up or down from the edit dialog; Alt+1..9 and the tray follow that order.
- **Pinch zoom and kinetic scrolling**: pinch steps the per-account zoom, Ctrl+scroll does the same, and touchpad flicks glide.
- **Drag and drop both ways**: text and links can be dropped onto the composer, and text, links and images can be dragged out to other applications.
- **Custom CSS**: a `user.css` in the config directory is applied to every account, with a menu entry to open it.
- **Log file and diagnostics**: Karere writes a capped log file, the crash dialog's Open Logs button points at it, and Copy Diagnostic Info puts an environment summary on the clipboard.
- **Copy Link Address in the context menu (#205)**.

### Changed
- **Browser engine upgraded to CEF 156.0.26 / Chromium 156.0.8078.88** (from CEF 152.0.6 / Chromium 152.0.7977.83): current Chromium security and rendering fixes.
- **Notifications are tracked per account**: clicking one switches to its account and opens the chat, and the account name is shown when more than one account exists.
- **Preferences cleanup**: six switches that did nothing are gone, and spell checking gains an Automatic language entry.
- **Start in Background** only hides launches that come from autostart.
- **Lower idle CPU**: the view's 16 ms timer and the window's 100 ms poll are replaced by wakeups on demand.
- **External links open in the system browser**; only WhatsApp's own pages load inside Karere.
- **Flatpak permissions**: removed direct access to `org.freedesktop.Notifications`. Notifications already go through the notification portal.

### Fixed
- **Blank window with GPU rendering on AMD**: Chromium 156 changed how accelerated frames are captured, which delivered no frames on Mesa radeonsi. Karere's CEF build restores the previous behaviour, and if accelerated rendering still delivers nothing within five seconds Karere switches to software rendering and says so.
- **Copied text not pasting in other apps on GNOME (#205)**: one Ctrl+C claimed the clipboard twice in a row, which could leave other apps pasting the previous content. A copy now claims it once.
- **Keyboard input**: keys carry real key codes (Shift+Tab, Space, function keys, keypad, punctuation), and input-method composition shows inline with the candidate window at the caret.
- **Copied images reach the system clipboard (#196)**, rich-text copies keep their formatting, and pasted images keep their original format.
- **Dropdown menus in the page** are drawn over the page instead of replacing it.
- **Several files dropped or pasted together** arrive as one attachment batch, and oversized attachments show a message instead of failing silently.
- **Account data safety**: a corrupt account list is moved aside and rebuilt from the session directories instead of being overwritten, saves are flushed to disk, and removing an account can no longer leave a half-deleted session behind.
- **Quit and restart** wait for every browser to close, so session data is written before the window goes away.
- **Autocorrect** only acts on typed English text, never during composition or after undo.
- **Removed profile pictures** clear the stored avatar.
- **Inline video embeds** load again.

### Security
- **The native bridge is pinned to `https://web.whatsapp.com`**: it is injected only there, and messages from any other page are dropped.
- **Permission decisions are stored per request kind**, so a microphone or camera grant cannot satisfy an unrelated prompt. Dismissing a prompt denies once without saving the answer.
- **Downloads** require a WhatsApp origin, and control and bidirectional characters are stripped from file names.
- **The DevTools port opens only with `--debug`** and accepts only its own loopback origin.
- **Clipboard writes from the page** need recent user input.

## [4.3.5] - 2026-11-03

### Fixed
- **Spell checking did nothing until the language was changed (#203)**: the first time a text field got focus, Karere cleared the dictionary list and set it again to make Chromium pick up the startup language. The startup language is already active by then, and clearing it stops spell checking for the rest of the session. The list is now written directly, so spell checking works from launch in every language.
- **Cut did not reach the system clipboard**: Ctrl+X and Cut from the right-click menu removed the text but left the clipboard unchanged, so pasting elsewhere gave the previous content. Cut text is now mirrored like copied text. Fix by [@valnssh](https://github.com/valnssh) (#202).
- **Tray menu dialogs with the window hidden (#200)**: Preferences, Keyboard Shortcuts and About opened from the tray did nothing while Karere ran in the background. The window is now shown first.
- **Tray unread dot on HiDPI (#199)**: the dot was too small to see at fractional scaling. It is about three times larger, with a cut-out ring around it.
- **Spell check favourite stars**: toggling a star in the language list could act on a different language after the list scrolled. Fix by [@loxoron218](https://github.com/loxoron218) (#201).

## [4.3.4] - 2026-09-29

### Fixed
- **Dragged and pasted files attach without filesystem access (#192)**: 4.3.3 read dropped files straight from their path and granted read-only access to the common user directories to make that work. Those permissions are gone. When the source offers a portal file transfer, Karere takes the transfer key from the drop or the clipboard and asks the document portal for the files, which works from any folder.
- **Drags were refused on entry**: the drop target allowed only the copy action, while the action reported as a drag enters the window is the compositor's pick for the source (move, from Nautilus on Hyprland). Every such drag was refused before Karere could ask for a copy, with no overlay and no error. The decision is now made on the offered file types.
- **Letters dropped while typing (#180)**: a text key was delivered as a bare character with no key-down in front of it. Chromium suppresses the character that follows a key-down the page handled, so a letter pressed while Backspace, Enter or an arrow key was still held was swallowed. Every press now sends its key-down first.
- **Pasting a text file inserted nothing**: it was treated as typed text rather than as an attachment.
- **Conversation scrolling (#173)**: the decorative wallpaper mask behind a conversation was re-rasterised on every scroll step, holding page updates to about 25 per second on a large HiDPI window. It is now kept on its own layer. Measured by the contributor on an AMD Radeon 680M at 60 Hz: about 25 to 56-60 redraws per second. Diagnosis and fix by [@sknowledge1](https://github.com/sknowledge1) (#193).

### Changed
- **A file that cannot be read says so**: a source that offers only a plain path, such as a file manager that was started before the document portal, cannot be read from inside the sandbox. This used to fail silently; a notice now offers to open the file chooser in that folder.
- **Flatpak permissions**: removed read-only access to Documents, Pictures, Videos, Music and Desktop.

## [4.3.3] - 2026-09-27

### Fixed
- **Files dragged into the window did not attach (#192)**: the drop overlay appeared but nothing was added. A drop hands over a real filesystem path with no portal involved, unlike the file chooser, and the sandbox only granted `xdg-download` — so reading the file failed for anything outside `~/Downloads`, and the failure was only logged, never shown. The attach-file button kept working precisely because it goes through the file chooser portal, which returns a path the sandbox can read. Karere now has read-only access to the directories files are realistically dragged from: Documents, Pictures, Videos, Music and Desktop. Anywhere else, including removable drives, is still reachable through the attach button. `--filesystem=home` would cover every path but trips flatpak-builder-lint's `finish-args-home-filesystem-access` rule, which this app-id has no exception for. The same failure affected pasting a file copied in a file manager, which shares the same code path, and is fixed by the same change.

## [4.3.2] - 2026-09-27

### Changed
- **Flatpak runtime moved to GNOME 51** (from GNOME 50), which brings GTK 4.24 and the current platform security updates. Verified against the bundled CEF 152 build: the GLES 3.2 context and DMA-BUF accelerated off-screen rendering still negotiate, the software presentation path added in 4.3.1 still renders, scrolling holds about 57 redraws/s on the software path, and idle CPU stays under 1.5% of a core.

> 4.3.1 was tagged but never published to Flathub, so if you are updating from 4.3.0 this release also contains everything listed under 4.3.1 below.

## [4.3.1] - 2026-09-27

### Fixed
- **Scrolling still stalled on software rendering (#173/#179)**: 4.3.0 fixed one layer of this — paints now queue their own redraw — but frames were still being held up earlier, inside the CEF event-loop integration. CEF processes queued work in 10 ms slices; when a slice ran out with work still pending it stopped without asking to be called back, and Chromium's own bookkeeping already assumed a call was coming, so it stopped asking too. Nothing then moved until Karere's 100 ms fallback timer fired. Rendering the window in software exhausts that slice on almost every pass, so the page animated at ~60 updates/s while the window redrew ~10 times/s, with delays landing exactly on the 100 ms timer. Karere now requests another main-context turn after each delivered frame. Measured on the real chat list: 10.07 → 59.53 redraws/s, worst-case pump delay (p95) 100.14 ms → 9.85 ms, idle CPU unchanged. Because the window genuinely redraws ~6x more often, CPU use while actively scrolling rises. This is the software rendering path, which is also where NVIDIA users sit permanently since GPU rendering is disabled for them (#167) — it does not make GPU acceleration work on NVIDIA. Diagnosis, fix and measurements by @sknowledge1 (#191).
- **Refuses to start when the machine's hostname changes between boots (#190)**: Chromium guards its profile with a `SingletonLock` symlink named `<hostname>-<pid>` and refuses to open the profile when that hostname is not the current machine, assuming the profile is on a share in use elsewhere. Distributions that regenerate the hostname every boot (GNOME OS Nightly) therefore never match the previous run's lock, and start-up failed with engine exit code 21 on every launch. Karere already arbitrates single-instance through GApplication before CEF starts, so a lock still present is always stale; it is now cleared during start-up.
- **Will not start on hardware without OpenGL ES 3.0 (#177)**: the PinePhone's Mali-400 only supports ES 2.0 and the window failed with "Unable to create a GL context". Porting the renderer to ES 2.0 cannot help — GTK itself has required ES 3.0 since 4.14 and will not create an ES 2.0 context regardless of what the application asks for. Instead, when no context can be created, Karere now presents CEF's software frames through GTK's own renderer rather than failing. Verified by capping Mesa at GLES 2.0, which reproduces the reported error exactly. Performance on such hardware is untested.

### Changed
- **Bundled CEF carries a patch for the work-slice bug above**: `MessagePumpExternal::Run` discards the flag telling it immediate work remains, so it cannot repost its own continuation. The patch returns that flag and reposts, fixing the cause for cases the application cannot anticipate. It takes effect on the next engine build and changes nothing in this release.
- **Added `tools/scrolling-probe/`**: the reproducible measurement harness behind the #173 diagnosis, contributed by @sknowledge1. Developer diagnostics only — not built into or shipped with the application.

## [4.3.0] - 2026-09-18

### Fixed
- **Stuttery scrolling and typing lag on every GPU (#173/#179)**: a CEF paint only reached the screen when a 16 ms poll timer noticed it, so each frame waited up to a full frame extra and the timer beat against the 60 Hz paint stream, silently dropping about one frame in seven and doubling the gap before the next. Paints now queue their own redraw. Measured on a wheel-scroll load: 902 of 904 paints drawn (was 776 of 902), paint-to-draw latency 0.3 ms median (was 8.6 ms), no more 32 ms double-gaps. Applies to the software and the GPU (DMA-BUF) path alike, so NVIDIA users on the forced software path get it too.
- **Right-click Paste ignored text copied from other applications (#189)**: the context menu's Paste ran CEF's windowless paste, which only sees Chromium's internal clipboard, so anything copied outside Karere pasted nothing while Ctrl+V (host-bridged) worked. Menu Paste now goes through the same host clipboard path as Ctrl+V, including images and files.
- **WhatsApp's own message menu "Copy" never reached the system clipboard (#178)**: that menu copies through the async Clipboard API, which in off-screen rendering lands only in Chromium's internal clipboard. Those writes are now mirrored to the host clipboard like Ctrl+C and text selection already were.
- **Microphone stuck muted in calls (#182)**: CEF answers media access through its permission handler, so Chromium's content settings never learned the outcome and `navigator.permissions.query` reported "prompt" forever. WhatsApp's in-call unmute preflight re-queries that state and bailed, leaving the mic muted in calls while voice notes worked. Every mic/camera grant or denial is now mirrored into the request context's content settings.
- **Characters dropped right after sending a message (#180)**: a composer re-render emits editable-focus false then true in quick succession; applying the false immediately unfocused the input method mid-typing and the next keystroke was swallowed. Focus-out is now debounced (~64 ms) so the paired focus-in cancels it, while a genuine blur still settles. IM-committed text is also encoded as proper UTF-16, so an emoji committed by the input method no longer arrives as a private-use codepoint.
- **Duplicate paste bridge listeners (#187)**: the paste bridge could be installed more than once on the same page.
- **Non-Unicode command-line arguments** no longer panic at startup (the subprocess check used `std::env::args()`, which aborts on invalid UTF-8).

### Changed
- **Browser engine upgraded to CEF 152.0.6 / Chromium 152.0.7977.83** (from CEF 150.0.10 / Chromium 150.0.7871.101): current Chromium security and rendering fixes. Proprietary codecs (H.264/AAC) stay compiled in so video attachments keep playing in-app, and the idle-CPU message-pump fix (#151) is carried over — it still applies cleanly to the 152 tree. The Rust `cef` crate moves 150.0.0+150.0.10 → 152.3.0+152.0.6.
  Chromium 152 also started requiring a EULA acceptance on Linux for a fresh user-data directory, shown through a dialog CEF cannot display, which made engine start-up fail on every first launch (exit code 28). Karere now passes `--no-first-run`, so new installs start normally.
- **CEF sandbox enabled outside Flatpak (#184)**: native (non-Flatpak) runs now use Chromium's sandbox, which needs unprivileged user namespaces; inside Flatpak nothing changes — the Flatpak sandbox stays the boundary and the flat `no-zygote` process tree is kept.
- **Dependency refresh**: every crate dependency brought to its latest release. Semver-compatible — gtk4 0.11.3 → 0.11.4, libadwaita 0.9.1 → 0.9.2, the glib/gio/gdk/pango/cairo 0.22 stack → 0.22.9, zbus 5.15 → 5.19, tokio 1.52 → 1.53, ashpd 0.13.11 → 0.13.13, ksni 0.3.4 → 0.3.6, uuid 1.23 → 1.26, plus serde/serde_json/anyhow/log/env_logger patch releases. Note that a plain `cargo update` cannot re-resolve this tree: `epoxy` 0.1.0 pulls `gl_generator` 0.9, which requires `xml-rs` ^0.7.0, and both 0.7.0 and 0.7.1 are yanked — so updates have to go through `cargo update -p <crate>`.
- **Major dependency upgrades**: `gettext-rs` 0.7.7 → 0.8.0 (with `gettext-sys` 0.26 → 0.27) — 0.8 marks `setlocale` `unsafe` because concurrent calls can corrupt the process locale, so the call in `init_gettext` is now an `unsafe` block documenting that it runs single-threaded at the top of `main`; `base64` 0.22.1 → 0.23.1; `libloading` 0.8 → 0.9, which also de-duplicates it — the `cef` crate already pulled 0.9 in, so the tree carried two copies. Only `setlocale` needed a call-site change.
- **Dropped the unused `toml` dependency**: nothing in the crate referenced it, and removing it takes `toml`, `toml_edit`, `toml_datetime`, `toml_write`, `serde_spanned` and `winnow` out of the vendored Flatpak sources.

## [4.2.5] - 2026-08-23

### Fixed
- **Occasionally dropped characters while typing (#180)**: a keystroke the input method declined reached CEF as a raw key-down with no character event, so it inserted nothing. The input method can be momentarily unfocused mid-typing — WhatsApp's composer re-renders emit an editable-focus change, and re-focusing an asynchronous IM (ibus) can land after the next key — and every key that fell into that window was silently lost. Declined printable keys now synthesize their own `CHAR` event; shortcuts and control keys (Enter, Tab, Backspace, arrows) keep their raw-key-only handling.

### Changed
- **Software off-screen rendering only uploads what changed (#179/#180)**: every CEF paint copied and re-uploaded the entire window to the GPU — roughly 5 MB per frame at 1280x950, four times that on a HiDPI display, up to 60 times a second even when a single character changed. The renderer now tracks CEF's dirty rectangles and copies/uploads just that region, which cuts per-frame CPU and memory-bandwidth cost — most noticeable on integrated graphics, where that traffic competes with everything else on the shared memory bus. Full-frame uploads still happen on resize and when CEF reports damage covering the whole view.

## [4.2.4] - 2026-08-23

### Fixed
- **Clicks landing above/left of the pointer**: 4.2.3 moved mouse buttons from GTK gestures to a raw event controller (KARE-002) and passed the event position straight to CEF. `GdkEvent` positions are **surface**-relative, not widget-relative, so every click was offset by the header bar and window-shadow inset (measured 14 px x / 59 px y with a GNOME header bar) while hover — still on the motion controller, which reports widget coords — stayed correct. Button press/release positions are now mapped surface → widget (the same transform the wheel hit-test already used) before being scaled to physical pixels.

## [4.2.3] - 2026-08-23

### Fixed
- **Flathub beta manifest realigned with stable (v4.2.2 / CEF 150.0.10)** — the beta channel manifest (`packaging/flathub-beta/`) was still pinned to the finished v4.0.0 beta cycle (CEF 148.0.10 "151fix", archive.json 148.0.8, missing `GSK_RENDERER=gl`). It now mirrors the shipping stable release (v4.2.2, CEF/Chromium 150.0.10, `GSK_RENDERER=gl`) so beta-channel testers no longer receive an older build between beta cycles. Enforced by `tests/flathub_beta_cef_policy.sh`.
- **Stale Chromium line comments in `tools/build-cef-codecs.sh` synced to 150 (KARE-011)**: the `CEF_BRANCH` usage comment and the missing-branch error message now name chromium-150.0.7871.101 instead of the retired 148 line; `tests/cef_version_refs.sh` pins the build script's comments to the shipping Chromium line.
- **Stale Chromium references in `.github/workflows/build-cef-codecs.yml` synced to 150 (KARE-013)**: the `cef_branch` workflow_dispatch input description and the upload-artifact name now say Chromium 150 / `cef-150-proprietary-codecs-linux64` instead of the retired 148 line; `tests/cef_version_refs.sh` pins the workflow's version references to the shipping Chromium major.
- **Stale CEF version references synced to CEF 150.0.10 (KARE-009)**: `download-cef.sh` default and header comment, the AppStream current-description paragraph, and the `cef-binary-provisioning` openspec scenario now match the shipping CEF 150.0.10+g8042e43+chromium-150.0.7871.101 tag (crate + Flatpak manifests + README 4.2).
- **PinePhone / GLES-only startup (#177)**: the CEF presentation GLArea now explicitly negotiates the GLES 3.0 context its shaders require instead of defaulting to desktop OpenGL. CPU off-screen paint remains the fallback when accelerated DMA-BUF rendering is unavailable; a rejected import now recreates the affected browser pool without shared textures so CPU frames resume instead of leaving a blank view. The stable and Devel Flatpaks retain the `GSK_RENDERER=gl` workaround for GNOME OS/Wayland (#164).
- **Chat text selection and copying (#178)**: dragging across message text now preserves the complete mouse press/move/release sequence. Immediate Ctrl+C and the context-menu Copy command read the live page selection, so they no longer race Linux PRIMARY clipboard synchronization.
- **Meson `karere-pot` was Rust-incomplete (KARE-015)**: the `po/meson.build` `i18n.gettext` single-pass `xgettext` dropped 23 Rust `gettextrs::gettext` msgids (490 vs canonical 513). Pot generation now has one canonical path — `tools/update-po.sh` (two-pass `xgettext` + `msgmerge -U --backup=none`) — with `po/meson.build` hand-rolled so `meson compile karere-pot` / `karere-update-po` invoke the script and LINGUAS-driven per-locale `.mo` targets (`karere-gmo`, `install_tag: 'i18n'`) remain byte-layout-identical for Flathub (`share/locale/<lang>/LC_MESSAGES/karere.mo`). Meson floor raised 0.59.0 → 0.60.0 for `install_tag`.
- **Pointer alignment on HiDPI / mixed-scale desktops (KARE-016 / #158)**: mouse click/move/wheel and context-menu coordinates were truncated toward zero (`as i32 * scale`) instead of rounded, biasing HiDPI positions by up to `scale` px (verified via `tests/coordinate_probe.sh` matrix GDK_SCALE=1@1280x800 / 2@2560x1600 × cpu-osr/gpu-osr → `worst_error_px=0` after fix). Stale prewarm/tray seeds could also desync the HiDPI page zoom from the physical buffer; zoom is now re-synced on `size_allocate` scale changes, window re-show, and foreground account switches so buffer sizing and input transform stay coupled. Instrumentation at J1/J2/J4/J6/J7 (`coord:` log) preserved behind `debug` level. Guards #176/#161/#162 retained and regression-tested.
- **Engine popups anchored to a degenerate origin on X11 (KARE-017/KARE-019 / #158)**: Chromium's view-to-screen mapping (`RenderHandler::screen_point`) reported the window origin as always `(0,0)`, so engine-drawn UI positioned in screen coordinates could land misplaced on X11 multi-monitor setups. The real root-relative window origin is now queried via gdk4-x11 (already physical pixels — no double scaling at 2×), with a safe `(0,0)` fallback retained on Wayland, pre-realize, and query failure.

## [4.2.2] - 2026-08-10

### Fixed
- **Tray Quit while hidden (#175)**: tray "Quit" did nothing when the window was hidden (start-in-background or close-to-background) because it went through GTK close on a never-realized window; it now tears down CEF directly and destroys the window after CEF confirms close.
- **Mobile layout on HiDPI (#176)**: on multi-monitor setups with mixed scales, WhatsApp loaded in the single-pane mobile layout until a threshold-crossing resize; the prewarm viewport is now seeded in physical pixels so the mobile gate computes correctly.
- **Smoother scrolling and NVIDIA detection (#173)**: off-screen frame rate raised from 30 to 60 fps (measurably smoother scroll/typing with nil idle cost); NVIDIA detection now probes the live GL context (`GL_VENDOR`) so hybrid GPUs keep acceleration, with a fallback for background starts where no context is current.
- **"Match WhatsApp Colors" live apply (#168)**: enabling/disabling the tint required a restart because the signal's `GSettings` instance was dropped; it now follows the toggle live (also fixes `--window-bg-color` alongside the legacy color).

## [4.2.1] - 2026-07-19

### Added
- **"Match WhatsApp Colors" appearance toggle (#168)**: opt-in preference that tints the window, header bar, and dialogs with WhatsApp Web's own background colors so the app chrome blends with the page. Follows the in-app theme (light/dark) and applies live. Off by default — nothing changes unless you enable it. Colors contributed by @pakovm-git.

### Changed
- Avatar rounding for notifications no longer uses unsafe pixel access (contributed by @loxoron218, #172).

## [4.2.0] - 2026-07-19

### Changed
- **Browser engine upgraded to CEF 150.0.10 / Chromium 150.0.7871.101** (from 149): current Chromium security fixes, with proprietary codecs (H.264/AAC) still included so video attachments play in-app. The idle-CPU message-pump fix (#151) is carried over.

### Fixed
- **Touchpad scroll no longer needs a click first (#161)**: wheel events were hit-tested against the last mouse-motion position, which could be stale when the pointer arrived over the window without moving (workspace switch, window presented under the cursor). Scrolling now targets the live pointer position, like every other app.

## [4.1.3] - 2026-07-11

### Fixed
- **Touchpad scrolling was ~5x too slow (#161)**: touchpad deltas were passed to the browser engine 1:1, while Chromium's own Wayland backend scales them by 5.3. Karere now applies the same scaling, so touchpad scrolling matches other browsers (this also removes the perceived delay before scrolling started).
- **Dead-key accents intermittently stopped working (#154)**: after sending a message, WhatsApp's input re-render could leave the input-method context unfocused, so dead keys (e.g. US Intl `à`, `é`) typed the plain letter. The IM is now re-focused on the next keypress.
- **Start in background was ignored without a tray icon (#170)**: the window was always presented when no tray was active. The setting is now honored regardless; launching Karere again brings the window up.
- **Black chat area on NVIDIA drivers (#167)**: NVIDIA can't allocate the shared images the accelerated rendering path needs, so no frame ever arrived. Karere now detects a bound NVIDIA driver and falls back to software rendering (`KARERE_GPU_OSR=1` still forces GPU rendering on hybrid-GPU setups).

## [4.1.2] - 2026-06-30

### Fixed
- **GNOME OS / Wayland black window (#164), properly this time**: even with the 4.1.1 GL-renderer change the window was still intermittently black (a startup race). CEF was auto-selecting the X11/Xwayland Ozone backend, which can't present onto the Wayland view. Karere now forces CEF's Ozone backend to match the display server GTK uses, removing the race.

## [4.1.1] - 2026-06-29

### Fixed
- **Black/blank window on GNOME OS and other newer Wayland setups**: GTK's default Vulkan renderer couldn't present the CEF browser view under Wayland on recent Mesa/Mutter, leaving the window black. Karere now uses GTK's GL renderer, which renders correctly there. (#164)
- **Mobile layout dropped the message box focus on Enter (desktop)**: When using the mobile layout on a computer, pressing Enter to send a message moved focus away from the input, so you had to click it again. Focus is now kept on non-touch devices, while phones still hide the on-screen keyboard after sending.

## [4.1.0] - 2026-06-29

### Changed
- **Updated the bundled browser engine to CEF 149 (Chromium 149.0.7827)**, up from CEF 148. This picks up the latest Chromium security and rendering fixes. Proprietary codecs (H.264/AAC) remain enabled so WhatsApp audio/video calls and MP4 playback keep working.

## [4.0.8] - 2026-06-22

### Fixed
- **On-screen keyboard stuck open on mobile**: On Phosh / GNOME Mobile the virtual keyboard stayed up the whole time instead of only when editing. The web view's input context was treated as focused whenever the view held focus; it now follows the actual text field in WhatsApp, so the keyboard appears when you tap a message/search box and hides otherwise.

## [4.0.7] - 2026-06-22

### Fixed
- **Sluggish touchpad scrolling**: Chromium's smooth-scroll animation on the off-screen view added a start delay and glide that felt slow versus native touchpad scrolling. Disabled it for instant, responsive scrolling. (#161)
- **Input-method candidate window**: The IME candidate/suggestion popup (e.g. ibus-libpinyin) appeared in the top-left corner instead of by the text field. It's now anchored at the click point where you focus the chat input. (#163)

## [4.0.6] - 2026-06-19

### Fixed
- **ARM64 builds**: A hardcoded `*const i8` for `eglQueryString` in the GPU-rendering code (added in 4.0.4) broke compilation on aarch64, where `c_char` is `u8` — so the arm64 Flatpak failed to build and never published. Use `c_char` so it builds on both architectures. This release also carries the 4.0.5 touch-scrolling fix to arm64 users for the first time.
- **Smoother scrolling**: Scrolling was jumpy/slow, especially with a touchpad — fine sub-pixel deltas were truncated and dropped. Scroll deltas now accumulate their fractional remainder between events, and the step is chosen from the scroll unit (mouse wheel vs touchpad pixel deltas), so touchpad scrolling is smooth and mouse-wheel speed is more natural. (#161)

## [4.0.5] - 2026-06-19

### Fixed
- **Touch scrolling**: On touchscreens (e.g. Phosh / mobile Linux), the chat view didn't respond properly to touch — especially scrolling. v4's off-screen renderer forwarded only mouse and wheel events, so a finger drag never reached WhatsApp as a touch gesture. Touch input is now forwarded to the web view as native touch events, restoring touch scrolling and tapping. (#162)

## [4.0.4] - 2026-06-18

### Added
- **Experimental GPU rendering**: An opt-in "GPU Rendering" toggle (Preferences → General → Experimental) switches the WhatsApp view from software off-screen rendering to GPU-accelerated rendering, importing CEF's frame as a DMA-BUF directly into the GL texture via EGL — eliminating the per-frame CPU readback + upload for lower CPU/power use. Default off; restart-required. If the chat area is blank on your hardware, turn it off and restart (the Preferences window always renders). `KARERE_GPU_OSR=1`/`0` overrides as a dev/kill-switch.

## [4.0.3] - 2026-06-17

### Fixed
- **Theme not applied at startup**: When Karere launched into the background at login, the window opened in the light theme even with dark selected (until the theme was toggled). CEF initialization could reset the GTK/Adwaita color scheme; the theme is now re-asserted after CEF init and when the window is first shown. Additionally, WhatsApp Web content now follows the selected theme via emulated `prefers-color-scheme` (when WhatsApp's own theme is "System default"). (#160)
- **Stray space in mobile layout**: Typing in the narrow/mobile layout inserted a spurious space after the first letter. The upstream mobile-responsive script inserts a trailing space to work around Ubuntu Touch's on-screen keyboard; that hack is disabled on Karere's desktop mobile layout. (#159)

## [4.0.2] - 2026-06-16

### Fixed
- **Blurry web view under fractional scaling**: Text in the WhatsApp view was blurry at fractional/HiDPI display scales (e.g. 150%/200% on GNOME Wayland). This CEF build ignores `device_scale_factor` for off-screen rendering, so the page is now painted at the `GtkGLArea`'s exact physical framebuffer size (1:1, no upscale) for crispness, and a compensating page zoom keeps content at its logical size. Mouse/wheel/menu coordinates follow in physical pixels, and the scale is re-applied on live monitor changes. (#158)
- **Stray space after the first letter**: Typing the first character into an empty message could insert a spurious space — a 4.0.1 input-method regression. Key handling now matches `GtkText`: composed text comes solely from the input method's `commit`, with no duplicate keyval fallback racing the first keystroke. (#154)

## [4.0.1] - 2026-06-15

### Fixed
- **Accent / dead-key input**: Composing accented characters (e.g. `` ` `` + `a` → `à` on the US-International layout) inserted the bare base letter instead. Key events are now routed through a GTK input-method context, so dead keys and full IMEs compose correctly before reaching the off-screen web view. (#154)
- **Fractional display scaling**: Web content rendered too small under fractional scaling (e.g. 150% on GNOME Wayland). CEF's view rect and mouse events are now expressed in logical (DIP) coordinates with the **fractional** surface scale supplied as `device_scale_factor`, so content matches the rest of the UI and stays crisp. Scale changes (e.g. moving between monitors) are tracked live. (#155, #156)

### Changed
- About dialog: developer name and copyright now credit "Thiago Fernandes" rather than "The Karere Team".

## [4.0.0] - 2026-06-14

**Karere 4.0 is a hard fork that rebuilds the app on CEF/Chromium 148.** The rendering backend
moves from WebKitGTK to the Chromium Embedded Framework (off-screen rendered, composited into a
GTK `GLArea`). Feature parity with v3 is retained, and several capabilities that were impossible
on WebKitGTK now work. **There is no migration from v3 — re-link each account by scanning the QR
code on first launch.**

### Added
- **CEF/Chromium 148 backend** with a proprietary-codec build (H.264/AAC), enabling **in-app video attachment playback** that WebKitGTK could not provide.
- **Multi-account**: Each WhatsApp account runs in its own CEF `RequestContext` (isolated cookies/storage) under `~/.local/share/karere/accounts/sessions/<id>/`. Identity (name + avatar) is auto-discovered from WhatsApp Web's internal `Store` (localStorage + IndexedDB), with a degraded DOM-scrape fallback marked by a persistent badge. Accounts are ordered most-recently-used; the switcher uses a popover on desktop and a bottom sheet on mobile.
- **Per-account zoom**: Ctrl+plus / Ctrl+minus / Ctrl+0 step the web view zoom by ±10 % (or reset to 100 %), stored per account across switches and restarts. An opt-in header-bar zoom box (`-` / `<int>%` / `+`) is available via the "Header Bar Zoom Controls" preference. An optional **accessibility zoom** floor ("Accessibility Zoom" toggle + "Minimum Zoom Level") enforces a minimum across every account. **Note:** raising the floor above an account's stored zoom silently lifts that account to the floor on the next apply.
- **System tray** (StatusNotifierItem via `ksni`) with a dynamic unread icon and background-run support; app-id-prefixed tray icons so Flatpak exports them to the host theme.
- **Desktop notifications** reimplemented on CEF: WhatsApp's `new Notification()` is patched via the Chrome DevTools Protocol in the page realm and routed through the XDG notification portal, with click-to-open-chat. The notification sound is WhatsApp Web's own in-page ding (gated by an on/off toggle); v3's bundled custom-sound picker was a WebKitGTK workaround and is not needed on the CEF backend.
- **Download manager**: portal-backed destination selection with duplicate-name auto-increment (`(1)`, `(2)`, …) and toast notifications.
- **Image & text paste bridge** (Ctrl+V and middle-click primary selection) into WhatsApp Web's composer.
- **Mobile-responsive layout** (verbatim upstream Whatslectron-UT dynamic chat-list detection), **JavaScript fullscreen**, and a host-rendered context-menu popover for the off-screen web view.
- **Accessibility preferences**: reduce-motion, focus-ring visibility, and caret browsing.
- **Live spell-check language switching** via `RequestContext::set_preference`, including off-screen-rendering support applied on editable focus.
- **Debug symbol extension** (`io.github.tobagin.karere.Debug`): a separately installable Flatpak extension carrying detached symbols under `/app/lib/debug`, so `coredumpctl debug karere` resolves crash backtraces without user-side `debuginfod`.

### Changed
- **⚠️ Hard fork — existing accounts must be re-linked.** v3 stored sessions under WebKit's data manager; v4 uses CEF `RequestContext` directories and a new `accounts/accounts.json` record format. There is no automatic migration.
- Architecture, screenshots, and packaging updated for the CEF stack; the `whatsapp://` URL scheme handler (`MimeType=x-scheme-handler/whatsapp;`) is retained from v3.

## [3.1.1] - 2026-05-12

### Fixed
- **Notifications**: Lingering notification badges/banners are now actively dismissed when the window is focused. GNOME 49 cleared notifications automatically on window focus; GNOME 50 stopped doing that, leaving stale badges visible until manually cleared. Both portal and WebKit-native notifications are now withdrawn explicitly on focus. (#146)
- **Autostart**: Added auto-retry with exponential backoff (2s → 60s, up to 6 attempts) on WebView load failure. Fixes the blank-window race condition that occurred when Karere autostarted before the network/portal stack was ready (Fedora KDE 44, both GNOME and KDE sessions). (#147)

## [3.1.0] - 2026-05-10

### Added
- **Spell-check**: Pin/favorite languages to the top of the dictionary dropdown via a star toggle. Pinned languages persist across restarts in a new `favorite-spell-check-languages` GSetting. (#142)
- **Spell-check**: The dropdown now displays natural language names (e.g. "English (UK)", "Portuguese (Brazil)") instead of raw locale codes; the collapsed button shows a short uppercase code ("EN", "PT"). (#143)
- **Multi-account**: On wide windows, the account switcher now opens as a popover anchored to the avatar button instead of the bottom sheet. Mobile/narrow windows keep the bottom sheet. (#145)

### Fixed
- **Launch**: Disabled WebKit's inner sandbox via `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` (the outer Flatpak sandbox still applies). Fixes the `readPIDFromPeer: Unexpected short read from PID socket` / `bwrap: Can't find source path /proc/self/fd/N` crash on GNOME 50 / glibc 2.42+ systems. (#131)
- **Launch**: Added missing `setlocale(LC_ALL, "")` at startup with a `C.UTF-8` fallback. Fixes the locale-dependent crash that required users to manually set `LC_ALL=en_GB.UTF-8`. (#141)
- **Mobile layout**: Updated the responsive script from upstream `pparent76/Whatslectron-UT` to track recent WhatsApp Web DOM changes that broke the mobile layout toggle. (#130)
- **Downloads**: Files with duplicate names now get an auto-incremented `(1)`, `(2)`, ... suffix instead of silently overwriting existing files. (#140)

### Changed
- **Spell dictionaries**: Bumped LibreOffice dictionaries from 26.2.0.2 to 26.2.3.2.
- **Dependencies**: Bumped Rust crates to latest compatible versions (`tokio` 1.50→1.52, `zbus` 5.14→5.15, `pango` 0.22.0→0.22.6, others).

## [3.0.2] - 2026-04-01

### Fixed
- **Calls**: Replaced cargo-built `gst-plugin-audiofx` with a pre-compiled binary in the production manifest. The previous cargo source approach used `git`/`shell` source types that fail Flathub's manifest linter. The plugin is now built in a separate CI workflow and distributed as a GitHub release binary (same approach as WebKitGTK).

## [3.0.1] - 2026-03-31

### Fixed
- **Calls**: Added missing `gst-plugin-audiofx` (audiornnoise GStreamer element) to production Flatpak manifest. Voice and video calls were broken in v3.0.0 because the noise suppression plugin required by WebKitGTK's WebRTC audio pipeline was only included in the development build.

## [3.0.0] - 2026-04-01

### Breaking
- **Sessions**: Upgrading to v3.0.0 requires re-linking all WhatsApp accounts (re-scan QR code). A one-time migration dialog explains this on first launch. This is caused by the new WebKitGTK build which cannot transfer existing sessions.

### Added
- **Voice & Video Calls**: Full WebRTC support via a custom WebKitGTK 2.50.5 build compiled with `-DENABLE_WEB_RTC=ON`. Calls were previously blocked because the GNOME Platform 50 runtime ships WebKitGTK with WebRTC disabled.
- **Noise Suppression**: Bundled `gst-plugin-audiofx` (gst-plugins-rs) providing the `audiornnoise` GStreamer element required by WebKit's WebRTC audio pipeline.
- **Migration Dialog**: One-time dialog on first launch after upgrade explaining why re-authentication is required.
- **British English Translation**: Added `en_GB` locale (renamed from incorrect `en_UK`).

### Changed
- **User Agent**: Switched to Firefox 148 on Linux for better WhatsApp Web compatibility on Linux.
- **Downloads**: Removed the blob→data: URL workaround — WebKitGTK 2.50.x handles blob: downloads natively with correct filenames from WhatsApp.
- **Downloads**: Duplicate downloads now auto-increment filenames (e.g. `photo.jpg` → `photo (1).jpg`) instead of failing.
- **Notification Sounds**: Sounds now play via the notification audio stream so GNOME volume controls and per-app volume settings are respected.
- **Translations**: Regenerated `.pot` template; added missing strings for account limits, zoom controls, download errors, and web process crash messages across all 8 languages.

### Fixed
- **Window**: Window now properly unminimizes when activated from GNOME app launcher or system tray (#125).
- **Downloads**: Fixed download filenames being overridden with generic names; files now use WhatsApp's original filename (#127, #110).
- **Notification Volume**: Notification sounds no longer ignore system volume settings (#124).
- **PipeWire**: Removed forced PipeWire environment variables that caused UI freeze when initiating calls.

## [2.5.7] - 2026-03-22

### Fixed
- **Build**: Fixed Flatpak build failure by enabling required ashpd feature flags (`notification`, `camera`, `background`, `open_uri`) and updating to ashpd 0.13 API (`NotificationProxy` lifetime removed, `request_access`/`open_pipe_wire_remote` now take options structs).

## [2.5.6] - 2026-03-22

### Fixed
- **Calls**: Fixed voice and video calls showing "Your browser doesn't support calling" by spoofing a Windows Chrome user-agent, which WhatsApp requires for call support.
- **Mobile**: Fixed on-screen keyboard not appearing reliably when tapping the message input on Phosh and other touch-based Linux environments.
- **Downloads**: Fixed blob URL downloads (e.g. "Save Image" from the media viewer) by fetching the blob in JavaScript and re-triggering as a normal download.

### Changed
- **Icons**: Redesigned application icons for both stable and development variants.
- **Dependencies**: Updated all Rust dependencies to their latest versions (gtk4 0.11, libadwaita 0.9, webkit6 0.6, glib 0.22, ashpd 0.13, tokio 1.50, zbus 5.14, and more).
- **Flatpak**: Upgraded to GNOME Platform 50. Removed the ffmpeg-full extension (no longer required).

## [2.5.5] - 2026-03-02

### Fixed
- **Stability**: Fixed freezes when viewing media galleries by raising WebKit memory limit, enabling hardware acceleration, and using lighter cache model (#114).
- **Crash**: Fixed crash on launch caused by WebKit memory pressure threshold ordering (#116).
- **Downloads**: Fixed download destination and context menu issues (#110).
- **Input**: Fixed dead key composition failing for first character in input fields.
- **Flatpak**: Added GStreamer/PipeWire env vars to production manifest for efficient media handling.

### Changed
- **Translations**: Updated Italian translation.

## [2.5.4] - 2026-02-16

### Fixed
- **Downloads**: Fixed download destination handling by correctly processing file paths.
- **Stability**: Resolved WebKit process crashes on media-heavy pages.


## [2.5.3] - 2026-02-16

### Fixed
- **Downloads**: Fixed download destination handling by using proper path string conversion (`to_string_lossy`) instead of URI format.


## [2.5.2] - 2026-02-16

### Fixed
- **Security**: Fix JS injection and path traversal vulnerabilities in download handling.

## [2.5.1] - 2026-02-15

### Fixed
- **Stability**: Handle WebKit web process crashes with auto-reload and user notification.
- **Security**: Fix JS injection and path traversal vulnerabilities.
- **Robustness**: Fix panic in notification handling and resolved all clippy warnings.

## [2.5.0] - 2026-02-14

### Added
- **Multi-Account**: Complete multi-account support with sidebar switching, tray menu integration, and unread counting.
- **Zoom**: Added per-account zoom settings and reworked accessibility zoom.

### Fixed
- **Startup**: Resolved race conditions when starting in background and initializing tray icon.
- **Resources**: Fixed file descriptor exhaustion issues.
- **Notifications**: Fixed issue where desktop notifications weren't clearing when window gained focus.
- **Downloads**: Added fallback to XDG Downloads directory when download-directory is unset.


## [2.4.2] - 2026-02-08

### Added
- **Zoom Support**: Added zoom controls (Ctrl +/-/0), persistence, and preference settings.

### Fixed
- **Window Size**: Fixed window size increasing on restart.

## [2.4.1] - 2026-02-06

### Fixed
- **Startup Reload**: Fixed an issue where the webview would double-reload on startup due to improper window size initialization (Mobile/Desktop detection).

## [2.4.0] - 2026-02-06

### Added
- **Call Preparation**: Added underlying WebRTC permission handling for Camera and Microphone to support future WhatsApp Web voice and video calls.
- **Mobile UI**: Improved resizing logic for better responsiveness on mobile devices.

## [2.3.6] - 2026-02-04

### Fixed
- **Notifications**: Respect system "Do Not Disturb" settings on GNOME (suppresses sound and lowers visual priority).

## [2.3.5] - 2026-02-02

### Fixed
- Fixed tray icons rendering black on light/dark themes in KDE
- Restored correct PNG app icons with transparent backgrounds
- Removed complex runtime icon rendering to improve stability
- Fixed icon visibility issues across different desktop environments


## [2.3.4] - 2026-02-02

### Fixed
- **Freezing**: Fixed frequent app freezing on resume by reverting `CacheModel::DocumentViewer` optimization.
- **Background Startup**: Fixed issue where app would show window despite "Start in background" setting being enabled.
- **Styling**: Fixed symbolic icon rendering to correctly use `currentColor` and cleaned up SVG assets.

### Changed
- **Memory**: Optimized `mobile_responsive.js` to prevent excessive DOM observation and reduce memory usage.

## [2.3.3] - 2026-01-24

### Fixed
- **UI**: Fixed window resize behavior to prevent excessive reloading on resize.
- **Notifications**: Fixed background notifications by ensuring window realization and visibility spoofing.
## [2.3.2] - 2026-01-18

### Fixed
- **Build**: Fixed Flatpak build failure by correcting cargo source vendor directory path.

## [2.3.1] - 2026-01-18

### Fixed
- **Crash**: Resolved "Too many open files" crash by correcting file descriptor leaks in notification handling.
- **Stability**: Fixed issue where notification proxy creation was not reused, causing resource exhaustion.
- **Zombie Processes**: Fixed potential zombie process accumulation during custom sound playback.


## [2.3.0] - 2026-01-17

### Added
- **Ctrl+N for New Chat**: Native keyboard shortcut to open new chat sidebar via simulated keypress.
- **Mobile Layout Support**: Responsive layout for mobile Linux phones (Phosh, Plasma Mobile, Lomiri) with auto-detection based on desktop environment and window width.
- **Tray Icon Toggle**: Click the system tray icon to show/hide the application window.
- **Window Size Persistence**: Window dimensions are saved when hiding and restored when showing.

### Changed
- **Mobile Layout Setting**: Changed from boolean toggle to dropdown (auto/enabled/disabled) for better control.
- **User Agent**: Switched WebView to Chrome on Linux user agent for improved WhatsApp Web compatibility.
- **Ko-Fi Badge**: Added support button to README.


## [2.2.2] - 2026-01-12

### Changed
- **Metadata**: Updated application summary and description to better comply with AppStream/Flathub guidelines.

## [2.2.1] - 2026-01-11

### ✨ New Features

- **🔔 Notification Chat Linking**: Clicking a notification now opens the exact chat in the application window.
- **📷 Webcam Support**: Added full support for using the camera in WhatsApp Web (e.g., for Status updates and Video Calls).
- **🔒 Permission Dialogs**: Added new permission dialogs for Camera and Microphone access with persistent "Allow/Deny" settings.
- **📲 Device Access**: Updated sandbox permissions to ensure reliable webcam device detection.
- **👥 Credits**: Updated About dialog with new contributors and GitHub URLs.
- **🙏 Acknowledgements**: Replaced Vala with The Rust Project in special thanks.

## [2.1.0] - 2026-01-10

### ✨ New Features

- **📋 Enhanced Clipboard Support**: Improved image paste functionality with Base64 encoding and JavaScript injection for reliable WhatsApp Web compatibility.
- **🖱️ Middle-Click Paste**: Added primary selection paste support via middle mouse button click.

### 🐛 Bug Fixes

- **Clipboard**: Fixed double-paste issue when using middle-click (now only pastes primary selection, not regular clipboard).


## [2.0.9] - 2026-01-07

### ✨ New Features

- **New Icons**: Updated application icons for a fresh look (Thanks to @oiimrosabel).

### 🐛 Bug Fixes

- **Packaging**: Fixed missing GSettings schema in Flatpak builds, resolving startup crashes.
- **Metadata**: Added missing VCS browser URL to AppStream metadata to satisfy linter warnings.
- **Documentation**: Corrected "Built with Vala" references to "Built with Rust" in metadata.

## [2.0.8] - 2026-01-06

### Changed
- **Notifications**: Switch to **XDG Notification Portal** (`ashpd`) for native notifications in sandboxed environments.
- **Permissions**: Remove `org.freedesktop.Notifications` permission from manifests.

### Fixed
- **Downloads**: Fixed "Open" action for downloaded files in Flatpak (using `ashpd`).
- **Input**: Fixed **Dead Keys** (composition) bug by disabling navigator overrides.


## [2.0.7] - 2026-01-02

### Changed
- Switch to XDG Background Portal for autostart functionality.
- Add PipeWire permission (`xdg-run/pipewire-0`) for improved audio support.

### Fixed
- **Auto-Start**: Implemented robust toggling using a global Tokio runtime to prevent XDG Portal hangs on repeated requests.
- **Quit**: Improved window closing logic to ensure application termination.

## [2.0.6] - 2026-01-02

### Added
- Add Sabri Ünal as a contributor to the About dialog.

## [2.0.5] - 2026-01-02

### Added
- Restore `xdg-config/autostart` permission (linter exception granted).

## [2.0.4] - 2026-01-02

### Fixed
- Remove unnecessary `xdg-config/autostart` permission to satisfy Flathub linter (autostart is handled via portals).

## [2.0.3] - 2026-01-02

### Added
- Add `--filesystem=xdg-config/autostart` permission to Flatpak manifest to support autostart functionality.

## [2.0.2] - 2026-01-02

### Fixed
- **Tray Icon**: Fixed missing tray icon on GNOME by granting `org.freedesktop.StatusNotifierWatcher` permission.

## [2.0.1] - 2026-01-01

### Added
- **Auto-Start**: Added a toggle in preferences to control "Run on Startup" behavior (default: false)
- **Development Icons**: Stripe pattern for development version icons
- **Translations**: Completed translation coverage for English (UK/US), Portuguese (BR/PT), and Spanish.

### Fixed
- **Auto-Start**: Fixed autostart toggle pathing for Flatpak environments
- **Tray Icon**: Fixed quit behavior to properly terminate the application
- **Audio Playback**: Resolved issues with voice messages and video playback audio output.
- **Build**: Fixed installation issues with GSettings schemas and desktop file naming for development builds.
- **Build**: Migrated Flatpak build logic to `meson.build` for better offline build support.
- **Flatpak Build**: Fixed `appstreamcli compose` errors and ensured correct asset installation.

### Changed
- **Build System**: Improved `cargo-sources.json` generation and synchronization.

## [2.0.0] - 2025-12-29

### Added
- **Rewrite in Rust**: Complete rebuild of the application using native Rust, GTK4, and Libadwaita for superior performance and memory safety.
- **System Tray Icon**: Support for background execution with unread message indication.
- **Custom Notification Sounds**: Integrated 5 custom sound options including "WhatsApp" style, with preview capability.
- **Accessibility Suite**: Full accessibility implementation including High Contrast mode, Reduce Motion, Focus Indicators, Screen Reader optimizations, and Webview Zoom.
- **Auto-Correct**: Toggleable spell-checking auto-correction with dictionary management.
- **Keyboard Shortcuts**: Global F12 accelerator for Developer Tools and improved shortcut handling.

### Changed
- **Preferences UI**: Completely redesigned using Blueprint (`.blp`) for a modern, maintainable declarative UI.
- **Download Path Display**: Now shows friendly paths (e.g., `/home/user/Downloads`) instead of Flatpak portal paths.
- **Notification Settings**: Granular controls for messages, sounds, and downloads with a master toggle.

### Fixed
- **Startup Stability**: Resolved critical crashes related to modal properties and invalid settings.
- **Flatpak Integration**: Improved permissions for home directory access to fix file chooser limitations.
- **DevTools**: Fixed unreliable F12 shortcut registration.

## [1.1.1] - 2025-12-25

### Fixed
- Fixed critical 10-second startup freeze/spinner
- Implemented proper D-Bus activation for background execution

## [1.1.0] - 2025-12-12

### Added
- Microphone permission support for voice notes and calls
- "Start in background" preference option
- Manual reload action (Ctrl+R)
- Automatic reload when network connection is restored
- MPRIS workaround documentation in README

### Changed
- Optimized application startup and shutdown performance
- Made dictionary loading asynchronous to prevent UI freeze
- Debounced settings saves to improve responsiveness

### Fixed
- Fixed missing spell check dictionaries on startup
- Resolved 20s freeze during application lifecycle events

## [1.0.3] - 2025-10-21

### Changed
- Updated build configuration and dependencies
- Enhanced packaging for better compatibility

### Fixed
- Minor bug fixes and stability improvements

## [1.0.2] - 2025-10-20

### Changed
- Updated about dialog screenshot
- Updated application screenshots
- Minor README corrections

## [1.0.0] - 2025-10-01

### Added
- **Notifications**: Fully working native notifications with persistent permission state
- **Image Paste Support**: Ctrl+V now works for both text and images
- **Download Manager**: Custom download directory with toast notifications
- **Spell Checking**: 80+ language dictionaries with auto-detection
- **Accessibility**: Enhanced screen reader support, keyboard navigation, and focus indicators
- **Keyboard Shortcuts**: Comprehensive shortcuts dialog (F1)

### Fixed
- Fixed WhatsApp Web notification banner appearing on every launch
- Fixed notification permission not persisting across sessions
- Fixed Ctrl+V paste for text content by allowing native browser behavior
- Fixed WebView zoom being enabled by default (now disabled)

### Changed
- Refactored Window.vala into specialized manager components
- Reorganized codebase with PascalCase filenames
- Removed Do Not Disturb (DND) feature (handled by system)
- Removed custom logging and crash reporting systems
- Improved storage configuration and permission handling

## [0.9.4] - 2025-09-14

### Added
- WebKit cache control setting for improved rendering

### Changed
- Runtime platform update
- Build system improvements

### Fixed
- Various bug fixes and stability improvements

## [0.9.3] - 2025-09-10

### Added
- Enhanced emoji support with Noto Color Emoji font
- External link handling with system browser
- Improved build configuration

### Fixed
- Emoji rendering issues
- Link opening in external applications

## [0.9.2] - 2025-09-08

### Added
- External link handling improvements

### Fixed
- Various bug fixes
- Build and dependency issues

## [0.9.1] - 2025-09-05

### Added
- Initial stable release features
- WebKit optimizations

### Fixed
- Meson and dependency version requirements
- Build configuration issues

## [0.9.0] - 2025-09-01

### Added
- Initial public release
- GTK4 and LibAdwaita integration
- WhatsApp Web wrapper functionality
- Native desktop notifications
- Theme support (Light/Dark/System)
- Basic preferences dialog
- Flatpak packaging

---

## Types of Changes

- `Added` for new features
- `Changed` for changes in existing functionality
- `Deprecated` for soon-to-be removed features
- `Removed` for now removed features
- `Fixed` for any bug fixes
- `Security` for vulnerability fixes

## Release Notes

### Version 1.0.0 Highlights

This major release marks Karere as stable and production-ready with:

- **Fully Working Notifications**: Complete notification system with persistent permissions
- **Enhanced Accessibility**: Comprehensive a11y support including screen readers, keyboard navigation, and high contrast
- **Image & Text Paste**: Seamless clipboard integration for both content types
- **Download Manager**: Custom download paths with notification feedback
- **Spell Checking**: Multi-language support with 80+ dictionaries
- **Code Quality**: Major refactoring for maintainability and performance

### Migration from 0.9.x to 1.0.0

No migration steps required. Settings and data are preserved across versions.

### Known Issues

- Some optional codec libraries (libjxl, libSvtAv1Enc, libtheoraenc) are not included but don't affect core functionality
- GStreamer plugin warnings may appear in logs but don't impact application behavior

---

For more details on each release, see the [commit history](https://github.com/tobagin/karere/commits/main).
