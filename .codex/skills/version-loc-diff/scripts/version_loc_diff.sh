#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'usage: %s <older-revision> [<newer-revision>]\n' "$0" >&2
}

format_count() {
    local value=$1
    local prefix=
    if [[ $value == -* ]]; then
        prefix=-
        value=${value#-}
    fi
    local grouped=
    while [[ ${#value} -gt 3 ]]; do
        grouped=",${value: -3}${grouped}"
        value=${value:0:${#value}-3}
    done
    printf '%s%s%s' "$prefix" "$value" "$grouped"
}

if (( $# < 1 || $# > 2 )); then
    usage
    exit 2
fi

if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    printf 'error: run this command inside a Git working tree\n' >&2
    exit 2
fi

older=$1
if ! git rev-parse --verify --quiet "${older}^{commit}" >/dev/null; then
    printf 'error: older revision does not resolve to a commit: %s\n' "$older" >&2
    exit 2
fi

if (( $# == 2 )); then
    newer=$2
    if ! git rev-parse --verify --quiet "${newer}^{commit}" >/dev/null; then
        printf 'error: newer revision does not resolve to a commit: %s\n' "$newer" >&2
        exit 2
    fi
    newer_label="\`${newer}\`"
    diff_args=("$older" "$newer")
    include_untracked=false
else
    newer_label='the current working tree'
    diff_args=("$older")
    include_untracked=true
fi

read -r additions deletions text_files binary_files < <(
    {
        git diff --numstat "${diff_args[@]}"
        if "$include_untracked"; then
            while IFS= read -r -d '' path; do
                git diff --no-index --numstat -- /dev/null "$path" ||
                    [[ $? -eq 1 ]]
            done < <(git ls-files --others --exclude-standard -z)
        fi
    } |
        awk '
            BEGIN { additions = 0; deletions = 0; text_files = 0; binary_files = 0 }
            $1 == "-" || $2 == "-" { binary_files++; next }
            { additions += $1; deletions += $2; text_files++ }
            END { printf "%d %d %d %d\n", additions, deletions, text_files, binary_files }
        '
)

churn=$((additions + deletions))
net=$((additions - deletions))
printf 'Between `%s` and %s:\n\n' "$older" "$newer_label"
printf -- '- **%s LOC changed**\n' "$(format_count "$churn")"
printf -- '- %s insertions\n' "$(format_count "$additions")"
printf -- '- %s deletions\n' "$(format_count "$deletions")"
printf -- '- Net growth: **%s lines**\n' "$(format_count "$net")"
printf -- '- %s text files changed, %s binary files\n' \
    "$(format_count "$text_files")" "$(format_count "$binary_files")"
