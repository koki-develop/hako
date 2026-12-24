# PROBE, not for merge. usage: late.py <app>
# Whether a launcher that is on the screen out of sight from the start is ready sooner, on a
# Mac that is busy too. slow.py did:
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


def start(label, env, limit, args=(), end=r"PROBE the launcher shows"):
    global number
    number += 1
    at = time.strftime("%H:%M:%S")
    hako, _ = launch(env, args)
    until(end, 4)
    page = first(r"launcher's page is in process (\d+)", read(log))
    pri = ""
    if page and "PROBE the launcher shows" not in read(log):
        said = subprocess.run(["ps", "-o", "pri=,cputime=", "-p", f"{page},{hako.pid}"], capture_output=True, text=True).stdout
        pri = "after 4 s, priority and CPU of the page and Hako: " + "; ".join(said.split("\n"))
    if page and "PROBE the launcher shows" not in read(log):
        until(end, 4)
        said = subprocess.run(["ps", "-o", "pri=,cputime=", "-p", f"{page},{hako.pid}"], capture_output=True, text=True).stdout
        pri += " after 8 s: " + "; ".join(said.split("\n"))
    until(end, limit - 8)
    time.sleep(0.5)
    hako.terminate()
    hako.wait()
    time.sleep(1.5)
    text = read(log)
    page = first(r"launcher's page is in process (\d+)", text)
    if page is None:
        print(text, flush=True)
        sys.exit("this is not the app of the probe")
    over = first(r"history's page is in process (\d+)", text)
    asked = re.search(r"\]\[INFO\].*PROBE asks for", text)
    lines = [re.sub(r"\[INFO\]\[\w+(::\w+)*\] ", "", line)[12:] for line in text.split("\n")
             if re.search(r"page is ready|page has drawn|did not draw|not ready|stopped waiting|PROBE|over the launcher|shows once", line)]
    said = of_the_page(over if "OVER" in " ".join(env) else page)
    ready = first(r"launcher's page is ready, (\d+) ms", text)
    drawn = first(r"launcher's page has drawn, (\d+) ms", text)
    shown = "PROBE the history shows" in text
    events = " ".join(f"{when} {what}" for when, what in said) or "WebKit said nothing"
    print(f"{number:03} {label} at {at}: ready {ready}, drawn {drawn}, history asked for: {bool(asked)}, "
          f"shown: {shown} | {events} | {pri}", flush=True)
    results.setdefault(label, []).append((ready, drawn))
    for line in lines:
        print(f"      {line}", flush=True)


print(f"macOS {platform.mac_ver()[0]}, {os.cpu_count()} cores", flush=True)
start("first", {}, 60)



def busy(times, *args):
    those = [subprocess.Popen(["yes"], stdout=subprocess.DEVNULL) for _ in range(times * os.cpu_count())]
    try:
        start(*args)
    finally:
        for one in those:
            one.kill()


def way_of(way):
    return {"HAKO_PROBE_THROTTLE": way}


random.seed(591)
LATE = {"HAKO_PROBE_ICONS": "6000"}
for _ in range(3):
    for way in random.sample(["", "disabled", "unseen", "hold"], 4):
        busy(3, f"very busy Mac, late icons {way or 'as now'}", way_of(way) | LATE, 25)
for _ in range(3):
    for way in random.sample(["", "hold"], 2):
        subprocess.run(["sudo", "purge"], check=True)
        busy(3, f"very busy Mac, nothing in memory {way or 'as now'}", way_of(way), 45)
for _ in range(5):
    for way in random.sample(["", "hold"], 2):
        start(f"quick {way or 'as now'}", way_of(way), 20)
for _ in range(2):
    start("idle 10 s hold", way_of("hold") | {"HAKO_PROBE_WAIT": "idle 10000"}, 30)
start("busy page 25 s hold", way_of("hold") | {"HAKO_PROBE_WAIT": "busy 25000"}, 40)
for label, starts in results.items():
    print(f"RESULT {platform.mac_ver()[0]} {label}: ready {[one[0] for one in starts]}, ready to drawn "
          f"{[one[1] - one[0] if one[0] and one[1] else None for one in starts]}", flush=True)
stream.terminate()
print(f"took {(time.monotonic() - began_all) / 60:.1f} minutes", flush=True)
