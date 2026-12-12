#!/usr/bin/env bash
# hook-agent-types.sh — PreToolUse hook on Agent|Task: refuses the built-in Explore, Plan and general-purpose agents.
# They run on the main (expensive) model and bypass the role files: research goes to `explorer`, measuring to
# `spiker`, building to `implementer`, reviews to `reviewer`, planning stays in the main session.
#
# Reads the hook JSON on stdin. Exit codes: 0 allowed (or input not understood), 2 refused (reason on stderr).

input="$(cat)"
command -v jq >/dev/null 2>&1 || exit 0
type="$(printf '%s' "$input" | jq -r '.tool_input.subagent_type // "general-purpose"' 2>/dev/null)" || exit 0
case "$type" in
  Explore|Plan|general-purpose)
    echo "Agent type '$type' is refused in this project. Use explorer (research), spiker (measure a tool)," \
      "implementer (build from a brief) or reviewer (review); planning stays in the main session." >&2
    exit 2
    ;;
esac
exit 0
