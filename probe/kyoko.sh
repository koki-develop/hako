#!/usr/bin/env bash
# PROBE, not for merge: how long the Japanese voice takes for each, and whether two sound the same.
for text in "コマンド" "コマンド ," "コマンド カンマ" "コマンド -" "コマンド マイナス" "コマンド \`" "コマンド バッククォート" "コマンド [" "コマンド 左角かっこ" "コマンド ¥" "コマンド 円マーク" "コマンド _" "コマンド アンダースコア" \
  "オプション N は Safari で使用中" "オプション Nは Safari で使用中" "オプション スペース はランチャーで使用中" "オプション スペースはランチャーで使用中" "オプション スペースハランチャーで使用中"; do
  say -v Kyoko -o "$TMPDIR/said.aiff" "$text" && echo "say [$text] $(afinfo "$TMPDIR/said.aiff" | awk '/estimated duration/ {print $3}') $(shasum "$TMPDIR/said.aiff" | cut -c1-8)"
done
