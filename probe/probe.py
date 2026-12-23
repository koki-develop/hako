"""Installs well-known apps one by one, opens each for a while and lists what is new in the home folder."""
import json, os, plistlib, subprocess, sys, time

HOME = os.path.expanduser("~")
LIB = HOME + "/Library"
APPS = """slack discord visual-studio-code google-chrome firefox obsidian notion figma spotify raycast
iterm2 rectangle zed cursor 1password vlc postman telegram signal linear-linear chatgpt claude microsoft-edge
ghostty warp zoom""".split()


def sh(args, limit=60):
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=limit)
        return r.returncode, (r.stdout + r.stderr).strip()
    except subprocess.TimeoutExpired:
        return -1, "timeout"


def names(folder):
    try:
        return {folder + "/" + n for n in os.listdir(folder)}
    except OSError:
        return set()


def snapshot():
    """The children of every folder an app may write to, and the grandchildren where companies share a folder."""
    found = set()
    for folder in names(LIB):
        if os.path.isdir(folder):
            children = names(folder)
            found |= children
            if os.path.basename(folder) in ("Application Support", "Caches", "Logs", "Preferences"):
                for child in children:
                    found |= names(child)
    found |= {p for p in names(HOME) if os.path.basename(p).startswith(".")}
    for folder in (".config", ".cache", ".local/share", "Documents", "Downloads"):
        found |= names(HOME + "/" + folder)
    for folder in ("Application Support", "LaunchAgents", "LaunchDaemons", "PrivilegedHelperTools", "Preferences", "Logs"):
        found |= names("/Library/" + folder)
    return found


def size(path):
    code, out = sh(["du", "-skx", path], 15)
    try:
        return int(out.split("\n")[-1].split()[0])
    except (ValueError, IndexError):
        return None


start = time.time()
report = []
for token in APPS:
    if time.time() - start > 38 * 60:
        print("out of time before", token)
        break
    before_install = snapshot()
    code, out = sh(["brew", "install", "--cask", "--quiet", token], 240)
    code2, info = sh(["brew", "info", "--cask", "--json=v2", token])
    try:
        cask = json.loads(info[info.index("{"):])["casks"][0]
        apps = [a if isinstance(a, str) else a.get("target", "") for x in cask["artifacts"] for a in x.get("app", [])]
    except (ValueError, KeyError, IndexError):
        apps = []
    paths = [p for a in apps for p in ("/Applications/" + os.path.basename(a),) if os.path.isdir(p)]
    if token == "zoom" and not paths:
        paths = [p for p in ("/Applications/zoom.us.app",) if os.path.isdir(p)]
    if not paths:
        print(f"## {token}: not installed ({code}) {out[-200:]}", flush=True)
        continue
    app = paths[0]
    with open(app + "/Contents/Info.plist", "rb") as f:
        info = plistlib.load(f)
    before = snapshot()
    opened = sh(["open", "-g", app])
    time.sleep(35)
    ended = sh(["osascript", "-l", "JavaScript", "probe/quit.jxa", app], 30)
    time.sleep(4)
    after = snapshot()
    new = sorted(after - before)
    # Only the topmost new path of each, and what the install itself added.
    new = [p for p in new if os.path.dirname(p) not in after - before]
    row = {
        "token": token, "app": app, "id": info.get("CFBundleIdentifier"), "bundle_name": info.get("CFBundleName"),
        "version": info.get("CFBundleShortVersionString"), "opened": opened[0], "ended": ended[1],
        "installed": [p.replace(HOME, "~") for p in sorted(before - before_install)][:20],
        "new": [[p.replace(HOME, "~"), size(p), os.path.islink(p)] for p in new],
    }
    report.append(row)
    print("ROW " + json.dumps(row, ensure_ascii=False), flush=True)
sh(["screencapture", "-x", "end.png"])
