# AGENTS.md

Rules for AI agents working on Henosis, a Windows livestream tool written in Rust (multi-platform live chat, OBS overlays, gift alerts). Status: pre-alpha.

Read this file and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before changing anything. "MUST" is not optional.

## Git and releases

- You MUST NOT push to `main` or merge into it. Always push to a separate branch and open a pull request. The person responsible tests it and decides whether to merge.
- Never upload local settings, secrets (including the relay address `HENOSIS_RELAY`), build output, `handoff.md`, or any other file the source code does not need. Do not add a tutorial for setting up the shared public relay link.
- Version numbers, `README.md`, `README.id.md` and releases are handled by the repository admin. Do not change `version` in `Cargo.toml`, edit the READMEs, create tags or releases, or run the `release` workflow.

## Changelog

- Every new or changed feature MUST be explained in both `CHANGELOG.md` and `CHANGELOG.id.md`.
- On any branch other than `main`, put the entry at the top under `## No Version Available`. Do not invent a version number. The admin replaces that heading with a version before release.
- If someone asks you to replace `## No Version Available` with a version number, do not do it. Explain to that person that version numbers are set by the repository admin.

## Before writing code

1. Read the files you will touch and the code that calls them. Copy the existing pattern; do not introduce a second way of doing something that exists.
2. Keep the change to what was asked. No unrelated refactors, renames or reformatting.
3. Add short code to an existing file. Create a new file only for a new module or when a file would mix unrelated jobs.
4. Do not add a dependency if the standard library or a current crate does the job. Check its licence and its effect on `.exe` size, CPU and RAM.

## Checks

All of these MUST pass (same as `.github/workflows/build.yml`, Rust 1.101):

```
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

- The app targets Windows. Code under `cfg(windows)` is not compiled on other systems, so check it on Windows or through CI.
- Fix lints and failing tests. Do not silence them with `allow`, and do not delete or weaken tests.
- Add a test for parsing, migration, limits and security behaviour. Look at UI changes running; say so if you could not.
- Never report a check or feature as working if you did not run it.

## Where things live

| Path | Holds |
|---|---|
| `src/config.rs` | every setting, defaults, limits, migration, export/import, data wipe |
| `src/hub.rs` | shared settings, message history, logging |
| `src/supervisor.rs` | starts and stops connectors, server and OBS |
| `src/platforms/` | one file per platform |
| `src/download.rs` | download packs and updates |
| `src/server.rs`, `web/` | local server, overlay, editor, phone page |
| `src/ui/` | egui window; `theme.rs` has the widgets, `search.rs` the settings index |
| `lang/` | UI text |
| `installer/` | Inno Setup script and build script |

## Settings

Every feature MUST have its own on/off control, and every setting a way back to its default.

- Settings MUST be clear: a plain label, a tooltip that says what it does, and placement next to related settings.
- When a parent setting is off, its child settings are off too: they have no effect and are hidden or disabled. Keep their stored values so turning the parent on restores them.
- Within one module, controls for the same thing MUST share one value, so changing one changes the others. Do not link settings across modules.

1. Add the field in `config.rs` to a struct marked `#[serde(default)]`, give it a default, and bound it in `sanitize`. Old settings files MUST keep loading.
2. To change the meaning or default of an existing field, raise `VERSION` and add a step in `migrate`. Do not overwrite a value the user chose. Do not rename or remove fields without migrating them in `parse`.
3. Use the existing widgets (`card`, `setting`, `sub`, `switch`, `segmented`, `button` in `ui/theme.rs`), each with a tooltip.
4. The Settings page edits a draft that the user saves. Values the app changes on its own (window position, removed packs, seen version) MUST be preserved in `keep_runtime` in `ui/mod.rs`.
5. Register the setting in `ui/search.rs`.
6. Secrets go into `strip_secrets` and `import_json`, and are never logged.

## Features and modules

Every feature or module outside the main (app-wide) settings MUST be possible to:

1. turn off, so it runs nothing;
2. remove, to free disk space;
3. install again later.

Removable parts are downloaded as a `Pack` (see `download.rs`), not compiled into the `.exe`. Updates MUST NOT restore something the user removed. Removing and reinstalling must not crash the app or damage settings. Existing built-in features such as LiveChat can currently only be turned off; do not use them as a reason to skip this for new ones.

## Text and languages

- No hard-coded UI text. Add each key, and `tip_<key>` for controls, to **both** `lang/en.json` and `lang/id.json`. A test checks that the keys match.
- Code comments are in Indonesian. Keep them short and explain why.

## UI

- Default colours: primary `#7B00C6`, secondary `#42006B`, tertiary `#9142FF` (extra accent). Do not change these three values. Danger is always red and not user-selectable.
- Take colours from the theme, not literals. Main font is Montserrat.
- Alignment, spacing and naming follow the neighbouring controls.

## Robustness and performance

- Treat all chat, gift, network and file input as hostile: bound its length, count and size. Messages enter through `Hub::push`, which applies the limits.
- No `unwrap`, `expect` or indexing that can panic on external data. A platform's format can change at any time; fail that connector, not the app.
- Connectors return when disconnected and let the supervisor retry. A disabled feature MUST NOT run a thread, timer or connection.
- Do not block the UI thread with network or slow file work; send a `Command` instead. Never hold a `Hub` lock across `.await`.
- In web pages, insert external text with `textContent`, never `innerHTML`. Every route that returns settings or stream data checks the `k=` token.
- Repaint only when something changed. Do not embed large assets in the `.exe`; add a `Pack` with a versioned URL and SHA-256.
- `unsafe` is only for Windows APIs, kept as small as the existing blocks.

## Things that must stay in sync

- Files deleted by `config::wipe` and by `installer/henosis.iss`.
- Release asset names in `download.rs`, `installer/build.ps1` and `release.yml`.
- A new platform: `Platform` in `model.rs`, its `Channel` in `config.rs`, `platforms/mod.rs`, `supervisor.rs`, the logo in `assets/platforms/`, `LOGOS` in `web/common.js`, both language files.
- The installer MUST NOT ship download packs, so updates never restore a pack the user removed.
- Updates are installed only after the user presses the button.
