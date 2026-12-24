# PROBE, not for merge. usage: slow.py <app>
# What each way to keep the page running costs. First the same as slow.py did:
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


def start(label, wait="", throttle="", samples=(), limit=60, poke=True, then=None):
    global number
    number += 1
    if os.path.exists(log):
        os.remove(log)
    hako = subprocess.Popen(
        [binary], env=os.environ | {"HAKO_PROBE_WAIT": wait if not wait.startswith("icons") else "", "HAKO_PROBE_THROTTLE": throttle,
                         "HAKO_PROBE_ICONS": wait.split(" ")[1] if wait.startswith("icons") else ""},
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    at = time.strftime("%H:%M:%S")
    began = time.monotonic()
    left = list(samples)
    poked = None
    text = ""
    while time.monotonic() - began < limit + (15 if poke else 0):
        text = read(log)
        if re.search(r"launcher's page (has drawn|did not draw within)", text):
            break
        spent = time.monotonic() - began
        if left and spent > left[0]:
            page = first(r"page is in process (\d+)", text)
            for who, pid in [("hako", hako.pid), ("page", page)]:
                if pid:
                    subprocess.run(["sudo", "sample", str(pid), "1", "-file", f"{found}/{number:03}-{label}-{left[0]}s-{who}.txt"],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            left.pop(0)
        if poke and poked is None and spent > limit:
            # As Option+Space does: the launcher is asked to show, and its page hears of the items.
            subprocess.run(["open", app])
            poked = spent
        time.sleep(0.1)
    time.sleep(1.5)
    text = read(log)
    page = first(r"page is in process (\d+)", text)
    ready = first(r"launcher's page is ready, (\d+) ms", text)
    drawn = first(r"launcher's page has drawn, (\d+) ms", text)
    slow = re.search(r"page is not ready .*", text)
    gave_up = first(r"waiting for its icons after (\d+) ms", text)
    extra = then(hako.pid, page) if then else ""
    hako.terminate()
    hako.wait()
    time.sleep(1.5)
    events = of_the_page(page)
    print(f"{number:03} {label} at {at}: ready {ready}, drawn {drawn}, page {page}"
          f"{', gave up on icons' if gave_up else ''}{f', asked to show at {poked * 1000:.0f}' if poked else ''}"
          f" | {' '.join(f'{when} {what}' for when, what in events) or 'WebKit said nothing'}"
          f"{' | ' + slow[0] if slow else ''}{' | ' + extra if extra else ''}"
          f"{' | ' + ' '.join(re.findall(r'PROBE (let the page go.*)', text))}", flush=True)
    told[number] = (ready, drawn, extra)
    with open(f"{found}/{number:03}-{label}.log", "w") as out:
        out.write(text)
    everything.append((number, label, page))
    if page is None:
        print(text, flush=True)
        sys.exit("this is not the app of the probe")
    return ready, page, poked


def summary(label, starts):
    times = [ready for ready, _, _ in starts if ready is not None]
    middle = f"{statistics.median(times):.0f}" if times else "none"
    print(f"RESULT {platform.mac_ver()[0]} {label}: {len(starts)} starts, ready {len(times)}, median {middle}, "
          f"longest {max(times, default=None)}, suspended {sum(any(what == "SUSPENDED" for _, what in of_the_page(page)) for _, page, _ in starts)}, "
          f"ready only after asked to show {sum(bool(p) and r is not None for r, _, p in starts)}", flush=True)



WAYS = ["", "throttle", "disabled", "hold"]


def spent(pid):
    """The seconds of CPU a process has used, and its memory in MB as Activity Monitor counts it."""
    cpu = subprocess.run(["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    seconds = 0.0
    for part in cpu.split(":"):
        seconds = seconds * 60 + float(part or 0)
    said = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True).stdout
    size = re.search(r"Footprint: ([0-9.]+) (KB|MB|GB)", said)
    return seconds, float(size[1]) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[size[2]] if size else -1


def rest(hako, page):
    time.sleep(10)
    before = [spent(pid) for pid in (hako, page)]
    time.sleep(60)
    after = [spent(pid) for pid in (hako, page)]
    return " ".join(
        f"{who}: {new[0] - old[0]:.2f} s of CPU in a minute, {new[1]:.1f} MB"
        for who, old, new in zip(["hako", "page"], before, after))


print(f"macOS {platform.mac_ver()[0]}", flush=True)
start("first")
random.seed(588)
found_by = {}
for kind, rounds in [("quick", 8), ("idle 10000", 2), ("busy 25000", 1), ("rest", 2)]:
    for _ in range(rounds):
        for way in random.sample(WAYS, len(WAYS)):
            wait = kind if " " in kind else ""
            start(f"{kind.replace(' ', '-')}-{way or 'as-now'}", wait, way, limit=35, then=rest if kind == "rest" else None)
            found_by.setdefault((kind, way), []).append(told[number])
for (kind, way), starts in found_by.items():
    ready = [one[0] for one in starts if one[0]]
    gaps = [one[1] - one[0] for one in starts if one[0] and one[1]]
    print(f"RESULT {platform.mac_ver()[0]} {kind} {way or 'as now'}: ready {sorted(ready)}, ready to drawn {sorted(gaps)}"
          f"{' | '.join([''] + [one[2] for one in starts if one[2]])}", flush=True)
stream.terminate()
print(f"took {(time.monotonic() - began_all) / 60:.1f} minutes", flush=True)
