# Changelog

All notable changes to LibrePOS. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [v0.4.1-a10] — 2026-12-17

### Added
- Canonical GPL-3.0-only `LICENSE` file at the repo root.
- `license`, `repository`, and `description` fields in `Cargo.toml`.
- SPDX headers (`// SPDX-License-Identifier: GPL-3.0-only`) on all
  Rust and Slint source files.

### Changed
- README License section expanded to state GPL-3.0-only explicitly,
  link the `LICENSE` file, and note that Slint is used under its GPLv3
  option.
- Version bumped to `v0.4.1-a10`.

### Notes
- This is the licensing change that keeps LibrePOS on Slint's free
  GPLv3 track. The binary distributed via GitHub Releases is covered
  by the repo-root `LICENSE`.

## [v0.4.1-a9] — 2026-12-15

### Added
- Bill-level Notes field (under the Order panel) — a ~5-line text area
  for instructions like "customer wants extra spice on dumplings".
  Saved on the order record (new `orders.notes` column) and shown in
  bill preview, bill detail view, and the exported PDF.

### Fixed
- The Notes text field in the bill view was previously not wired to
  the main window or the database, so its content was lost when
  navigating away or closing the bill.

## [v0.4.1-a8] — 2026-12-15

### Added
- Auto-updater (`librepos-updater.exe`) — double-click on the Windows
  POS machine to fetch and install the latest `librepos.exe` from the
  GitHub release. Prompts before overwriting; leaves `librepos.db`,
  `exports/`, and `backups/` untouched.
- GitHub Actions CI — `cargo check`, `cargo clippy`, `cargo test` on
  every push / PR to `main`.
- GitHub Actions Release — on tag push, builds `librepos.exe` and
  `librepos-updater.exe` on `windows-latest` and publishes them as
  release assets. URL for the updater:
  `…/releases/latest/download/librepos.exe`.

## [v0.4.1-a6] — 2026-12-07

### Added
- Selectable color themes (Settings → Appearance): Dark (default),
  Light, Twilight, Nord, Solarized Dark. Choice persisted in the
  settings table and applied on startup.
- Five built-in palettes wired through the `Theme.active` struct;
  every component that already uses `Theme.*` colors updates
  instantly when the theme is switched.

## [v0.4.1-a2] — 2026-12-04

### Changed
- About screen version string now reads from `CARGO_PKG_VERSION` at
  runtime — `Cargo.toml` is the single source of truth for the base
  version; only the `-aN` suffix is edited per alpha.

## [v0.4.1-a1] — 2026-12-04

### Added
- Bills tab search now matches: status (`paid` / `unpaid` / `void`),
  payment mode (`cash` / `upi` / `card` / `due`), and void reason
  (`Customer cancelled`, `Wrong entry`, `Duplicate`, `Refunded`),
  in addition to the existing bill no / table / area / customer /
  phone matching.
- Bills tab columns are now **sortable** — click a header to sort
  ascending, click again for descending, arrow indicator shows the
  current sort. Default sort is Bill No, descending (newest first).
- Menu view item list now scrolls properly when items exceed the
  visible area (wrapped in `ScrollView`).

### Fixed
- Removed a duplicated search box in `ui/views/menu.slint` that was
  silently intercepting keystrokes and preventing `Ctrl+F` from
  focusing the real search box.

### Changed
- Version bumped to `v0.4.1-a1`.

## [v0.4.0-alpha.7] — (pre-session)

- Baseline alpha — see README for the full feature list.
