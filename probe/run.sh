#!/usr/bin/env bash
# A probe, not for merge (DEV-418): see main.swift.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers; sysctl -n machdep.cpu.brand_string
system_profiler SPDisplaysDataType | grep -i resolution
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"; w=$(mktemp -d); cd "$w" || exit 1
at_most() { perl -e "alarm shift; exec @ARGV" "$@"; }
part() { echo "--- $*"; }
keys() { at_most 15 osascript -e 'tell application "System Events"' "$@" -e 'end tell'; }
clear() { "$p" write png "$w/dot.png" >/dev/null & sleep 0.6; }
shot() { at_most 10 screencapture -x -t jpg s.jpg && sips -Z 640 -s formatOptions 30 s.jpg >/dev/null && echo "=== picture $1 $(base64 -i s.jpg)"; }

osascript -e 'tell application "System Events" to get size of first desktop' 2>/dev/null
at_most 10 screencapture -x a.png; sips -z 1 1 a.png --out dot.png >/dev/null
sips -s format jpeg a.png --out a.jpg >/dev/null; sips -s format heic a.png --out a.heic >/dev/null; sips -s format tiff a.png --out a.tiff >/dev/null; sips -s format gif a.png --out a.gif >/dev/null

part "screencapture -c"; at_most 10 screencapture -c; "$p" dump
part "Shift+Control+Command+3"; clear; keys -e 'key code 20 using {command down, shift down, control down}'; sleep 3; "$p" dump
for how in png tiff jpeg heic gif nsimage nsimages; do
  e=$how; [[ $how == nsimage* ]] && e=png
  part "an app writes $how alone"; "$p" write "$how" "$w/a.$e" & sleep 1.2; "$p" dump; wait
done

cp a.png "$HOME/hako-probe.png"; cp a.jpg "$HOME/hako-probe.jpg"
part "Finder, a picture file"; clear
at_most 20 osascript -e 'tell application "Finder" to activate' -e 'tell application "Finder" to reveal POSIX file "'"$HOME"'/hako-probe.png"' -e 'delay 1.5'; keys -e 'keystroke "c" using command down'; sleep 1; "$p" dump
part "Preview, a PNG"; clear; open -a Preview "$HOME/hako-probe.png"; sleep 4; keys -e 'keystroke "a" using command down' -e 'delay 0.5' -e 'keystroke "c" using command down'; sleep 1.5; "$p" dump; shot preview; pkill -x Preview
part "Preview, a PNG with nothing selected"; clear; open -a Preview "$HOME/hako-probe.png"; sleep 4; keys -e 'keystroke "c" using command down'; sleep 1.5; "$p" dump; pkill -x Preview
part "TextEdit, a document with only a picture, then with a word too"
for words in "" "word "; do
  clear; "$p" write nsimage "$w/a.png" & sleep 0.5
  at_most 20 osascript -e 'tell application "TextEdit" to activate' -e 'delay 1.5' -e 'tell application "TextEdit" to make new document' -e 'delay 1'
  keys -e "keystroke \"$words\"" -e 'keystroke "v" using command down' -e 'delay 2' -e 'keystroke "a" using command down' -e 'delay 0.3'
  wait; keys -e 'keystroke "c" using command down'; sleep 1.5; "$p" dump; shot "textedit"
done
pkill -x TextEdit

printf '<body style="margin:0"><img src="hako-probe.jpg" alt="a picture" style="width:4000px;height:3000px">' >"$HOME/hako-probe.html"
size=$(osascript -e 'tell application "Finder" to get bounds of window of desktop' | tr -d ,); read -r _ _ W H <<<"$size"
menu() { "$p" rightclick $((W / 2)) $((H / 2)); sleep 1.2; keys -e 'keystroke "Copy Image"' -e 'delay 0.4' -e 'key code 36'; sleep 2.5; "$p" dump; shot "$1"; }
part "Safari, Copy Image"; clear; open -a Safari "$HOME/hako-probe.html"; sleep 6; menu safari
part "Safari, the picture alone, Command+C"; clear; open -a Safari "$HOME/hako-probe.jpg"; sleep 3; keys -e 'keystroke "c" using command down'; sleep 1.5; "$p" dump; pkill -x Safari
part "Chrome, Copy Image"; clear; open -na "Google Chrome" --args --no-first-run --no-default-browser-check --user-data-dir="$w/chrome" "file://$HOME/hako-probe.html"; sleep 8; menu chrome; pkill -f "Google Chrome"
part "Firefox, Copy Image"; clear; mkdir ff; open -na Firefox --args -profile "$w/ff" -no-remote "file://$HOME/hako-probe.html"; sleep 10; menu firefox; pkill -x firefox

part "what it costs"
at_most 10 screencapture -x b.png
open -a Safari "https://en.wikipedia.org/wiki/Clipboard_(computing)"; sleep 7; at_most 10 screencapture -x c.png
open -a Safari "https://github.com/koki-develop/hako"; sleep 7; at_most 10 screencapture -x d.png; pkill -x Safari
"$p" tile 3024 1964 mbp14.png a.png b.png c.png d.png; "$p" tile 5120 2880 5k.png c.png d.png a.png b.png; "$p" tile 6016 3384 6k.png d.png c.png b.png a.png
photo=$(find "/System/Library/Desktop Pictures" /System/Library/CoreServices/DefaultDesktop.heic -name '*.heic' -size +4M 2>/dev/null | head -1); echo "photo: $photo"
[[ -n $photo ]] && sips -s format png "$photo" --out photo.png >/dev/null
for i in c d mbp14 5k 6k photo; do [[ -f $i.png ]] && "$p" cost $i.png; done
part "peaks of memory"; sips -s format tiff 5k.png --out 5k.tiff >/dev/null
for how in nothing png small; do echo "  5k.tiff"; "$p" one $how 5k.tiff; done; "$p" one small 5k.png
part "from the pasteboard to the disk through a child"
for i in d 5k photo; do for t in png tiff; do
  [[ -f $i.png ]] || continue; [[ -f $i.tiff ]] || sips -s format tiff $i.png --out $i.tiff >/dev/null
  echo "  $i as $t"; "$p" write $t "$w/$i.$t" & sleep 1.5; [[ $i == 5k ]] && "$p" dump; "$p" parent public.$t
  [[ $t == tiff ]] && { echo "  asked for a PNG, with only a TIFF there"; "$p" parent public.png; }; wait
done; done
part "drawing it in WebKit"
mkdir web; for n in 1 2 3 4 5 6 7 8; do
  ((n % 2)) && first=(c.png d.png) || first=(d.png c.png)
  "$p" tile 5120 2880 web/o$n.png "${first[@]}" a.png b.png; sips -Z 900 web/o$n.png --out web/s$n.png >/dev/null
done
page() { echo "<script>pics=[$2]</script><body>" >"web/$1.html"; }
page one "'o1.png'"; page onesmall "'s1.png'"; page list "$(printf "'o%s.png'," 1 2 3 4 5 6 7 8)"; page listsmall "$(printf "'s%s.png'," 1 2 3 4 5 6 7 8)"
at_most 20 "$p" web web/one.html "width:450px"; at_most 20 "$p" web web/onesmall.html "width:450px"; at_most 40 "$p" web web/list.html "width:40px"; at_most 20 "$p" web web/listsmall.html "width:40px"
echo "--- end"
