#!/bin/sh
# Stands in for Claude Code. What it does is in claude.sh of the folder it is
# started in, which each test writes, with these for it.

say() { printf '%s\n' "$1"; }

state() { say "{\"type\":\"system\",\"subtype\":\"session_state_changed\",\"state\":\"$1\"}"; }

background() { say "{\"type\":\"system\",\"subtype\":\"background_tasks_changed\",\"tasks\":[$1]}"; }

reached() { say "{\"type\":\"user\",\"message\":{},\"uuid\":\"$1\",\"isReplay\":true}"; }

# Answers the first line, which asks for the settings, with the errors in them.
settings() {
  read -r _
  say "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"hako-runner-settings\",\"response\":{\"effective\":{\"env\":{\"KEY\":\"secret\"}},\"errors\":[$1]}}}"
}

# Stays until its input is closed or it is stopped.
stay() { while read -r _; do :; done; }

# shellcheck source=/dev/null
. ./claude.sh
