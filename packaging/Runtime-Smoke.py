"""Run a real local Fabric development client under a CI-only X11 display.
No personal accounts, server connections, production OAuth, FPS assertions or
Windows hardware claims. The normal case opens the in-game mod library;
the safe case verifies it is not injected. A failed/incomplete run blocks packaging.
"""
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "Venbu-Rust-0.13/Venbu-Rust-0.13/core"
MC = os.environ.get("VENBU_SMOKE_MC", "1.21.4")
YARN = os.environ.get("VENBU_SMOKE_YARN", "1.21.4+build.8")
EVIDENCE = ROOT / "runtime-smoke-evidence" / MC
FATAL = re.compile(r"IllegalClassLoadError|Mixin transformation of .* failed|Mixin apply for mod venbu_core failed|---- Minecraft Crash Report ----|Uncaught exception in thread \"(?:main|Render thread)\"|Exception in thread \"(?:main|Render thread)\"", re.I)
MARKER = "VENBU_SMOKE_MANAGER_OPENED"

def fatal(text):
    return bool(FATAL.search(text))

def ready(text):
    return ("Reloading ResourceManager" in text and
            re.search(r"Created: .*atlas", text, re.I) is not None)

def read_tail(path):
    if not path.exists():
        return ""
    with path.open("rb") as f:
        f.seek(max(0, path.stat().st_size - 4 * 1024 * 1024))
        return f.read().decode("utf-8", errors="replace")

def visible_window():
    r = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", r"^(Minecraft|Venbu Launcher \| Minecraft)"],
                       capture_output=True, text=True, timeout=5)
    return r.stdout.splitlines()[0].strip() if r.returncode == 0 and r.stdout.strip() else None

def press_shift(window):
    subprocess.run(["xdotool", "windowactivate", "--sync", window], check=True, timeout=10)
    subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True, timeout=10)
    time.sleep(2)
    subprocess.run(["xdotool", "keydown", "Shift_R"], check=True, timeout=5)
    time.sleep(0.5)
    subprocess.run(["xdotool", "keyup", "Shift_R"], check=True, timeout=5)

def stop(process):
    # Only the process group created for this isolated CI test.
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        process.wait(timeout=15)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=10)

def log_path(safe, attempt=1, offline=False):
    label = "safe" if safe else "normal"
    suffix = "-offline" if offline else ("" if attempt == 1 else f"-attempt-{attempt}")
    return EVIDENCE / (label + suffix + ".log")

def run_case(safe, attempt=1, offline=False):
    label = "safe" if safe else "normal"
    path = log_path(safe, attempt, offline)
    env = os.environ.copy()
    env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    env["ALSOFT_DRIVERS"] = "null"
    env["JAVA_TOOL_OPTIONS"] = " ".join([
        "-Dvenbu.runtimeSmoke=true", "-Dvenbu.safeMode=" + str(safe).lower(),
        "-Dvenbu.launcher=true", "-Dvenbu.gameVersion=" + MC,
        "-Dvenbu.metrics=" + str(not safe).lower(),
        "-Dvenbu.adaptive=" + str(not safe).lower(), "-Dvenbu.modules=15",
        "-Dvenbu.smartChunks=true", "-Dvenbu.experimentalHudCache=true",
    ])
    run_dir = CORE / "run"
    run_dir.mkdir(exist_ok=True)
    options = run_dir / "options.txt"
    existing = options.read_text(encoding="utf-8").splitlines() if options.exists() else []
    existing = [line for line in existing if not line.startswith("onboardAccessibility:")]
    options.write_text("\n".join(existing + ["onboardAccessibility:false"]) + "\n", encoding="utf-8")
    with path.open("wb") as out:
        proc = subprocess.Popen(
            ["gradle", "-p", str(CORE), "--no-daemon", "--console=plain", "--max-workers=2", *(["--offline"] if offline else []), "-Pmc="+MC, "-Pyarn="+YARN, "-PjavaMajor=21", "runClient"],
            env=env, stdout=out, stderr=subprocess.STDOUT, start_new_session=True,
        )
        try:
            deadline = time.monotonic() + 600
            ready_since = None
            window = None
            while time.monotonic() < deadline:
                log = read_tail(path)
                if proc.poll() is not None or fatal(log):
                    raise RuntimeError(label + ": client crashed or exited; see log")
                window = visible_window()
                if window and ready(log):
                    if ready_since is None:
                        ready_since = time.monotonic()
                    if time.monotonic() - ready_since >= 15:
                        break
                else:
                    ready_since = None
                time.sleep(2)
            else:
                raise RuntimeError(label + ": title-window/resource readiness timed out")
            title = subprocess.check_output(["xdotool", "getwindowname", window], text=True, timeout=5).strip()
            if not safe and not title.startswith("Venbu Launcher | Minecraft"):
                raise RuntimeError("Venbu window branding missing: " + title)
            if safe:
                press_shift(window)
                for _ in range(10):
                    time.sleep(1)
                    log = read_tail(path)
                    if proc.poll() is not None or fatal(log) or MARKER in log or not visible_window():
                        raise RuntimeError("Safe mode did not remain healthy with the manager disabled")
            else:
                for _ in range(5):
                    press_shift(window)
                    for _ in range(5):
                        time.sleep(1)
                        log = read_tail(path)
                        if proc.poll() is not None or fatal(log):
                            raise RuntimeError("Core manager crashed")
                        if MARKER in log:
                            break
                    if MARKER in log:
                        break
                else:
                    raise RuntimeError("Mod Manager screen was not opened; inspect SHIFT_EVENT focus and logs")
                for _ in range(10):
                    time.sleep(1)
                    if proc.poll() is not None or fatal(read_tail(path)) or not visible_window():
                        raise RuntimeError("Client became unhealthy after opening the manager")
        except Exception:
            print(f"--- {label} client log (tail) ---", file=sys.stderr, flush=True)
            print(read_tail(path)[-24000:], file=sys.stderr, flush=True)
            raise
        finally:
            stop(proc)

def dependency_failure(log):
    return ("BUILD FAILED" in log and not ready(log) and not fatal(log) and
            any(marker in log for marker in (
                "Received status code 429",
                "Could not resolve all artifacts for configuration 'classpath'",
                "net.fabricmc.loom.util.download.DownloadException: Failed to download",
                "Failed download after 3 attempts",
            )))

def offline_cache_miss(log):
    return ("BUILD FAILED" in log and not ready(log) and not fatal(log) and
            ("available for offline mode" in log or
             "not available in offline mode" in log or
             "Cannot access" in log and "offline mode" in log or
             dependency_failure(log)))

def run_with_dependency_retry(safe):
    # Gradle caches come from the normal setup-gradle action. Try a complete
    # offline client first; a cache miss falls back to the original online
    # path. Actual client failures never count as a cache miss or a pass.
    try:
        run_case(safe, offline=True)
        return
    except RuntimeError:
        if not offline_cache_miss(read_tail(log_path(safe, offline=True))):
            raise
        print("Offline dependencies incomplete; switching to bounded online retry", flush=True)
    for attempt in range(1, 5):
        try:
            run_case(safe, attempt)
            return
        except RuntimeError:
            path = log_path(safe, attempt)
            if attempt == 4 or not dependency_failure(read_tail(path)):
                raise
            # Respect upstream rate limits; do not immediately repeat a burst.
            delay = (120, 240, 480)[attempt - 1]
            print(f"Dependency download failed; retry {attempt + 1}/4 in {delay}s", flush=True)
            time.sleep(delay)

class RecognitionTests(unittest.TestCase):
    def test_dependency_retry(self):
        self.assertTrue(dependency_failure("Could not resolve all artifacts for configuration 'classpath'\nBUILD FAILED"))
        self.assertTrue(dependency_failure("Received status code 429\nBUILD FAILED"))
        self.assertFalse(dependency_failure("IllegalClassLoadError\nReceived status code 429\nBUILD FAILED"))
        self.assertFalse(dependency_failure("BUILD FAILED"))
        self.assertFalse(dependency_failure("Received status code 429"))
    def test_offline_cache_miss(self):
        self.assertTrue(offline_cache_miss("No cached version available for offline mode\nBUILD FAILED"))
        self.assertTrue(offline_cache_miss("Could not resolve all artifacts for configuration 'classpath'\nBUILD FAILED"))
        self.assertFalse(offline_cache_miss("IllegalClassLoadError\nNo cached version available for offline mode\nBUILD FAILED"))
        self.assertFalse(offline_cache_miss("BUILD FAILED"))
        self.assertFalse(offline_cache_miss("Reloading ResourceManager\nCreated: blocks atlas\nNo cached version available for offline mode\nBUILD FAILED"))

    def test_crash_and_warning(self):
        self.assertTrue(fatal("Caused by: IllegalClassLoadError: ordinary class in mixin package"))
        self.assertFalse(fatal("WARN Error loading optional compatibility class"))
    def test_readiness(self):
        self.assertTrue(ready("Reloading ResourceManager: vanilla\nCreated: 1024x1024x0 minecraft:textures/atlas/blocks.png-atlas"))
        self.assertFalse(ready("Reloading ResourceManager: vanilla"))

if __name__ == "__main__":
    if "--self-test" in sys.argv:
        unittest.main(argv=[sys.argv[0]])
    else:
        EVIDENCE.mkdir(parents=True, exist_ok=True)
        result = EVIDENCE / "result.json"
        if result.exists():
            result.unlink()
        run_with_dependency_retry(False)
        run_with_dependency_retry(True)
        result.write_text(json.dumps({
            "schema": 1, "commit": os.environ["GITHUB_SHA"],
            "run_id": os.environ["GITHUB_RUN_ID"], "attempt": os.environ["GITHUB_RUN_ATTEMPT"],
            "normal": True, "safe": True, "manager": True,
            "mc": MC, "scope": "Fabric Loom Linux X11 software-rendered development client"
        }, indent=2), encoding="utf-8")
