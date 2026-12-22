#!/usr/bin/env bash
# Lock main with every action of the workflows by its tag, and update as Renovate does.
set -uo pipefail
root=$PWD
w=$(mktemp -d)
cat >"$w/mise.toml" <<'T'
[tools]
"github:github/gh-actions-lock" = { version = "0.5.1", bin = "gh-actions-lock" }
"github:koki-develop/ghasec" = "0.19.0"
T
cd "$w" && mise trust -q && mise install -q && mise which gh-actions-lock
lock=$(mise which gh-actions-lock)
ghasec=$(mise which ghasec)
git clone -q "$root" "$w/r" && cd "$w/r" || exit 1
git checkout -q -B main "$(git -C "$root" rev-parse origin/main)"
git remote set-url origin https://github.com/koki-develop/hako
sed -i -E 's/(uses: [^ @]+)@[0-9a-f]{40} # (v[0-9.]+)/\1@\2/' .github/workflows/*.yml
"$lock" --no-interactive | tail -2
git --no-pager diff --stat
grep -c 'uses: [^ ]*@[0-9a-f]\{40\}' .github/workflows/*.yml
"$lock" --verify; echo "-> verify $?"
"$ghasec" --online; echo "-> ghasec $?"
echo "BASE64 $(base64 -w0 .github/workflows/actions.lock)"
git add -A && git -c user.name=p -c user.email=p@p -c commit.gpgsign=false commit -qm lock
echo RENOVATE
sed -i 's|jdx/mise-action@v5.6.0|jdx/mise-action@v5.6.2|' .github/workflows/*.yml
sed -i 's|jdx/mise-action@138657d3802327733c2c415677eb495ff96a46ca # v5.6.0|jdx/mise-action@409a78585f16b1cb5a75497118d8054c35839b01 # v5.6.2|' .github/actions/setup/action.yml
"$lock" --no-interactive --no-onboard --no-narrow --ignore-local-actions --json=findings; echo "-> renovate $?"
git --no-pager diff -U0
"$lock" --verify; echo "-> verify $?"
"$ghasec" --online; echo "-> ghasec $?"
