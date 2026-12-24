# PROBE, not for merge. usage: late.py <app>
# Whether the launcher of the change shows by itself, and what an ordinary start costs. slow.py did:
# 1. Starts Hako with nothing of it in memory, and samples its processes when the launcher's
#    page is not ready in time. 2. Has the page wait, with nothing to do or without a rest,
#    and says whether WebKit suspends it and whether it comes back.
import os
import platform
import plistlib
import random
import re
import statistics
import subprocess
import sys
import time

app = os.path.abspath(sys.argv[1])
home = os.path.expanduser("~")
log = f"{home}/Library/Logs/me.koki.hako/hako.log"
data = f"{home}/Library/Application Support/me.koki.hako"
found = os.path.abspath("found")
os.makedirs(found, exist_ok=True)
os.makedirs(data, exist_ok=True)
# As one that was started before, which shows no welcome.
open(f"{data}/hako.db", "a").close()
subprocess.run(["defaults", "write", "me.koki.hako", "askedToTakePictures", "-string", "true"], check=True)
with open(f"{app}/Contents/Info.plist", "rb") as info:
    binary = f"{app}/Contents/MacOS/{plistlib.load(info)['CFBundleExecutable']}"
webkit = f"{found}/webkit.log"
stream = subprocess.Popen(
    ["log", "stream", "--style", "compact", "--level", "debug", "--predicate",
     'subsystem == "com.apple.WebKit" AND (category == "ProcessSuspension" OR category == "Process")'],
    stdout=open(webkit, "w"), stderr=subprocess.DEVNULL)
time.sleep(3)
began_all = time.monotonic()
number = 0
everything = []
told = {}


def read(path):
    try:
        return open(path, encoding="utf-8", errors="replace").read()
    except FileNotFoundError:
        return ""


def first(pattern, text):
    match = re.search(pattern, text)
    return int(match[1]) if match else None


def of_the_page(pid):
    """When WebKit asked the page to get ready to be suspended, let it be, and took it back."""
    said = []
    for line in read(webkit).split("\n"):
        if pid is None or not re.search(rf"\bPID={pid}\b|WebContent\[{pid}\]", line):
            continue
        for what, name in [
            ("sendPrepareToSuspendIPC", "asked"), ("WebProcess::prepareToSuspend:", "answering"),
            ("prepareToSuspendTimeoutTimerFired", "20s-over"),
            ("Releasing near-suspended assertion", "SUSPENDED"),
            ("sendProcessDidResume", "resumed"), ("processDidResume", "resumed-in-page"),
        ]:
            if what in line:
                said.append((line.split(" ")[1], name))
    return said


results = {}


def launch(env, args=()):
    """Starts Hako with a record of its own."""
    if os.path.exists(log):
        os.remove(log)
    before = webkits()
    hako = subprocess.Popen([binary, *args], env=os.environ | env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return hako, before


def webkits():
    """The processes of WebKit there are now."""
    said = subprocess.run(["ps", "-axo", "pid=,comm="], capture_output=True, text=True).stdout
    return {int(line.split()[0]): line.rsplit(".", 1)[-1] for line in said.split("\n") if "com.apple.WebKit." in line}


def until(pattern, limit):
    began = time.monotonic()
    while time.monotonic() - began < limit:
        text = read(log)
        if re.search(pattern, text):
            return text
        time.sleep(0.1)
    return read(log)


def priority(pid):
    said = subprocess.run(["ps", "-o", "pri=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return said or "gone"


def start(label, env, limit, args=(), kill=None, after=None):
    global number
    number += 1
    hako, _ = launch(env, args)
    began = time.monotonic()
    seen = []
    while time.monotonic() - began < limit:
        text = read(log)
        if "PROBE the launcher shows" in text:
            break
        page = re.findall(r"launcher's page is in process (\d+)", text)
        if kill and page and time.monotonic() - began > kill:
            print(f"      kills {page[-1]}", flush=True)
            os.kill(int(page[-1]), 9)
            kill = None
        if page and len(seen) < 60:
            seen.append(priority(page[-1]))
        time.sleep(1)
    page = re.findall(r"launcher's page is in process (\d+)", read(log))
    later = []
    for _ in range(after or 0):
        time.sleep(1)
        later.append(priority(page[-1]))
    time.sleep(0.5)
    hako.terminate()
    hako.wait()
    time.sleep(1.5)
    text = read(log)
    if not page:
        print(text, flush=True)
        sys.exit("this is not the app of the probe")
    ready = first(r"launcher's page is ready, (\d+) ms", text)
    drawn = first(r"launcher's page has drawn, (\d+) ms", text)
    shows = re.search(r"PROBE the launcher shows: (.*)", text)
    let_go = len(re.findall(r"no longer kept running", text))
    said = " ".join(f"{when} {what}" for when, what in of_the_page(int(page[-1]))) or "WebKit said nothing"
    print(f"{number:03} {label}: ready {ready}, drawn {drawn}, shows {shows and shows[1]}, let go {let_go} times | "
          f"priority {' '.join(seen)} | after it {' '.join(later)} | {said}", flush=True)
    for line in text.split("\n"):
        if re.search(r"page is ready|page has drawn|did not draw|not ready|stopped waiting|PROBE|shows once|kept running|ERROR", line):
            print("      " + re.sub(r"\[INFO\]\[\w+(::\w+)*\] ", "", line)[12:], flush=True)
    results.setdefault(label, []).append((ready, drawn, shows and shows[1], let_go))


print(f"macOS {platform.mac_ver()[0]}, {os.cpu_count()} cores", flush=True)
start("first", {}, 60)


def busy(times, *args):
    those = [subprocess.Popen(["yes"], stdout=subprocess.DEVNULL) for _ in range(times * os.cpu_count())]
    try:
        start(*args)
    finally:
        for one in those:
            one.kill()


random.seed(275)
MAIN = {"HAKO_PROBE_THROTTLE": "main"}
IDLE = {"HAKO_PROBE_WAIT": "idle 10000"}
BUSY = {"HAKO_PROBE_WAIT": "busy 25000"}
for _ in range(10):
    for way in random.sample(["main", "pr"], 2):
        start(f"ordinary {way}", MAIN if way == "main" else {}, 20)
late = {"HAKO_PROBE_ICONS": "6000"}
for _ in range(3):
    busy(3, "very busy Mac, late icons pr", late, 25)
busy(3, "very busy Mac, late icons main", late | MAIN, 25)
for _ in range(3):
    start("idle 10 s pr", IDLE, 30)
    start("busy page 25 s pr", BUSY, 45)
start("idle 10 s main", IDLE | MAIN, 25)
start("busy page 25 s main", BUSY | MAIN, 45)
for _ in range(3):
    start("--login, idle 10 s pr", IDLE, 30, ("--login",))
# What is left once the page is let go: as main, seconds after it drew out of sight.
for way in ["pr", "main", "pr", "main"]:
    start(f"--login, then 25 s {way}", MAIN if way == "main" else {}, 20, ("--login",), None, 25)
for _ in range(3):
    start("--login, asked to show at 4 s, idle 10 s pr", IDLE | {"HAKO_PROBE_ASK": "show 4"}, 30, ("--login",))
    start("asked to hide at 4 s, idle 10 s pr", IDLE | {"HAKO_PROBE_ASK": "hide 4"}, 30)
for _ in range(2):
    start("page killed at 5 s, idle 10 s pr", IDLE, 40, (), 5)
for label, starts in results.items():
    waits = [one[1] - one[0] for one in starts if one[0] and one[1]]
    print(f"RESULT {platform.mac_ver()[0]} {label}: ready {[one[0] for one in starts]}, ready to drawn {waits}, "
          f"shows {[one[2] for one in starts]}, let go {[one[3] for one in starts]}, medians "
          f"{statistics.median([one[0] for one in starts if one[0]] or [0])} {statistics.median(waits or [0])}", flush=True)
stream.terminate()
print(f"took {(time.monotonic() - began_all) / 60:.1f} minutes", flush=True)
