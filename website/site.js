// Validate the current public Windows release; the static GitHub link is the safe fallback.
function publicInstaller(release) {
  if (!release || release.draft !== false || release.prerelease !== false ||
      !/^v(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/.test(release.tag_name || "") ||
      !Array.isArray(release.assets)) return null;
  const version = release.tag_name.slice(1);
  const name = "Venbu-Setup-" + version + "-x64.exe";
  const url = "https://github.com/MrVengance/venbu-launcher/releases/download/" + release.tag_name + "/" + name;
  const files = release.assets.filter(a => a && a.name === name);
  if (files.length !== 1) return null;
  const a = files[0];
  if (a.state !== "uploaded" || a.browser_download_url !== url ||
      !/^sha256:[a-f0-9]{64}$/i.test(a.digest || "") ||
      !Number.isSafeInteger(a.size) || a.size <= 0) return null;
  const checksumName = name + ".sha256";
  const checksums = release.assets.filter(x => x && x.name === checksumName);
  const checksumUrl = url + ".sha256";
  const checksum = checksums.length === 1 && checksums[0].state === "uploaded" &&
    checksums[0].browser_download_url === checksumUrl &&
    Number.isSafeInteger(checksums[0].size) && checksums[0].size > 0 && checksums[0].size <= 4096 ? checksumUrl : null;
  return {version, url, bytes:a.size, checksum, notes:"https://github.com/MrVengance/venbu-launcher/releases/tag/" + release.tag_name};
}
if (typeof module !== "undefined" && module.exports) module.exports = {publicInstaller};
if (typeof document !== "undefined") (async () => {
  try {
    const response = await fetch("https://api.github.com/repos/MrVengance/venbu-launcher/releases/latest", {
      headers:{Accept:"application/vnd.github+json"}, signal:AbortSignal.timeout(6000)
    });
    if (!response.ok) return;
    const installer = publicInstaller(await response.json());
    if (!installer) return;
    const pl = document.documentElement.lang === "pl";
    const label = document.getElementById("release-label");
    if (label) label.textContent = (pl ? "Publiczne wydanie " : "Public release ") + installer.version + " · " + (installer.bytes/1048576).toFixed(1) + " MiB";
    document.querySelectorAll(".download").forEach(a => a.href = installer.url);
    const notes = document.getElementById("release-notes");
    if (notes) notes.href = installer.notes;
    const checksum = document.getElementById("release-checksum");
    if (checksum && installer.checksum) { checksum.href = installer.checksum; checksum.hidden = false; }
  } catch { /* Static links remain functional. */ }
})();
