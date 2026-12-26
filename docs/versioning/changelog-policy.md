# Changelog policy

The changelog is a permanent project record, but it is not a transcript of
every commit. Keep an `Unreleased` section current with meaningful completed
work. When an agent judges that a feature, bug fix, architecture change or
similar result belongs in the changelog, the agent must record it as part of
that task instead of leaving the update for the owner or a later milestone.
Routine implementation details do not each need an entry.

Agents decide whether completed work is meaningful enough to record, using the
scope rules below. The project owner decides when a milestone is cut and
whether it is private or public. Version numbers, dates and publication status
must not be inferred from implementation progress alone. Every version step
receives a Git tag, but tags are not pushed or published without explicit
owner direction.

Each version series ends with a dedicated version-step commit after its
feature, fix and documentation commits. That final commit updates the version
metadata, lockfile, user-facing version display and dated changelog entry. Its
commit message is only the target version (for example, `v0.1.0`). The owner
tags that commit with the matching `vX.Y.Z` name. Redlink uses
version tags instead of GitHub Release entries.

During each version step, add a row to the authoritative
[version history](versions.md), including the milestone date and LOC diff
against the previous version boundary. Use the bundled `version-loc-diff`
workflow to measure the diff. For `v0.0.1`, use an empty repository baseline.
Do not revise historical rows except to correct a factual error.

## Ongoing changelog edits

Treat the current `Unreleased` text as a living summary, not an append-only
list. As the work grows, agents may combine, rewrite or remove earlier entries
when a broader feature or fix makes the smaller description redundant or less
useful. Keep the final wording factual and representative of the whole change.
Do not rewrite committed version entries except to correct a factual error.
Removing an entry is allowed only when another entry already covers that fix.

## Version entry format

Every completed version uses this opening:

```markdown
## v[major].[minor].[patch]

Released on [date].

[Short summary.]
```

The date is the milestone date even when the milestone remains private. Keep
the summary short. Use only the categories that carry meaningful information,
normally `Features`, `Fixed bugs`, `Architecture` and `Breaking changes`.
Another focused category, such as `Known limitations`, is appropriate when it
materially qualifies the milestone.

## Size limit

This limit is for the intense development before publication. When the project becomes public, the owner decides again
whether to keep, raise or remove it. Until then it applies.

- A version has at most 600 words, including its summary but not counting headings, `Fixed bugs` and
  `Breaking changes`.
- A bullet has at most 40 words, in every category.

`Unreleased` may exceed the version limit between version steps. Prefer extending or merging a related entry to adding
another. Before the version-step commit, count the words of the draft and trim it to the limit:

```sh
awk -v v=Unreleased '/^## /{on=($2==v); skip=0; next} /^### /{skip=/Fixed bugs|Breaking changes/; next} on&&!skip{n+=NF} END{print n+0}' CHANGELOG.md
```

Merge the entries of one area first, then cut detail that the documentation already has. Never drop a bug fix, a
breaking change or an important limitation to meet the limit. If a version needs more words, say why in the handover;
the owner decides.

The limits apply to versions after `v0.12.0`. Earlier entries are never shortened to meet them.

## Older versions

`CHANGELOG.md` keeps `Unreleased` and the two newest minor series, each with its patches. A version step that starts a
new minor series moves the oldest one to the top of the [changelog history](changelog-history.md) and updates the
version named under `Older versions`: `v0.13.0` moves `v0.11.0`, for example. Moved entries change only where a link
needs a new target, or to correct a factual error.

Old history never goes at the repository root.

## Diff scope

Summaries describe code changes since the previous version boundary of the same
scope:

- A patch version compares against the previous patch in the same major/minor
  line.
- A minor version compares against the previous minor boundary in the same
  major line, incorporating notable intervening patch work without repeating
  every patch detail.
- A major version compares against the previous major boundary, incorporating
  only the significant changes across its minor and patch releases.

When no earlier boundary of that scope exists, use the nearest applicable
version boundary or the beginning of the project. Determine the entry from the
complete relevant Git diff and history, not from memory or only the latest
commit subjects.

Changelog text must remain factual and must not overstate compatibility,
performance, completeness or release readiness. Organize the relevant diff for
a reader rather than copying commit subjects. Important limitations belong in
the same entry as the capability they qualify.

At a version step, move the `Unreleased` draft into the dated version entry and
create a fresh `Unreleased` heading at the top for subsequent work. The owner
still chooses version numbers, milestone dates and publication status; agents
maintain changelog content between those decisions.

A version step never drops a factual bug fix. Every `Fixed bugs` entry in the `Unreleased` draft moves into the dated
version entry. Entries may be merged or reworded, but each fix must stay recognisable. The diff-scope summaries above
shorten features and architecture work, not fixed bugs.
