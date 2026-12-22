# PROBE, not for merge: what was done and what VoiceOver said, in order.
import re
import sys

lines = []
for path in sys.argv[1:]:
    at = 0.0
    for line in open(path, encoding="utf-8", errors="replace"):
        found = re.match(r"(\d{10}\.\d+) (.*)", line)
        if found:
            at = float(found[1])
        elif line.startswith("ok:") or path.endswith(".did") and re.match(r"\d{4}-|---", line):
            continue
        lines.append((at, line.rstrip()))
for at, line in sorted(lines, key=lambda pair: pair[0]):
    print(re.sub(r"^\d{7}", "", line))
