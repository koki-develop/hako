#!/bin/sh
# Stands in for Claude Code. What it does is in claude.sh of the folder it is
# started in, which each test writes, with these for it.

say() { printf '%s\n' "$1"; }

state() { say "{\"type\":\"system\",\"subtype\":\"session_state_changed\",\"state\":\"$1\"}"; }

background() { say "{\"type\":\"system\",\"subtype\":\"background_tasks_changed\",\"tasks\":[$1]}"; }

reached() { say "{\"type\":\"user\",\"message\":{},\"uuid\":\"$1\",\"isReplay\":true}"; }

# The next line that is not about what it runs with. That is answered on the way,
# when there is a `model`. A resumed conversation has one, and `models` are there.
read() {
  while command read -r taken; do
    # shellcheck disable=SC2154
    case "$taken" in
      *'"hako-runner-runs'*) runs ;;
      *) eval "$2=\$taken" && return ;;
    esac
  done
  return 1
}

# Says what it runs with, and does as it is told. The settings say `settled`.
runs() {
  id=${taken#*'"request_id":"'}
  value() { printf '%s' "$taken" | sed -n "s/.*\"$1\":\"\{0,1\}\([^\"}]*\).*/\1/p"; }
  case "$taken" in
    *'"set_model"'*) model=$(value model) ;;
    *'"apply_flag_settings"'*) effort=\"$(value effortLevel)\" ;;
  esac
  [ -z "$model" ] || say "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"${id%%'"'*}\",\"response\":{\"applied\":{\"model\":\"$model\",\"effort\":${effort:-null}},\"effective\":{${settled:-}}}}}"
}

# Answers the first line, which asks for the settings, with the errors in them.
# With none, the next line is the one that begins, and is kept.
settings() {
  read -r _
  say "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"hako-runner-settings\",\"response\":{\"effective\":{\"env\":{\"KEY\":\"secret\"}},\"errors\":[$1]}}}"
  # shellcheck disable=SC2034
  if [ -z "$1" ]; then read -r initialize; fi
  [ -z "$model" ] || say '{"type":"control_response","response":{"subtype":"success","request_id":"hako-runner-initialize","response":{"models":['"${models:-}"']}}}'
}

# Asks Hako for something of its MCP server, and reads the answer.
asks_hako() {
  say "{\"type\":\"control_request\",\"request_id\":\"$1\",\"request\":{\"subtype\":\"mcp_message\",\"server_name\":\"hako\",\"message\":$2}}"
  # shellcheck disable=SC2034
  read -r answer
}

# The conversation and the folder it works in, as it was told.
for argument; do
  case "$last" in
    --session-id) session=$argument ;;
    --resume) session=$argument && model=before ;;
    --worktree) cwd=$(dirname "$PWD")/apart/$argument && mkdir -p "$cwd" ;;
  esac
  last=$argument
done
: "${cwd:=$PWD}"

init() { say "{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"$session\",\"cwd\":\"$cwd\"}"; }

lifecycle() { say "{\"type\":\"command_lifecycle\",\"command_uuid\":\"$1\",\"state\":\"$2\"}"; }

# Reads what is said next, says it back and begins with it.
hears() {
  read -r line || return
  id=${line#*'"uuid":"'}
  id=${id%%'"'*}
  say "$line"
  state running
  lifecycle "$id" started
  init
}

# Ends an answer, with more to say of it.
result() { say "{\"type\":\"result\",\"num_turns\":1,$1}"; }

# Answers with this and is done, or only says that it is done with what it was
# only to read.
answers() {
  case "$line" in
    *'"shouldQuery":false'*) say '{"type":"result","is_error":false,"num_turns":0,"result":""}' ;;
    *) result "\"is_error\":false,\"result\":\"$1\"" ;;
  esac
  state idle
}

# Uses a tool of Hako, and says what came of it.
calls() {
  count=$((count + 1))
  asks_hako "m$count" "{\"jsonrpc\":\"2.0\",\"id\":$count,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":$2}}"
  say "{\"type\":\"told\",\"answer\":$answer}"
  # As the real one does.
  say "$answer"
}

# Waits until there is this file.
awaits() { until [ -e "$1" ]; do sleep 0.02; done; }

# Stays until its input is closed or it is stopped.
stay() { while read -r _; do :; done; }

# shellcheck source=/dev/null
. ./claude.sh
