#!/bin/bash
# A probe, not for merge.
set -euo pipefail
cd "$RUNNER_TEMP"
mkdir -p ime/shots && cd ime
cp "$GITHUB_WORKSPACE/probe/ime.js.txt" ime.js
echo '{"private":true,"type":"module"}' >package.json
npm install --ignore-scripts --no-audit --no-fund --save-exact esbuild@0.28.2 \
  prosemirror-view@1.44.4 prosemirror-state@1.4.4 prosemirror-model@1.25.13 prosemirror-keymap@1.2.3 \
  prosemirror-history@1.5.3 prosemirror-commands@1.7.3 \
  lexical@0.54.0 @lexical/plain-text@0.54.0 @lexical/history@0.54.0
{
  echo '<!doctype html><meta charset="utf-8"><style>body{font:20px -apple-system;margin:24px}#place>*{border:1px solid #999;padding:10px;min-height:30px;outline:none;white-space:pre-wrap;display:block;width:90%;font:inherit}p{margin:0}.mark{background:#cde;border-radius:4px;padding:0 6px}</style><div id="place"></div><script>'
  npx esbuild ime.js --bundle --minify --charset=ascii --target=safari16
  echo '</script>'
} >page.html
swiftc "$GITHUB_WORKSPACE/probe/main.swift" -o probe
sw_vers
./probe "$PWD/shots" "$PWD/page.html"
for shot in shots/*.jpg; do
  sips -Z 800 -s formatOptions 45 "$shot" >/dev/null
  echo "SHOT $(basename "$shot") $(base64 -i "$shot" | tr -d '\n')"
done
