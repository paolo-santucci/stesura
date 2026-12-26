#!/bin/sh
# Succeeds when HEAD merges a pull request whose run of application.yml already
# passed on the same files. Any doubt, a failed request included, is a failure:
# the caller then runs the checks. Needs the full history, gh and GH_TOKEN.
set -eu

if ! head=$(git rev-parse --verify --quiet 'HEAD^2'); then
    echo "Not a merge of a pull request."
    exit 1
fi
# The run tested the pull request merged with the main of that moment. That is
# the tree of its head only when the head already contained main.
if ! git merge-base --is-ancestor 'HEAD^1' "$head"; then
    echo "The pull request was behind main."
    exit 1
fi
if [ "$(git rev-parse 'HEAD^{tree}')" != "$(git rev-parse "$head^{tree}")" ]; then
    echo "The merge changed files of its own."
    exit 1
fi

run=$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/application.yml/runs?head_sha=$head&event=pull_request&status=success&per_page=1" --jq '.workflow_runs[].id')
if [ -z "$run" ]; then
    echo "The pull request has no successful run at $head."
    exit 1
fi
# A run for a change outside the application succeeds with its jobs skipped.
unsuccessful=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | select(.conclusion != "success") | .name')
if [ -n "$unsuccessful" ]; then
    echo "Run $run did not run every job."
    exit 1
fi
echo "Run $run of the pull request passed on these files."
