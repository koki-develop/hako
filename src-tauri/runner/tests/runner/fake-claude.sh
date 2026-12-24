#!/bin/sh
# Stands in for Claude Code. What it does is in claude.sh of the folder it is
# started in, which each test writes, with these for it.

say() { printf '%s\n' "$1"; }

state() { say "{\"type\":\"system\",\"subtype\":\"session_state_changed\",\"state\":\"$1\"}"; }

background() { say "{\"type\":\"system\",\"subtype\":\"background_tasks_changed\",\"tasks\":[$1]}"; }

reached() { say "{\"type\":\"user\",\"message\":{},\"uuid\":\"$1\",\"isReplay\":true}"; }

# Answers the first line, which asks for the settings, with the errors in them.
# With none, the next line is the one that begins, and is kept.
settings() {
  read -r _
  say "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"hako-runner-settings\",\"response\":{\"effective\":{\"env\":{\"KEY\":\"secret\"}},\"errors\":[$1]}}}"
  # shellcheck disable=SC2034
  if [ -z "$1" ]; then read -r initialize; fi
}

# Asks Hako for something of its MCP server, and reads the answer.
asks_hako() {
  say "{\"type\":\"control_request\",\"request_id\":\"$1\",\"request\":{\"subtype\":\"mcp_message\",\"server_name\":\"hako\",\"message\":$2}}"
  # shellcheck disable=SC2034
  read -r answer
}

# Stays until its input is closed or it is stopped.
stay() { while read -r _; do :; done; }

# shellcheck source=/dev/null
. ./claude.sh
