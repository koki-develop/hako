# PROBE, not for merge. usage: last.py <app>
# What is left to know: a page hidden for 10 minutes, the history over the launcher, a Mac
# that is busy, and a start at login. slow.py did:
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


def spent(pid):
    """The seconds of CPU a process has used, and its memory in MB as Activity Monitor counts it."""
    cpu = subprocess.run(["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    seconds = 0.0
    for part in cpu.split(":"):
        seconds = seconds * 60 + float(part or 0)
    said = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True).stdout
    size = re.search(r"Footprint: ([0-9.]+) (KB|MB|GB)", said)
    return seconds, float(size[1]) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[size[2]] if size else -1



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
    until(end, limit)
    time.sleep(1)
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
          f"shown: {shown} | {events}", flush=True)
    for line in lines:
        print(f"      {line}", flush=True)


print(f"macOS {platform.mac_ver()[0]}, {os.cpu_count()} cores", flush=True)
start("first", {}, 60)

# Hidden for long, each way at the same time.
long = []
for way in ["", "throttle", "disabled"]:
    hako, before = launch({"HAKO_PROBE_THROTTLE": way, "HAKO_PROBE_HIDE": "1"})
    text = until(r"PROBE hid", 60)
    time.sleep(4)
    mine = {pid: name for pid, name in webkits().items() if pid not in before}
    page = first(r"launcher's page is in process (\d+)", read(log))
    long.append((way or "as now", hako, page, {hako.pid: "hako"} | mine, time.monotonic()))
    print(f"LONG {way or 'as now'}: hid {'PROBE hid' in text}, page {page}, {mine}", flush=True)


def look(when):
    seen = {}
    for way, _, page, pids, _ in long:
        seen[way] = {pid: spent(pid) for pid in pids}
        print(f"LONG {when}, {way}: " + ", ".join(
            f"{'page' if pid == page else name} {seen[way][pid][0]:.2f} s {seen[way][pid][1]:.0f} MB" for pid, name in pids.items()), flush=True)
    return seen


look("at first")

for _ in range(2):
    for wait in ["0", "1000"]:
        for way in ["", "disabled"]:
            start(f"history-{wait}ms-{way or 'as-now'}", {"HAKO_PROBE_OVER": "12", "HAKO_PROBE_CLIPS": wait, "HAKO_PROBE_THROTTLE": way},
                  22, end=r"PROBE the history shows")
for _ in range(2):
    for way in ["", "throttle", "disabled"]:
        busy = [subprocess.Popen(["yes"], stdout=subprocess.DEVNULL) for _ in range(3 * os.cpu_count())]
        start(f"busy-mac-late-icons-{way or 'as-now'}", {"HAKO_PROBE_ICONS": "6000", "HAKO_PROBE_THROTTLE": way}, 40)
        for one in busy:
            one.kill()
for wait in ["idle 10000", "busy 25000"]:
    for _ in range(2):
        start(f"{wait.replace(' ', '-')}-throttle", {"HAKO_PROBE_WAIT": wait, "HAKO_PROBE_THROTTLE": "throttle"}, 35)
for way in ["throttle", "disabled"]:
    start(f"login-idle-10000-{way}", {"HAKO_PROBE_WAIT": "idle 10000", "HAKO_PROBE_THROTTLE": way}, 25, args=["--login"])
    start(f"asked-meanwhile-idle-10000-{way}", {"HAKO_PROBE_WAIT": "idle 10000", "HAKO_PROBE_THROTTLE": way, "HAKO_PROBE_SHOW": "6"}, 25)

# Suspended is what a page is 8 minutes after it hid on macOS 26, and 4 on 27.
time.sleep(max(0, 10 * 60 - (time.monotonic() - long[-1][4])))
before = look("after 10 minutes")
time.sleep(120)
after = look("after 12 minutes")
for way, hako, page, pids, _ in long:
    print(f"LONG RESULT {platform.mac_ver()[0]} {way}: suspended {[when for when, what in of_the_page(page) if what == 'SUSPENDED']}, " + ", ".join(
        f"{'page' if pid == page else name} {after[way][pid][0] - before[way][pid][0]:.2f} s of CPU in 2 minutes, {after[way][pid][1]:.1f} MB"
        for pid, name in pids.items()), flush=True)
    hako.terminate()
stream.terminate()
print(f"took {(time.monotonic() - began_all) / 60:.1f} minutes", flush=True)
