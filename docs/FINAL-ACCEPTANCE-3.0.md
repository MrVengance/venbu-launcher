# Venbu 3.0 acceptance — development candidate 2.9.20

This checklist deliberately records **pending** runtime evidence. A green build is not gameplay certification. Do not publish 3.0 or claim comparative FPS gains solely from CI.

| Area | Acceptance procedure | State |
|---|---|---|
| GUI | Windows 10/11, 100/125/150% DPI, 1280×720 and 2560×1440; navigate every page; check translations and reduced motion | Pending physical/VM test |
| Authentication | Approved own OAuth registration; legitimate entitled account; verify cancellation, expiry and re-login | Pending approval and test |
| Launch | Vanilla 1.8.9, 1.16.5, 1.20.1, 1.21.4; Fabric on six mapped Core versions; selected compatible Quilt/Forge/NeoForge setups | Pending real launches |
| Profiles | Export/import exact Modrinth versions, options, keybinds, custom theme; verify original files and secret exclusion | Pending end-to-end |
| Modpacks | .mrpack with allowed overrides; reject path traversal, conflicts, unsupported entries, wrong versions; test actual loader | Pending end-to-end |
| Resource/shader packs | Import valid ZIP; confirm in game, reject invalid/duplicate archives | Pending |
| Imports | Copy representative launcher instance; inspect mod activation, resource packs, worlds, settings, server list and original files | Pending |
| Recovery | Real upgrade and rollback between two verified builds, ensure no loss of world/settings/account data | Pending |
| Installer | Clean install, upgrade, shortcuts, uninstall; unsigned publisher warning recorded | CI plus manual test required |
| Dependencies | Inspect CI cargo-audit report for exact resolved lockfile; review Gradle advisories, licenses and package provenance separately | Pending audit result and manual review |
| Performance | Follow benchmark protocol below; report both improvements and regressions | Pending measurements |

## Controlled FPS benchmark
Suggested initial machine: Windows 11, Core i7-14700K, RTX 4070, 32 GB RAM, 2560×1440.
Use stable hardware settings. Keep the same game version, Java version, JVM heap, driver, world/route, graphics settings, resolution, refresh rate and mod set. Compare the same baseline with Core features off/on; separately compare whole launcher configurations only if their differences are disclosed. Warm up each condition for at least 2 minutes. Run at least three 120-second measurements per condition with alternating order. Record average FPS, p95 frametime, 1% low, stutter count, maximum heap and startup time. Use median across runs. Do not present low sample sizes as definitive. Do not alter live server gameplay or rules for the test. Save raw non-sensitive metrics locally and record exact candidate commit.

## Remaining source-review scope
Authentication and credential lifecycle, runtime downloads and trust boundaries, filesystem race resistance, archive bounds, all import paths, error recovery, native FFI, dependency advisories, installer signing. The prior targeted review is documented in AUDIT-2.9.16.md. This is not a completed full audit.

## Candidate 3.0 changelog draft
- Adaptive Core: measured CPU/GPU bottleneck guidance, frame stability and memory-aware launch scheduling.
- Launcher: themes, optional animation reduction, simplified overview, four settings pages and a single diagnostics/backup page.
- Mods: compatibility diagnostics, local .mrpack import with selected overrides, resource and shader library.
- Reliability: diagnostic improvements, retained rollback copy validation, installer lifecycle checks.
- Website: bilingual project information, public release separation and structured metadata.
- Limitations: Modrinth and CurseForge browsing removed from the candidate GUI; no Venbu Cloud; supported modpack subset only; runtime and FPS claims remain unverified.

Do not remove the pending labels without actual evidence.

## Consolidated candidate 2.9.20
The GUI cleanup and final stabilization are included in one candidate. Fixes address the Rust import borrow error from 2.9.19, bounded RAM/worker planning, root-only conflict reporting, invalid frame samples and exact installed EXE/Core checks. The advisory report is independent of candidate packaging; a green package is not proof of an advisory-free build. Manual runtime, compatibility, account authorization, graphics benchmarks, installer signing and full security review remain release gates. Do not mark the 3.0 candidate ready solely from these source edits.

## GUI cleanup follow-up
Removed unreachable browser, chart and rollback UI handlers and duplicated dashboard activity polling; core safety and backend tests are retained. The merge preview and action share an ordered, deduplicated source selection. Legacy profiles cannot silently restore removed manual graphics/GC/target options. Ordinary mod changes check that the game is stopped. These changes require the new candidate CI run and physical Windows testing; the previous successful substeps do not certify the new commit.

## Final candidate follow-up
The retained instance/import/packs/theme controls received more translations; dynamic diagnostics may still be untranslated. Asset progress notifications are rate-limited to reduce queue pressure. File repair and backup now check the active game process, merge preview/actions enforce the 64-source bound, and the installer verifies each installed Core JAR against the staged package. Update readiness rejects invalid receipt directories and checks child exit before accepting readiness. These are targeted improvements, not a full source or runtime certification. The release checklist still requires actual benchmark data, OAuth approval, exact-commit audit results and real Windows gameplay testing.

## First Launch Helper
New installations have a three-step guide: Microsoft sign-in, fresh/import choice, and a short branch-specific tutorial. It reuses the normal authentication worker and routes to the existing pages; the wizard never initiates a game download or import by itself. Offline UI tests cover localization of the initial popup, routing, expired sessions and the persistent completion flag. Physical testing with legitimate Microsoft authorization is still required, including cancellation, expired session, first install and first import.

## RustSec remediation (4 December 2026)
Run 47319428605 reported six ZIP advisories against zip 2.6.1 and two quick-xml advisories against 0.30.0. ZIP is pinned to 9.9.0 (all six report fixes require 9.0.0 or 9.0.5). The XML package is reached via accesskit_unix/AT-SPI/zbus-lockstep, not the Windows accessibility backend. CI retains full Cargo metadata, the full original advisory report and the target-filtered Windows x64 graph; the gate permits only the two identified XML advisories when that exact package is proven unreachable from the Windows root. All other vulnerabilities, unexpected audit exits and incomplete evidence block publication. Informational warnings remain for review; the old XML dependency has not been upgraded and non-Windows builds are not certified. No Windows build or audit result is assumed before the new run.

## Startup regression hotfix
Core 1.5.3 isolates registered Mixin classes in `pl.venbu.core.mixin`, leaving ordinary classes and a public HUD bridge outside the Mixin package. Safe retry passes an explicit flag disabling all Core mixins. The six mapped JAR checks and launcher self-test verify the namespace and expected classes. This directly addresses IllegalClassLoadError during client initialization; actual gameplay verification remains necessary.

## Final Polish 2.9.23 — scope and outstanding evidence
Targeted improvements: root exception classification, original and retry diagnostics, no FPS-pack mutation in manual safe mode, definitive numeric Fabric ranges, update asset state/identity, exact import duplicate comparison, reduced background scan frequency, multi-term search, final asset progress, responsive overview and additional translations. Core 1.5.5 resets timing on clock discontinuity and checks the isolated Mixin namespace. HUD stays removed. Windows installer must match all six staged Core JARs after reinstall. Packaging now depends on Windows advisory gate and a real local Fabric Loom 1.21.4 development-client smoke on Linux/Xvfb/Mesa; the test opens the manager normally and checks it is absent in safe mode, records exact commit/run/attempt, and blocks packaging on failure. This does not certify the packaged launcher with a Windows GPU, actual Microsoft authentication or third-party modpacks. For measured comparisons use packaging/Compare-FPS.py with three distinct logs per condition and at least 60 seconds of measured gameplay per log, same hardware/settings/mods/world/route, and no fabricated results. Lower p95 and stutters are better; low metrics are means of retained windows. Keep production 3.0 gated on physical Windows startup, controlled FPS benchmarks, compatibility, remaining audit scope and signing; no full localization or SEO ranking guarantee.

## Consolidated 2.9.24 candidate
2.9.23 did not pass: 201 Rust tests passed, one historical release fixture lacked the uploaded asset state; the 1.21.4 client reached resource initialization but the test did not open the manager. Do not equate this with a demonstrated gameplay crash. The new candidate fixes the fixture, starts an X11 window manager, holds right Shift and emits a diagnostic event only in smoke mode. The six target versions must each pass normal and safe mode and the manager check, with exact commit/run/attempt evidence. Rust CI uses the exact previous run lockfile verified by SHA-256, with only the root version changed. This still depends on retention of the pinned artifact and is not bit-for-bit reproducibility. The automatic ordinary mod cycle captures exact backup receipts, attempts reverse-order rollback on a failed launch or update and preserves files on conflict. Last clean context is advisory, not a validated full snapshot. Real FPS threshold testing is available via Compare-FPS.py --gate 5, requires controlled measured logs, and is not silently satisfied by synthetic data. Full beta-channel installation, storage cleanup, comprehensive import verification and production hardware tests remain open.

## 3.0 development evidence — 6 December 2026
Candidate commit `46dde547a65a6afe2bdda9dca2941258349d19cb` passed all 16 jobs in [run 47666112131](https://github.com/MrVengance/venbu-launcher/actions/runs/47666112131), including six normal/safe development-client smoke tests, dependency gate and packaging. This supersedes historical statements about the removed Modrinth GUI: it is now restored in the development branch, with a repair preview and performance measurement panel. Earlier pending notes are historical. The owner previously reported API approval; production authentication still needs a legitimate end-to-end account test, and no credentials should be shared. See [tester guide](TESTER-GUIDE-3.0.md). No physical benchmark, complete security review or signing result has been supplied.
