# PROBE, not for merge: starts an app many times in each way, in turn, and says how long
# its launcher took to draw. usage: starts.py <app> <rounds>
import os
import plistlib
import random
import re
import statistics
import subprocess
import sys
import time

WAYS = ["now", "later", "none", "webkit"]
app, rounds = os.path.abspath(sys.argv[1]), int(sys.argv[2])
home = os.path.expanduser("~")
log = f"{home}/Library/Logs/me.koki.hako/hako.log"
data = f"{home}/Library/Application Support/me.koki.hako"
os.makedirs(data, exist_ok=True)
# As one that was started before, which shows no welcome.
open(f"{data}/hako.db", "a").close()
subprocess.run(["defaults", "write", "me.koki.hako", "askedToTakePictures", "-string", "true"], check=True)
with open(f"{app}/Contents/Info.plist", "rb") as info:
    binary = f"{app}/Contents/MacOS/{plistlib.load(info)['CFBundleExecutable']}"


def read():
    try:
        return open(log, encoding="utf-8", errors="replace").read()
    except FileNotFoundError:
        return ""


def start(way, login):
    if os.path.exists(log):
        os.remove(log)
    hako = subprocess.Popen(
        [binary] + (["--login"] if login else []),
        env=os.environ | {"HAKO_PROBE": way},
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    began = time.monotonic()
    while time.monotonic() - began < 20:
        if re.search(r"launcher's page (has drawn|did not draw within)", read()):
            break
        time.sleep(0.05)
    time.sleep(2.5)
    text = read()
    hako.terminate()
    hako.wait()
    time.sleep(0.7)
    return text


random.seed(538)
found = {way: [] for way in WAYS}
for number in range(rounds + 1):
    for way in random.sample(WAYS, len(WAYS)):
        login = number % 2 == 0
        text = start(way, login)
        ready = re.search(r"launcher's page is ready, (\d+) ms", text)
        drawn = re.search(r"launcher's page has drawn, (\d+) ms", text)
        said = [line.split("PROBE ", 1)[1] for line in text.split("\n") if "PROBE " in line]
        ready = int(ready[1]) if ready else None
        end = int(drawn[1]) if drawn else (ready or 0) + 2000
        print(f"{number} {way} {'login' if login else 'opened'}: ready {ready}, drawn {end}"
              f"{'' if drawn else ' LATE'}, {end - (ready or 0)} between | {' | '.join(said)}", flush=True)
        # The first of each is from a cold disk.
        if number and ready:
            found[way].append((ready, end, drawn is None))
for way, starts in found.items():
    between = [end - ready for ready, end, _ in starts]
    print(f"RESULT {way}: {len(starts)} starts, ready {statistics.median(r for r, _, _ in starts):.0f}, "
          f"drawn {statistics.median(e for _, e, _ in starts):.0f}, between {statistics.median(between):.0f} ms, "
          f"over 300 ms {sum(one > 300 for one in between)}, late {sum(late for _, _, late in starts)}")
