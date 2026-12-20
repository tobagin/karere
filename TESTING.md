# Manual smoke tests

- [ ] Window opens, page renders.
- [ ] Scroll wheel works.
- [ ] Click + type in search box.
- [ ] Resize window: no stretch or tearing.
- [ ] HiDPI on 2x monitor: crisp text.
- [ ] `webrtc.github.io/samples/src/content/peerconnection/pc1/` completes a peer connection.
  - [ ] `getUserMedia` triggers AdwAlertDialog prompt.
  - [ ] Allow → camera + mic active.
- [ ] Open/close 50 times: no leaked memory (`heaptrack ./karere`).
- [ ] After quit: `ps -ef | grep karere` shows no orphan processes.

### Plasma tray icons (#228)

- [ ] Install the build on Plasma and check the tray on light and dark panels.
      The glyph should follow the panel text colour and match the neighbouring
      Breeze icons in size. At 22 px the artwork should occupy 16 px.
- [ ] Receive a message, then read it. The orange badge should appear with a
      transparent gap around it and disappear when the unread count reaches zero.
- [ ] Check that other desktops still use the original full-size symbolic icons.

### Missing stickers (#224)

Use a test chat with one static sticker and one animated sticker. Check the
same items in the picker and the chat, then compare with Chromium on the same
network. Fully quit Karere between runs with GPU Rendering enabled and disabled.

If a sticker is blank, launch with `--debug`, press F12 and inspect the blank
area in Elements. For an `img` selected there, evaluate
`[$0.complete, $0.naturalWidth, $0.naturalHeight]` in the console. A completed
image with zero width has no decoded image. If dimensions are positive, check
whether resizing the window or toggling GPU Rendering restores the picture.
If there is no image element, record whether a canvas or placeholder appears.
Report only dimensions, the element type and any network error codes. Keep
message contents, media URLs and network captures private.

### Message hover with software rendering (#223)

Fully quit Karere between runs, including any background instance. Use the same
chat, window size and zoom for both launches of a build containing this change.

```sh
KARERE_GPU_OSR=0 KARERE_CPU_FULL_PAINT=0 bash ./run-dev.sh
KARERE_GPU_OSR=0 KARERE_CPU_FULL_PAINT=1 bash ./run-dev.sh
```

Hover over the same message in each run. Check whether the caret appears,
whether clicking its usual location opens the menu, and whether resizing the
window changes the result. A difference implicates the partial copy or upload
path. It does not identify which step lost the update.

Only `KARERE_CPU_FULL_PAINT=1` forces full CPU view copies and uploads. It can
increase CPU and memory bandwidth use. Leave it unset for normal operation.
It has no effect on accelerated frames.

### Text selection and clipboard (#178)

Use only synthetic/non-sensitive text when recording evidence.

- [ ] On Wayland, drag across several words and multiple lines in a received and sent message; the highlight follows the pointer and remains after release.
- [ ] Immediately press Ctrl+C (before pausing after the drag), then paste into an external GTK text editor; the exact Unicode/multi-line selection appears.
- [ ] Repeat using right-click → CEF **Copy**; dismissing the menu without choosing an item must not change the clipboard.
- [ ] Click without selecting and press Ctrl+C; pre-existing regular clipboard content must remain unchanged.
- [ ] Select text normally, then middle-click in an editable field; PRIMARY selection paste still works once and ordinary selection alone does not overwrite regular CLIPBOARD.
- [ ] Switch between two accounts and repeat; input and copied text must always come from the visible account.
- [ ] Repeat at desktop and narrow/mobile-responsive widths, and at 1× and 2× scale factors.
- [ ] Repeat the drag, immediate Ctrl+C, and context-menu Copy checks on X11.
- [ ] On touch hardware, verify touch scrolling/taps remain independent and do not produce duplicate mouse clicks.

## Automated

Use rustfmt and Clippy for your toolchain. Run the repository-wide gates from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

```sh
tools/verify-po.sh  # translation catalog health gate (sentinels, msgfmt, LINGUAS parity, version)
meson compile -C build-pot karere-pot && tools/verify-po.sh  # must report ALL CHECKS PASSED
```

The startup integration test launches the application by its fixed application ID. If another Karere instance is active on the session bus, run the test suite in an isolated session with `dbus-run-session -- cargo test --workspace --all-targets`.

### Software GLES startup (issue #177)

The startup regression launches the real `karere --url about:blank` binary three times. First, a debug-only legacy desktop-GL contract must still fail to get a GL context and prove the app falls back to software frame presentation and spawns the browser anyway. It then verifies the fixed GLES contract as a visible window and with `start-in-background` prewarm followed by presentation. Xvfb provides deterministic X11; Mesa is pinned to llvmpipe with desktop GL capped below the required 3.0 API while GLES 3.2 remains available. Accelerated OSR is disabled so CEF uses its CPU `on_paint` fallback, and the production `GSK_RENDERER=gl` policy remains active. The fixed launches require a GLES 3.x context and browser spawn and fail on a GLArea/context-creation error, timeout, premature exit, or unclean app-action shutdown.

```sh
dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' \
  cargo test --test gl_context_startup -- --nocapture --test-threads=1
```

Requirements: `Xvfb`, `dbus-run-session`, `gapplication`, `gsettings`, `glib-compile-schemas`, and a Mesa llvmpipe installation. This committed fixture covers fallback X11; PinePhone Wayland/Phosh remains a supplemental hardware smoke test. The reporter supplied no full startup log beyond an error about creating a GL context, so the regression rejects both Karere's `GLArea realize error` diagnostic and common GL-context creation-error wording without claiming an unobserved exact message.

Production-widget contract and CPU-frame state tests run with:

```sh
GSETTINGS_SCHEMA_DIR="$PWD/target/test-schemas" GSETTINGS_BACKEND=memory \
  xvfb-run -a cargo test -- --nocapture web_view::tests:: web_view::gl::tests::
```

Generate `target/test-schemas/gschemas.compiled` from `data/io.github.tobagin.karere.gschema.xml.in` (substituting the stable app ID/path) before that command; the integration test performs this setup automatically.

### User GTK stylesheet live reload

The `gtk_css` unit tests (event filtering, atomic-replacement detection) run in the normal `cargo test` suite. The behavior tests — reload on write/import change/atomic replace/delete, debouncing, and cleanup on drop — need a GTK display and are ignored by default; run them under Xvfb:

```sh
xvfb-run -a cargo test --bin karere -- --ignored gtk_css::tests
```

Manual check on Wayland: with Karere running, edit `$XDG_CONFIG_HOME/gtk-4.0/gtk.css` (or a file it `@import`s, e.g. Noctalia's `noctalia.css`) and confirm the native headerbar/window chrome changes within ~150 ms without restarting. Switching Noctalia themes repeatedly should track the generated CSS without accumulating providers or monitors.

### PinePhone / Mobian Flatpak smoke

On a PinePhone running Mobian 13 under Phosh:

1. Install the current aarch64 Flatpak from Flathub (or the locally built Devel manifest).
2. Run `flatpak run io.github.tobagin.karere --url about:blank` from a terminal and confirm the log reports `GLArea context ready: api=...GLES... version=3.x`, with no `GLArea realize error`.
3. Launch normally and confirm WhatsApp renders, accepts touch input, and remains visible after portrait/landscape resize.
4. Enable **Start in Background**, restart, then present Karere from the app launcher/tray and confirm the prewarmed browser appears rather than a blank GLArea.
5. Quit and confirm no Karere/CEF process remains. Capture a screenshot and terminal log as release evidence.

### Coordinate probe — pointer alignment (#158)

Synthetic fixture `tests/fixtures/coord-probe.html` is an 8×5 labeled grid (each cell 100×100, total 800×500) with full-document click capture. Each click writes compact JSON into `document.title` (`{x:clientX,y:clientY,innerW,innerH,dpr,clientW,clientH}`, last event wins, ≤ ~100 chars) and mirrors it on `window.__karereProbe.last` for CDP `Runtime.evaluate`. The page is loaded via `--url 'data:text/html,…'` (URI-encoded, no server, no sandbox filesystem needed) so both native and Flatpak runs work.

Harness `tests/coordinate_probe.sh` drives the real input path under `xvfb-run` for the matrix `{GDK_SCALE=1@1280x800, GDK_SCALE=2@2560x1600} × {cpu-osr (KARERE_GPU_OSR=0), gpu-osr (KARERE_GPU_OSR=1)}`. For each config it: launches the target with `--debug` (CDP on `127.0.0.1:9333` only in this disposable run — release gating in `src/cef_runtime.rs` is unchanged), deterministically positions the window (`xdotool search/getwindowgeometry/windowmove` to 0,0), calibrates the content origin with one probe click (derives header/border offset from observed vs screen coords), synthesizes clicks at 4 known cell centers via `xdotool mousemove --sync` + `click 1`, and polls the recorded coords via `xdotool getwindowname` (title) with a CDP `/json/list` fallback. One JSON row per config is printed to stdout with `expected` vs `observed` `clientX/Y`, per-axis error, viewport metrics, and a capped `joint_logs_tail` from stderr (scale/zoom/paint joints). Inline and standalone negative controls verify detection (intentionally wrong expectation must produce `error >1px` and be flagged). `GSK_RENDERER=gl` and Mesa llvmpipe fixture (`MESA_GL_VERSION_OVERRIDE=2.1`, `MESA_GLES_VERSION_OVERRIDE=3.2`) are preserved.

```sh
# Full matrix (native binary default — build first)
cargo build --bin karere
# Isolated session avoids host Karere instance stealing the new window (else
# secondary-instance forwarding → "window not found"; use dbus-run-session)
dbus-run-session -- bash tests/coordinate_probe.sh
# Single negative control (proves harness can detect misalignment)
dbus-run-session -- bash tests/coordinate_probe.sh --negative
# Flatpak Devel build — always use the Devel app-id (io.github.tobagin.karere.Devel),
# never the prod id (io.github.tobagin.karere); prod is the shipped release, Devel
# is the local build under test (build with: FLATPAK_BUILDER_EXTRA_ARGS=--disable-rofiles-fuse ./build.sh --dev)
dbus-run-session -- bash tests/coordinate_probe.sh --bin "flatpak run io.github.tobagin.karere.Devel"
```

Requirements: `Xvfb` (`xvfb-run`), `xdotool`, `python3`, `gsettings`/`glib-compile-schemas`, `curl` (optional for CDP fallback). Run under `dbus-run-session --` to isolate from any host Karere instance (host instance causes secondary-instance forwarding and `window not found` failures). Flatpak tests **must** target `io.github.tobagin.karere.Devel` (the local `--dev` build); `io.github.tobagin.karere` is the prod/stable Flatpak and is not rebuilt from this tree. The harness auto-resolves the effective `APP_ID`/`GSettings` schema from `KARERE_BIN` so Devel uses its own `io.github.tobagin.karere.Devel` schema. Each row's `passed`/`worst_error_px` indicates whether the config reproduced the reporter's sustained `>1px` symptom. No real account or chat content is ever loaded (synthetic probe only).

### Pointer-alignment probe (chrome + fractional)

Extends the synthetic probe with a chrome-mimicking fixture and fractional Wayland matrix.

- **Chrome-mimic fixture:** `tests/fixtures/coord-probe.html` gains `?chrome=1` / `?h7=1` / `window.__forceH7` mode that wraps the 8×5 grid in a fixed header (60 px) + side panel (360 px) and a scrolled/transformed container (`transform: translate(10px,20px)` + `scrollTop 80`). The harness injects `window.__forceH7=1` into the data URL so `location.search` detection works without a server. The title JSON is extended with `originX/originY/gridLeft/gridTop/scrollX/scrollY/visualViewport` diagnostics so calibration can compute `contentOrigin`.
- **Origin-calibrated harness:** `tests/coordinate_probe.sh --chrome` loads the fixture in chrome mode, performs a one-probe calibration click to derive `contentOrigin` via `getBoundingClientRect`/`visualViewport`/`scrollX/Y`, then runs remaining cell-center clicks asserting calibrated `|clientX−expectedCalibrated| ≤1px` per axis. Default (no `--chrome`) keeps the synthetic behavior unchanged.
- **Fractional Wayland:** `tests/coordinate_probe.sh --fractional` queries `gsettings get org.gnome.mutter experimental-features`; if neither `scale-monitor-framebuffer` nor `xwayland-native-scaling` is enabled, it prints `SKIP: fractional unverified on this host — missing Mutter experimental-features` and emits `SKIP` JSON rows. When the features are enabled but the host is Xvfb/non-Wayland, the harness still emits explicit `SKIP` rows (`transient scale set not implemented … needs operator Wayland session`) rather than a fake PASS — a true 125/150 % matrix requires an operator Wayland session that can drive `org.gnome.Mutter.DisplayConfig ApplyMonitorsConfig` with trap-restore; integer `GDK_SCALE=1/2` matrix still runs deterministically under Xvfb and findings record host session type and whether fractional was actually exercised.
- **Real-page opt-in (privacy gate):** `KARERE_H7_REAL_PAGE=1 tests/coordinate_probe.sh --chrome` (or `KARERE_H7_REAL_PAGE_URL=<snapshot-file-url>` for an offline mirror) loads the live WhatsApp snapshot with a CDP-injected `window.__karereProbe` recorder and the same origin-calibrated protocol; when unset the harness prints `SKIP: real-page gated — set KARERE_H7_REAL_PAGE=1 for operator-authorized run`, does not attempt login, and runs the offline chrome-mimic fixture instead. No real account is used by default.
- **Flags / env:** `--chrome`, `--fractional`, `--negative` (composes as `--chrome --negative` which must FAIL), `KARERE_H7_REAL_PAGE=1`, `KARERE_GPU_OSR`, `KARERE_BIN`/`KARERE_APP_ID`, `GDK_SCALE` matrix.
- **JSON results:** synthetic rows → `coord-probe-results.json`, H7 chrome/fractional rows → `coord-probe-h7-results.json` (both git-ignored, kept for diffing; also appended to disk as each row is printed). Each row includes `expected` vs `observed` vs `originCorrected`/`expectedCalibrated` vs `error`/`calibrated_error` plus viewport metrics and joint `coord:` logs.

```sh
# Synthetic only (default)
dbus-run-session -- tests/coordinate_probe.sh
# Chrome-mimicked H7 probe (header+panel+transform+scroll, calibrated)
dbus-run-session -- tests/coordinate_probe.sh --chrome
# Fractional Wayland (SKIP on Xvfb; requires operator Mutter Wayland for 125/150% PASS)
dbus-run-session -- tests/coordinate_probe.sh --chrome --fractional
# Negative control must FAIL (proves detection)
dbus-run-session -- tests/coordinate_probe.sh --chrome --negative
# Real-page opt-in (operator-authorized only)
KARERE_H7_REAL_PAGE=1 dbus-run-session -- tests/coordinate_probe.sh --chrome
```

### Fractional Wayland — operator-driven verification

Why fractional needs a live Mutter session: `Xvfb` has no compositor fractional scale — it only supports integer `GDK_SCALE` (1×/2×). Fractional 125%/150% logical scales are driven by Mutter's `scale-monitor-framebuffer` (fractional framebuffer) and/or `xwayland-native-scaling` (XWayland native scale) experimental features. The harness handles whichever the host exposes and does not assume both. Under `GDK_SCALE` the integer matrix stays correct; logical 1.25/1.5 must be driven via the compositor's `org.gnome.Mutter.DisplayConfig` `ApplyMonitorsConfig` on a real Wayland session.

Default behavior: `bash tests/coordinate_probe.sh` runs the integer matrix and emits honest SKIP rows for 1.25/1.5 with machine-parseable `{"fractional":{"available":false,"reason":"not-opted-in","required_features":["scale-monitor-framebuffer","xwayland-native-scaling"]}}` and a human message `needs operator Wayland session`. No display mutation occurs without opt-in.

Operator-gated PASS:

```sh
# Verify host prerequisites
echo $XDG_SESSION_TYPE  # must be wayland
echo $WAYLAND_DISPLAY   # must be non-empty (e.g. wayland-0)
gsettings get org.gnome.mutter experimental-features  # must contain scale-monitor-framebuffer and/or xwayland-native-scaling
gdbus introspect --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig | grep ApplyMonitorsConfig
gsettings get org.gnome.desktop.interface scaling-factor

# Transient verification — mutates live session transiently, restores on EXIT/INT/TERM
KARERE_FRACTIONAL_WAYLAND=1 bash tests/wayland_fractional_verify.sh [--bin target/debug/karere]
# or via harness
KARERE_FRACTIONAL_WAYLAND=1 bash tests/coordinate_probe.sh --fractional-wayland
# also: bash tests/coordinate_probe.sh --fractional-wayland  (flag equivalent to env)
```

What it does: saves current `GetCurrentState` (serial + logical_monitors), installs `trap restore EXIT INT TERM` (idempotent, re-fetches fresh serial before restore), calls `gdbus org.gnome.Mutter.DisplayConfig ApplyMonitorsConfig` with method 1 (temporary, never persistent method 0) to set the primary logical monitor to 1.25 then 1.5 (other monitors unchanged, preserving `transform`/`primary`/`position`, with fresh serial per apply), sleeps ≥1s for compositor settle, re-runs the synthetic (8×5 grid) probe for both CPU OSR (`KARERE_GPU_OSR=0`) and GPU OSR (`KARERE_GPU_OSR=1`) and, when `tests/fixtures/coord-probe-whatsapp.html` exists, the chrome-mimic probe likewise for both paint paths (otherwise emits a `chrome-mimic pending` SKIP row rather than a synthetic duplicate) through the production `GDK→GTK→CEF→page` path at that logical scale (via `xdotool` + title/CDP readback), validates `|clientX-expected|<=1px` per axis (`worst_error_px<=1`), and restores the original monitor configuration even on failure (gating exit code on `restore.equal`). Output is one JSON object per scale plus `restore:{before,after,equal}` and `summary` with `passed:true` per scale when `worst_error_px<=1`.

Prerequisites: `gdbus`, `gsettings`, `python3` (with `gi`/`Gio`), `xdotool`, `curl` (CDP fallback), a GNOME/Mutter Wayland session, and **CDP port 9333 free** — the app's devtools port is a fixed constant (`src/devtools.rs`), so close any running Karere started with `--debug` first; otherwise the probe's readback would target the wrong process and the wrapper SKIPs with reason `cdp-port-held`. Refuses when `XDG_SESSION_TYPE!=wayland`, `WAYLAND_DISPLAY` empty, `gdbus` missing, `GetCurrentState` fails, `ApplyMonitorsConfigAllowed` false, or neither experimental feature is enabled — emitting structured SKIP JSON with `reason` enum (`not-wayland`, `xvfb`, `no-gdbus`, `no-displayconfig`, `missing-feature`, `permission-denied`, `not-opted-in`, `cdp-port-held`) and exit 0. Never mutates display without the opt-in flag and without passing all gates; refuses to run as root. Verify restore via post-run `gdbus call GetCurrentState` equals pre-run scale.

`--help` for each harness prints the flag and env contract:

```sh
bash tests/coordinate_probe.sh --help
bash tests/wayland_fractional_verify.sh --help
```

### Text selection automation

- [ ] `cargo test` — unit and headless integration coverage, including ordered raw mouse drag lifecycle, click counts, touch-emulation suppression, HiDPI coordinates, CEF Copy command classification, IPC, clipboard sanitization/caps, and clean SIGTERM exit.
- [ ] `node tests/copy_bridge.test.js` — executes the production injected copy bridge with populated, duplicate, Unicode/multi-line, immediate-copy, PRIMARY debounce, and empty/collapsed selection cases, plus cut (capture-phase snapshot, page clipboardData, plain inputs, never cancelling the deletion) and `image/png` ClipboardItem writes (#196).
- [ ] `bash tests/flathub_beta_cef_policy.sh` — offline; asserts the flathub-beta CEF/engine policy (beta manifest mirrors stable: CEF tag, archive.json names, karere tag, GSK_RENDERER=gl, zero chromium-148).

## Before a release

Run the offline checks and the Rust gates, then the manual smoke tests above on a Flatpak build of the release candidate:

```sh
tests/run-offline.sh                                   # every offline check, one pass/fail line each; non-zero exit on failure
tests/run-js.sh                                        # injected JS bundle tests (needs node)
cargo test --workspace --all-targets                   # see Automated above
```

## Reporting problems

File bugs at **<https://github.com/tobagin/karere/issues>** and include:

- **Version**: `flatpak info io.github.tobagin.karere` (confirm it shows the released version)
- **Desktop**: GNOME/KDE/other, Wayland or X11, distro
- **Steps to reproduce** + what you expected vs. saw
- **Logs**: run `flatpak run io.github.tobagin.karere` from a terminal, paste relevant output
- For crashes: install the `io.github.tobagin.karere.Debug` extension and attach a backtrace with `flatpak-coredumpctl io.github.tobagin.karere`
