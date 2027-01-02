#!/bin/sh
# Runs the commands of standard input at the same time, one on each line, and waits for
# all of them. Fails when any of them fails. Each starts when its line arrives, so the
# writer decides how far apart they are.
#
# For commands that wait more than they compute, such as the smoke runs: one machine
# does in the time of the longest what would else take a machine for each. The output
# of a command is shown whole when all have ended, never mixed with that of another.
set -u
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
count=0
while IFS= read -r command || [ -n "$command" ]; do
    [ -n "$command" ] || continue
    count=$((count + 1))
    printf '%s\n' "$command" > "$work/$count.command"
    (
        start=$(date +%s)
        # Not the list itself: a command that reads its input would take the next ones.
        sh -c "$command" < /dev/null > "$work/$count.output" 2>&1
        echo "$?" > "$work/$count.status"
        echo $(($(date +%s) - start)) > "$work/$count.seconds"
    ) &
done
wait
if [ "$count" -eq 0 ]; then
    echo "no command to run" >&2
    exit 1
fi
failed=0
number=0
while [ "$number" -lt "$count" ]; do
    number=$((number + 1))
    # A command without a recorded status was killed.
    status=$(cat "$work/$number.status" 2> /dev/null || echo killed)
    command=$(cat "$work/$number.command")
    echo "::group::$command"
    cat "$work/$number.output"
    echo "::endgroup::"
    echo "status $status after $(cat "$work/$number.seconds" 2> /dev/null || echo '?') s: $command"
    if [ "$status" != 0 ]; then
        echo "::error::status $status: $command"
        failed=1
    fi
done
exit "$failed"
