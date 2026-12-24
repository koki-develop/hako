# PROBE, not for merge: what was done and what was said, in order, and whether the set-up works.
import re
import sys

did, said = sys.argv[1:]
lines = []
for path in (did, said):
    at = 0.0
    for line in open(path, encoding="utf-8", errors="replace"):
        found = re.match(r"(\d{10}\.\d+) (.*)", line)
        if found:
            at = float(found[1])
        elif line.startswith("ok:") or path == did and re.match(r"\d{4}-|---", line):
            continue
        lines.append((at, path == did, line.rstrip()))
first = min((at for at, mine, _ in lines if mine and at), default=0)
last = max((at for at, mine, _ in lines if mine), default=0)
lines = sorted((line for line in lines if first - 5 <= line[0] <= last + 5), key=lambda line: line[0])
for _, _, line in lines:
    print(re.sub(r"^\d{7}", "", line))
text = "\n".join(line for _, _, line in lines)
said_it = re.findall(r"VO: .*コピーしました.*", text)
print("VoiceOver answers:", text.count(" VO: "), "said it:", len(said_it))
sys.exit(text.count(" VO: ") < 10)
