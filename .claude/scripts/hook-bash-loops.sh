#!/usr/bin/env bash
# hook-bash-loops.sh — PreToolUse hook on Bash: refuses `while`/`until` loops that sleep without a `timeout N` in
# front. Such loops ran for hours after their agent had reported when the awaited marker never came.
# Loops that read input (`while read`, `while IFS= read`) pass. Bounded `for` loops pass.
#
# Reads the hook JSON on stdin. Exit codes: 0 allowed (or input not understood), 2 refused (reason on stderr).

input="$(cat)"
command -v jq >/dev/null 2>&1 || exit 0
cmd="$(printf '%s' "$input" | jq -r '.tool_input.command // empty' 2>/dev/null)" || exit 0
[ -n "$cmd" ] || exit 0

loop_re='(^|[;&|({[:space:]])(while|until)[[:space:]]'
read_re='(^|[;&|({[:space:]])while[[:space:]]+(IFS=[^[:space:]]*[[:space:]]+)?read([[:space:]]|$)'
if printf '%s' "$cmd" | grep -qE "$loop_re" \
  && ! printf '%s' "$cmd" | grep -qE "$read_re" \
  && printf '%s' "$cmd" | grep -qE '(^|[^[:alnum:]_])sleep([[:space:]]|$)' \
  && ! printf '%s' "$cmd" | grep -qE '(^|[^[:alnum:]_-])timeout[[:space:]]+[0-9]'; then
  echo "Unbounded wait loop refused: put 'timeout N' in front (e.g. timeout 90 bash -c '...'), poll with a bounded" \
    "'for i in \$(seq 1 N)' loop, or use a script's --wait option. Never wait for a marker without a deadline." >&2
  exit 2
fi
exit 0
