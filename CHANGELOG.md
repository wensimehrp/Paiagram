<!--typst-begin-exclude-->

# Paiagram Changelog

<!--typst-end-exclude-->

This is the changelog for Paiagram. Visit <https://paiagram.com> for the latest version and
documentation. This changelog includes changes to the following:

- the Paiagram application
- <https://paiagram.com> website
- Paiagram's documentation

## 0.2.0 (Nov. 28, 2026)

See [wensim's blog post](https://wensimehrp.github.io/posts/paiagram-1.html) for more
details on the changes to the core architecture.

Please note that there are many changes that are not covered in this changelog due to the scale of
this version.

### Added

- **Native & Web Multithreading:** Heavy calculations, spatial indexing, and data loading now run off
  the main thread on both native and WebAssembly builds, reducing UI freezes.
- **Project Saving & Recovery:** Added `.paia` file saving (`Save` / `Save As`), periodic autosave,
  and automatic emergency backups on crash or exit.
- Added **Route Timetable** and **Service Classes** tiles.
- **Extensions & Profiling:** Added initial JavaScript scripting/extension support and a built-in profiler.
- **New Website:** Redesigned <https://paiagram.com>.
  - Added [visitor metrics](https://stats.paiagram.com/share/O6Qv1L1GGWr5NUlG).
- **New Font:** Added `Paiagram-Timetable-Font` and used the font to display all times and some trip names.

### Changed

- **Core Architecture:**
  - Removed Bevy ECS (See the [blog post](https://wensimehrp.github.io/posts/paiagram-1.html) for details)
- **UI & Typography:**
  - Tabs are now **Tiles** (`Graph` reworked, `Diagram` renamed to `Marey`).
  - Updated `egui` UI framework to version `0.36.2`.
  - Improved command palette search responsiveness.

### Removed

- Removed LLT import and derived travel modes.
- Removed the antialiasing mode toggle.

## 0.1.3-alpha (May. 29, 2026)

### Added

- Auto dark mode switch that synchronizes with the system theme.
- Time display and cycle progress indicator on the bottom bar.
- Localization updates

### Changed

- Optimized Classes and Trips panels' layouts, including the removal of dropdowns.
- Updated `egui` and `eframe` to version `0.34.3`.
- Switched the documentation generation tool from Shiroa to Otter Docs.
- Reworked selected item state control.

### Fixed

- Diagram rendering bug where trips were getting cut off on day boundaries.

### Breaking

- Removed the Inspector tile.

## 0.1.2 (Apr. 23, 2026)

### Added

- Text tile.
- CommonMark rendering for text content in the Text tile.
- Station tile.
- Indicators when the time indicator is outside the viewport.

### Changed

- Diagram rendering now culls trips outside the viewport.
- Improved diagram line rendering quality/performance was with LOD and GPU-side optimizations.
- Diagram line antialiasing on all platforms.
  - Native always enables MSAA regardless of user preferences.
- Added trip travel duration display while extending a trip.
- Time drag input behavior improved (Adjusts by minutes by default).
- Timer moved to bottom and right panel removed.

### Fixed

- Saving issues that could prevent writing changes.
- Multiple OuDia import issues (including train/time handling).

### Removed

- Dropped WebGL support.

## 0.1.1 (Mar. 24, 2026)

I forgot what I changed, but it was probably a minor bug fix or improvement.

## 0.1.0 (Mar. 17, 2026)

Initial release.
