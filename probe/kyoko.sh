#!/usr/bin/env bash
# PROBE, not for merge: how long the Japanese voice takes for each, and whether two sound the same.
for text in "開く" "開く ↵" "開く リターン" "コピー" "コピー ⌘↵" "コピー コマンド リターン" "削除" "削除 ⌘X" "削除 コマンド X" "文字だけ貼り付け" "文字だけ貼り付け ⇧↵" "文字だけ貼り付け シフト リターン" "キャンセル" "キャンセル esc" "キャンセル エスケープ" "アクション" "アクション ⌘K" "アクション コマンド K"; do
  say -v Kyoko -o "$TMPDIR/said.aiff" "$text" && echo "say [$text] $(afinfo "$TMPDIR/said.aiff" | awk '/estimated duration/ {print $3}') $(shasum "$TMPDIR/said.aiff" | cut -c1-8)"
done
