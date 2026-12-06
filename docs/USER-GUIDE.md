# Venbu user guide — 2.9.20 development candidate

Download the standalone Windows x64 EXE installer from an approved GitHub Release. CI artifacts are ZIP-wrapped test candidates, not public stable releases. Verify the SHA-256 against the release record; it is not a publisher signature. Keep the Core JARs next to the executable if using a portable package.

## First launch
A one-time First Launch Helper opens on a new installation with no completed onboarding. Sign in using the normal Microsoft browser flow, choose whether to start fresh or import an existing setup, then follow the three short instructions. The final button takes you to the normal version selector or import screen; nothing is installed or copied until you explicitly start it. You can skip the tutorial without bypassing account requirements. The choice is saved locally when you finish or skip; existing completed setups are not prompted again.

## Play
The Overview contains the active Minecraft instance, quick actions and Play. Use Instances to choose or rename an imported folder or add an existing folder. Removing an entry does not delete the underlying game data. Versions & account lets you choose Minecraft, loader and performance profile. Sign in on Microsoft's official page in the system browser using a legitimate Minecraft Java entitlement. No manual device code is required. If you choose to remember the account, Venbu encrypts tokens with Windows DPAPI and attempts renewal automatically; revocation, expired consent or Microsoft policies may require signing in again. Older sessions without a refresh token require one new sign-in. Approval and authentication restrictions must not be bypassed.

## Import
Close the source game and launcher. Select the launcher or custom game folder, select the primary source, review the category scope and exclusions, and choose one of two actions:
- Import to Venbu: copies the selected instance.
- Import as one: merges the selected primary and other included sources into a single instance. Primary source wins conflicts; the source folders remain unchanged.
Use the conflict preview to inspect the relevant action before import. Supplement mode adds supported missing files without overwriting existing ones.
Local .mrpack import offers preview and installation of required compatible client JAR files plus supported top-level configuration and ZIP pack overrides. Unsupported entries, wrong game/loader and collisions are rejected. The loader version is reported but not installed automatically.

## Mods
The library displays the active version with search, ON/OFF controls, folder access and tools. Venbu Core and mandatory FPS components are managed automatically. Ordinary mods can be toggled while the game is stopped. Automatic compatible ordinary mod updates are optional in Mod tools; the updater preserves previous JARs and checks dependencies. The Modrinth and CurseForge browsers are not present in the candidate GUI. Imported server lists remain in Minecraft itself.

## Settings
General: language (eight languages), scale, session storage, version isolation and launcher behavior.
Performance: automatic RAM or manual allocation within hardware limits. Core remains automatic for supported Fabric targets, with universal JVM diagnostics on other compatible Java versions. The removed graphics auto-apply control defaults to off to avoid changing imported graphics unexpectedly; the automatic Core policy still works.
Customization: colors, custom home artwork, reduced motion, theme and portable launcher profile import/export. Profiles do not contain accounts, worlds, mods or local paths. Legacy manual graphics/GC/target preferences are no longer applied by imported profiles.
Resources: import local resource pack or shader ZIP without overwriting, list packs and open the relevant folder. Activate the packs in Minecraft. Settings save automatically.

## Tools and updates
Tools combines Smart Repair, last game log analysis, game-file verification, full local backup and backup folder access. The GUI no longer offers manual restore/rollback buttons. Keep important backups independently; do not overwrite existing worlds manually without a copy.
Standalone Venbu checks GitHub releases at startup. The Updates page lets you manually check and optionally prepare verified updates; restart requires consent. The updater validates files and uses startup acknowledgement and recovery logic. Store builds are serviced by Microsoft Store.

## Support and performance
Report launcher version, game version, loader and reproduction steps; do not send account tokens or unreviewed logs. Core collects bounded local window metrics for diagnostics; these are not continuous whole-session FPS measurements. Compare identical conditions using the controlled benchmark protocol. No performance gain or all-version runtime compatibility is claimed solely from CI.

See [release acceptance](FINAL-ACCEPTANCE-3.0.md) for pending real Windows, OAuth, launch, installer, security and performance evidence.
