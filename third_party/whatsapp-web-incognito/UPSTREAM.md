# Upstream Source

- **Repository**: https://github.com/tomer8007/whatsapp-web-incognito
- **Commit**: `18b410357f1061a3f9edc406a0e028965928d7a1`
- **License**: GNU General Public License v2.0 (see `LICENSE` in this directory)

All files in this directory other than this `UPSTREAM.md` are kept unmodified
from upstream so future updates can be synced cleanly.

Karere integration glue (the `chrome.*` API shim, build-time bundler, and
opt-in Preferences toggle) lives outside this directory under `data/incognito/`,
`build.rs`, `src/handlers/render_process.rs`, `src/web_view/pool.rs`,
`data/io.github.tobagin.karere.gschema.xml.in`, `data/ui/preferences.blp`, and
`src/preferences.rs`.
