# A probe, not for merge: ends the built Hako in each way while it keeps clips (DEV-529).
import glob, os, shutil, subprocess, sys, tempfile, time
app, seconds = sys.argv[1], int(sys.argv[2])
binary = f"{app}/Contents/MacOS/hako"
reports = os.path.expanduser("~/Library/Logs/DiagnosticReports/hako*")

def one(way, plain, number):
    folder = tempfile.mkdtemp()
    env = dict(os.environ, PROBE_FOLDER=folder, PROBE_QUIT=way, PROBE_NUMBER=str(number))
    if plain:
        env["PROBE_PLAIN"] = "1"
    hako = subprocess.Popen([binary], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    said = ""
    if way == "event":
        for _ in range(400):
            if os.path.exists(f"{folder}/ready"):
                break
            time.sleep(0.05)
        asked = subprocess.run(["osascript", "-e", 'tell application id "me.koki.hako" to quit'], capture_output=True, text=True)
        said = f"{asked.returncode} {asked.stderr.strip()}"
    try:
        code = hako.wait(30)
    except subprocess.TimeoutExpired:
        hako.kill()
        hako.wait()
        code = "hung"
    look = subprocess.run([binary, "--probe-look", folder], capture_output=True, text=True, env=dict(os.environ)).stdout.strip()
    kept = ""
    if way == "main":
        kept = subprocess.run(["defaults", "read", "me.koki.hako", "probe"], capture_output=True, text=True).stdout.strip()
        kept = "kept" if kept == f'"{number}"' or kept == f'\\"{number}\\"' else f"LOST {kept!r}"
    shutil.rmtree(folder, ignore_errors=True)
    return code, look.split()[0] if look else "nothing", said, kept, look

number = 0
for way in ("thread", "main", "event"):
    for plain in (True, False):
        end, runs, codes, looks, saids, settings, odd = time.time() + seconds, 0, {}, {}, {}, {}, []
        before = len(glob.glob(reports))
        while time.time() < end:
            number += 1
            runs += 1
            code, look, said, kept, whole = one(way, plain, number)
            for counts, key in ((codes, code), (looks, look), (saids, said), (settings, kept)):
                counts[key] = counts.get(key, 0) + 1
            if look != "fine" and len(odd) < 3:
                odd.append(whole)
        print(f"probe: {way} {'exit' if plain else '_exit'}: runs {runs}, codes {codes}, history {looks} {odd}, osascript {saids}, setting {settings}, crash reports {len(glob.glob(reports)) - before}", flush=True)
