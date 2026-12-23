import subprocess, sys, time
tool = sys.argv[1]
for how in ("exit", "_exit"):
    end, runs, lost = time.time() + 20, 0, 0
    while time.time() < end:
        runs += 1
        subprocess.run([tool, how, f"{how}{runs}"])
        lost += subprocess.run([tool, "read"], capture_output=True, text=True).stdout.strip() != f"{how}{runs}"
    print(f"probe: a setting, then {how}: runs {runs}, lost {lost}", flush=True)
