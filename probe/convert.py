#!/usr/bin/env python3
"""Has Hako convert an image as it does itself, and says what that took."""
import json, os, resource, subprocess, sys, time

hako, path, out = sys.argv[1:]
data = open(path, "rb").read()
said = subprocess.run(["sips", "-g", "pixelWidth", "-g", "pixelHeight", path], capture_output=True, text=True).stdout.split()
width, height = int(said[-3]), int(said[-1])
form = "public.tiff" if path.endswith("tiff") else "public.png"
about = {"form": form, "width": width, "height": height}
asked = json.dumps({"image": {"about": about, "length": len(data)}}).encode() + b"\n" + data + b'{"ended":"whole"}\n'
started = time.time()
answer = subprocess.run([hako, "--convert-image"], input=asked, capture_output=True)
took = time.time() - started
peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1e6
rest, sizes = answer.stdout, []
while rest:
    line, rest = rest.split(b"\n", 1)
    line = json.loads(line)
    if "content" in line:
        length = line["content"]["length"]
        if line["content"]["item"] == 0:
            open(out, "wb").write(rest[:length])
        sizes.append((line["content"]["item"], round(length / 1e6, 2)))
        rest = rest[length:]
    else:
        end = line["ended"]
small = subprocess.run(["sips", "-g", "pixelWidth", "-g", "pixelHeight", out], capture_output=True, text=True).stdout.split()
print(f"  {os.path.basename(path)} {width}x{height} {len(data) / 1e6:.2f} MB: {took:.2f} s, peak {peak:.0f} MB, small {small[-3]}x{small[-1]}, sizes in MB {sizes}, {end}, {answer.returncode}")
