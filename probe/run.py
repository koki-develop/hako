# A probe, not for merge: what a process that exits while a thread uses an
# encrypted database leaves behind (DEV-529).
import os, random, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

SECONDS = int(sys.argv[1])
OLD, NEW = sys.argv[2], sys.argv[3]

def tries(name, program, mode, late, at_once=False, kill=False):
    env = dict(os.environ)
    if at_once:
        env["AT_ONCE"] = "1"
    folder = tempfile.mkdtemp()
    runs = crashed = hung = damaged = 0
    first, codes = "", {}
    end = time.time() + SECONDS
    while time.time() < end:
        runs += 1
        db = f"{folder}/{runs // 200}-{damaged}.db"
        after = 5000000 if kill else random.randrange(3000)
        p = subprocess.Popen([program, mode, db, str(after), str(late)], env=env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if kill:
            time.sleep(random.uniform(0.01, 0.05))
            p.send_signal(signal.SIGKILL)
            p.wait()
        else:
            try:
                code = p.wait(5)
                crashed += code != 0
                if code:
                    codes[code] = codes.get(code, 0) + 1
            except subprocess.TimeoutExpired:
                hung += 1
                p.kill()
                p.wait()
        said = subprocess.run([program, "check", db], capture_output=True, text=True).stdout.strip()
        if said != "fine" and "no such table" not in said:
            damaged += 1
            first = first or said
    return f"probe: {name}: runs {runs}, crashed {crashed} {codes}, hung {hung}, damaged {damaged} {first}"

cases = [
    ("old, exits while writing", OLD, "small", 3),
    ("old, exits while writing, again", OLD, "small", 3),
    ("new, exits while writing", NEW, "small", 3),
    ("old, exits while closing", OLD, "close", 3),
    ("new, exits while closing", NEW, "close", 3),
    ("old, _exit while writing", OLD, "small", 0, True),
    ("old, killed while writing", OLD, "small", 0, False, True),
]
with ThreadPoolExecutor(4) as pool:
    for line in pool.map(lambda case: tries(*case), cases):
        print(line, flush=True)
