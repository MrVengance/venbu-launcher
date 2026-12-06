# Privacy information for development builds
Venbu is an independent desktop launcher. This notice describes its current first-party code, not the behavior of third-party games or mods.

## Local data
Settings, selected instance paths, game files, logs, backups and optional benchmark CSVs are stored on the device, normally under %LOCALAPPDATA%/Venbu and selected instance directories. Microsoft/Minecraft credentials are kept in process memory, not in settings. If the user opts in to remembering an account, the Minecraft access token and Microsoft refresh token are stored locally in sessions.dpapi using Windows DPAPI for the current Windows user. Sign-in uses the official system browser with authorization code and PKCE; Venbu never receives a password. Remembered sessions may be renewed by Microsoft/Xbox/Minecraft requests; disabling remembering or signing out removes the relevant stored credential. Signing in sends the necessary authentication data to Microsoft, Xbox Live and Minecraft Services; the game process receives its Minecraft session parameters. Game logs and configuration backups may contain personal data. Do not share them without review. Signing out clears Venbu's current local session; it does not revoke a Microsoft session.

## Network
Version manifests, game assets, runtimes, loader metadata and optional mods are fetched from the relevant official services (Mojang/Microsoft, Eclipse Adoptium, Fabric, Quilt, Forge, NeoForge, Modrinth and their distribution/CDN endpoints). GitHub is used for optional release checks and downloads. These services receive ordinary connection/request information, including IP addresses. Their own privacy terms apply. Venbu has no first-party analytics upload or advertising integration. Benchmark export and log inspection are local.

## Control
Use the account sign-out button, disable update checks, and delete or retain your local backups as desired. Close the game before moving its files. Uninstalling the standalone installer intentionally preserves game data. For packaged installs, Windows may manage app data differently. Privacy inquiries and security reports should not include account credentials or raw logs; use the repository's contact route.

This development notice must be reviewed against the final distribution and data flows before Store submission.

When the user explicitly requests the FPS pack, Venbu sends SHA-1 hashes of active local mod JARs to Modrinth to identify known releases and dependencies. No filenames or JAR contents are included in this lookup.
