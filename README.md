# Venbu Launcher

<img src="branding/venbu-icon.png" width="96" alt="Venbu gold V logo">
Independent, free Windows x64 launcher for Minecraft: Java Edition with a Rust/egui frontend and optional Fabric optimization Core.

**Development branch 3.0 — not a published stable release.** The current stable release is available through GitHub Releases. This branch contains the new Modrinth catalog, repair preview, and local performance dashboard. Not an official Minecraft product, not approved by or associated with Mojang or Microsoft. A legitimate Minecraft Java entitlement and the official Microsoft account authentication flow are required. No game binaries or account bypasses are distributed.

- [Official project website](https://mrvengance.github.io/venbu-launcher/)
- [Public releases](https://github.com/MrVengance/venbu-launcher/releases)
- [Build and feature documentation](Venbu-Rust-0.13/Venbu-Rust-0.13/README.md)
- [User guide](docs/USER-GUIDE.md)
- [Privacy information](PRIVACY.md)
- [Security reporting](SECURITY.md)
- [Release checklist](docs/RELEASE-CHECKLIST.md)
- [CI builds](https://github.com/MrVengance/venbu-launcher/actions)
- [3.0 tester guide](docs/TESTER-GUIDE-3.0.md)
- [3.0 acceptance gates](docs/FINAL-ACCEPTANCE-3.0.md)

Core currently has compile-tested targets 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4. Other game versions may launch without Core, but have not been comprehensively tested. No measured FPS advantage is claimed.

For the Store path, see [Store submission](docs/STORE-SUBMISSION.md). Candidate CI emits an exact-commit manifest with artifact SHA-256 values, an installer and a test-identity MSIX. No release is automatically published.

### Windows download
The intended primary public release asset is **Venbu-Setup-<version>-x64.exe** (one self-contained installer; no extraction required). The optional desktop shortcut and Start menu shortcut use the same embedded gold V icon. A separate verified ZIP remains available for portable use and the updater. The CI artifact download itself is a ZIP because GitHub Actions wraps artifacts. The owner can run `packaging/Stage-Release.ps1 -RunId <successful-run-id> -Version 3.0.0 -SourceSha <exact-commit> -SourceBranch develop/3.0` with authenticated GitHub CLI to create an unpublished RC draft containing the direct EXE asset and update ZIP. This script validates the candidate manifest and file hashes; it never publishes a release. Sign/rebuild and verify final release evidence before public distribution.

The Windows icon is a square crop of the approved gold V artwork, stored as a 128×128 indexed PNG and resampled into seven ICO sizes. The previous SVG is an obsolete concept, not used by the app. The build script exports the exact same ICO bytes embedded into the executable to an explicit CI staging path; CI checks all seven image entries.

## 1.0.1 candidate
Imported mods are now listed with recognized loader and file activation state, including common disabled suffixes. The user can explicitly re-enable compatible files, and attach the imported folder to the detected loader. FPS pack installation merges new files into existing mods, using Modrinth hash identification and metadata checks, without overwriting existing files or re-enabling intentionally disabled mods. Compatibility checks cannot guarantee arbitrary third-party modpacks run together.

## 1.0.2 candidate – wider launcher
Original Venbu black/gold desktop layout with a 1160×740 initial window, side navigation, dedicated play, mods, settings, tools and update pages, compact status with expandable details, and an asynchronously refreshed searchable mod library with ON/OFF controls. Existing data, login and launch flows are retained. The visual design is an independent Venbu interpretation, not a copy of another launcher's assets.

## 1.0.3 candidate
Explicit selected game directory persists across loader/version changes. Previously imported folders can be selected without re-import. Mods tab directly shows the full library, with actual scan errors and pack installation failure reasons. Regression tests exercise import, selection persistence and non-destructive FPS file merge.

## 1.0.4 candidate
Recover imported version-specific mod folders such as `mods/1.21.4 sodium`. In a Venbu-owned imported instance, a uniquely matching version folder is copied into active `mods` without overwriting existing files; original nested sets are archived outside `mods`. Ambiguous sets require selection. Source launcher data remains untouched. Regression tests cover the reported layout, disabled files and existing FPS files.

## 1.9.2 candidate
The Mods library recursively lists JAR and disabled JAR files in every nested directory under `mods` (bounded to 40 directory levels, 150,000 entries and 10,000 mods; symbolic links and junctions are skipped). The UI distinguishes the active root from nested stored sets, displays relative paths and offers a subfolder filter. Scanning is read-only. Activating a compatible set remains separate so different game versions are not mixed. FPS merging and runtime checks still use active files.

Core 0.3.1 uses bounded partial selection for exact retained-sample p95 and sorts only the slow tail for detailed metrics; adaptive overrides respect manual edits until recovery. Real-world FPS gains are not established by CI.

Core 0.8.0 adds feedback-based rollback, compatibility-aware adaptive chunk settings and a local Performance Center with current/previous session FPS and p95 charts. No controlled performance results yet; deeper renderer and input work remains deferred.

Core 0.9.0: independent adaptive module evaluation, bounded async telemetry, compatibility exclusions, configurable modules and manual safe mode. Existing game file integrity checks are retained. The candidate does not include a replacement chunk scheduler or renderer.

Core 0.9.1 includes an experimental singleplayer upload budget, learned trial ordering and one early-start safe-mode retry. These features do not replace the renderer or the client task scheduler.

### 1.9.2 candidate
The MODY workspace uses responsive paginated mod cards instead of nested page scrolling. Imports copy complete regular game data including resource packs, shader packs, settings, mod configuration, nested mods and custom game data. Runtime assets and libraries are recreated, credentials and executable helpers excluded. Imported graphics settings are not automatically overwritten. Core 0.9.2 reacts to persistent stutters, verifies two full measurement windows after settling and rolls back ineffective modules; FPS pack additionally considers BadOptimizations and MoreCulling only when compatible and conflict-free.

### 1.9.3 candidate
The MODY workspace opens the selected Minecraft version directly. Back navigates to version folder cards; selecting a folder replaces the content instead of expanding a list. A persistent top navigation bar is shared across tabs. Version grouping uses local metadata and directory names, with an explicit unknown-version group. Browsing another version does not switch the active game version or enable its mods.

### 2.0.0 release candidate / Core 1.0.0
Frame timing quantile selection avoids sorting the slow tail; chunk upload admission control uses bounded catch-up rather than periodic unlimited drains; adaptive trials restart when pressure changes. Asset validation reuses worker buffers and checks metadata size while preserving SHA-1 validation. Known active mod conflicts are checked before bulk library/asset downloads. Version folder grouping is reused across search and filters. Session FPS uses measured frame counts and duration when available. This is a candidate, not an approved public release; see docs/RELEASE-CHECKLIST.md.

### 2.0.1
English by default; change language in Settings. Microsoft sign-in automatically opens the browser and displays the device code, copy/reopen/cancel controls. Microsoft still requires entering the device code. Technical diagnostics may not be localized.

### 2.1.0 candidate
Browse Modrinth from the active mod version, install dependencies and update identified projects with backups. Settings offers per-version instances, optional DPAPI account storage and interface scale. Tools include dependency diagnostics and portable settings export. Core 1.1.0 measures client-thread CPU time where supported; it does not measure GPU load. Asset validation displays completed counts. Public release remains gated on runtime tests and official authentication approval.

### 2.4.0 candidate / Core 1.2.0
Preflight, bounded transfer retry, atomic replacement, optional GC recommendation and sampled GPU command timing, advisory game monitoring, safe partial-download cleanup and privacy-safe support export. Native release validation still required.

## 3.1 consolidated development
All planned performance, reliability, GUI, sync and ecosystem changes are collected in one development branch and one intended 3.1 release. See [3.1 development scope](docs/3.1-DEVELOPMENT.md). Public 3.0.1 is unchanged.
