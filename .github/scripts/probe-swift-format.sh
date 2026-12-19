#!/usr/bin/env bash
# Temporary: see .github/workflows/probe-swift-format.yml.
set -u
curl -fsSL https://mise.run | sh
export PATH="$HOME/.local/bin:$PATH"
mise trust -q .
result() { echo "RESULT $1: $2"; }

if [ "$(uname)" = Linux ]; then
  mise install swift lefthook
  eval "$(mise activate bash --shims)"
  git config user.name probe && git config user.email probe@example.com
  lefthook install

  # 1: a badly formatted .swift is staged
  printf 'import Foundation\nstruct  Messy{\nlet a:Int ; var b = 1\n}\n' >checks/Sources/HakoDriver/Messy.swift
  git add checks/Sources/HakoDriver/Messy.swift
  lefthook run pre-commit --commands swift-format >one.txt 2>&1
  rc=$?
  cat one.txt
  result 1 "rc=$rc errors=$(grep -c 'error: \[' one.txt)"

  # 2: the same file formatted
  swift format format --in-place checks/Sources/HakoDriver/Messy.swift
  git add checks/Sources/HakoDriver/Messy.swift
  lefthook run pre-commit --commands swift-format >two.txt 2>&1
  rc=$?
  cat two.txt
  result 2 "rc=$rc"

  # 3: no .swift staged
  git reset -q
  rm checks/Sources/HakoDriver/Messy.swift
  echo >>README.md
  git add README.md
  lefthook run pre-commit --commands swift-format >three.txt 2>&1
  rc=$?
  cat three.txt
  result 3 "rc=$rc"
else
  mise install
  eval "$(mise activate bash --shims)"
  # 6: as the repository is
  .github/scripts/check-swift-version.sh
  result 6 "rc=$?"
  # 5: mise.toml alone moved
  sed -i '' 's/swift = { version = "6.3.3"/swift = { version = "6.3.2"/' mise.toml
  .github/scripts/check-swift-version.sh
  result 5 "rc=$?"
fi
