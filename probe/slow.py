# PROBE, not for merge. usage: slow.py <app>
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


def start(label, wait="", throttle="", samples=(), limit=60, poke=True):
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
    hako.terminate()
    hako.wait()
    time.sleep(1.5)
    events = of_the_page(page)
    print(f"{number:03} {label} at {at}: ready {ready}, drawn {drawn}, page {page}"
          f"{', gave up on icons' if gave_up else ''}{f', asked to show at {poked * 1000:.0f}' if poked else ''}"
          f" | {' '.join(f'{when} {what}' for when, what in events) or 'WebKit said nothing'}"
          f"{' | ' + slow[0] if slow else ''}", flush=True)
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


print(f"macOS {platform.mac_ver()[0]}", flush=True)
start("first", samples=(3, 6, 10, 20))
cold = []
for _ in range(5):
    subprocess.run(["sudo", "purge"])
    cold.append(start("purged", samples=(5, 8, 20)))
summary("purged", cold)
warm = [start("warm") for _ in range(5)]
summary("warm", warm)

random.seed(587)
ways = [(wait, throttle) for throttle in ["", "disabled"]
        for wait in ["icons 2000", "icons 6000", "idle 10000", "busy 10000", "busy 25000"]]
waited = {way: [] for way in ways}
for _ in range(3):
    for wait, throttle in random.sample(ways, len(ways)):
        label = f"{wait.replace(' ', '-')}-{throttle or 'as-now'}"
        waited[wait, throttle].append(start(label, wait, throttle, limit=35))
for (wait, throttle), starts in waited.items():
    summary(f"{wait} {throttle or 'as now'}", starts)
# Whether a page that is suspended comes back by itself in five minutes.
start("long-idle", "idle 10000", limit=300)
stream.terminate()
stream.wait()
# Once more, as the stream may come late.
for one, label, page in everything:
    print(f"WEBKIT {one:03} {label}: {' '.join(f'{when} {what}' for when, what in of_the_page(page))}", flush=True)
print(f"took {(time.monotonic() - began_all) / 60:.1f} minutes", flush=True)
# What each process did when it was sampled: the start of its main thread, and what it ended in most.
for name in sorted(os.listdir(found)):
    if not name.endswith(".txt"):
        continue
    lines = read(f"{found}/{name}").split("\n")
    graph = next((at for at, line in enumerate(lines) if line.startswith("Call graph")), 0)
    top = next((at for at, line in enumerate(lines) if line.startswith("Sort by top of stack")), len(lines))
    print(f"SAMPLE {name}", flush=True)
    print("\n".join(line[:210] for line in lines[graph:min(graph + 70, top)] + ["  ..."] + lines[top:top + 14]), flush=True)
