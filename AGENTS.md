# AGENTS.md

Redlink is an independent, modern Doom source port and game engine written in Rust.

Primary goal: implementing the feature set of 1993 first-person shooter Doom. Ideally, as time goes on, extend this to other IWADs.

Secondary goal: compatibility with the advanced feature set commonly supported by modern Doom source ports. This is a very ambitious, long-term vision only, and is not meant to hinder the development of more fundamental or urgent needs.

Redlink aims to be very performant. GPU optimizations are strongly warranted; follow the "Performance" section of `docs/engineering-standards.md`.

Reproduction of historical engine quirks and limitations is preferred but not strived for.
Historical demo playback is not a goal: the owner dropped it on 2026-12-29. Work on advanced features may proceed
without making their completion a condition of `v1.0.0`.

Full-on compatibility with every IWAD is in order of preference as the order of their release date. Strife compatibility has the lowest preference.

## Code style

- Add implementation comments only where the code needs explanation. Keep them brief.
- Write public rustdoc for callers, including contracts and examples. Follow the
  [Rust library API guidelines](docs/rust-api-guidelines.md) for definitions, resources,
  engine, render and scene.
- Do not use emoji.
- Mark each kept quirk of the original with a `// QUIRK:` comment. See
  [Reproducing original behavior](docs/engineering-standards.md#reproducing-original-behavior).

For Rust code quality and conventions, follow [Lints and code quality](docs/engineering-standards.md#lints-and-code-quality).

When practical, mirror the layout and interaction patterns of the original game or application being reproduced. Inspect its source or a reliable reference when available, and keep the same visual hierarchy and spatial relationships unless the platform requires an adaptation.

Every graphical feature MUST also work in 16:9 (and other wide aspect ratios). The original's 4:3, 320 by 200 layout is
only the baseline: design and check each screen, menu, HUD element, picture and effect for wide screens too. See
[Screen aspect](docs/engineering-standards.md#screen-aspect).

Switching screens MUST never show a black frame or the previous screen in between: the first frame after a switch
shows the new screen or the melt into it. See [Screen transitions](docs/engineering-standards.md#screen-transitions).

Nothing MAY stop, slow or skip animation or any other simulation: not a power, a cheat, a view or a display setting.
Only an open menu, the screen melt and a developer switch made for it do. Accessibility settings may change how
something is drawn, never whether it runs. See
[Simulation never stops](docs/engineering-standards.md#simulation-never-stops).

Never invent a check, limit or error that the original does not have. Before adding one that refuses a map or
blocks play, name the original routine that does it; if there is none, leave it out. See
[Reproducing original behavior](docs/engineering-standards.md#reproducing-original-behavior).

## Stale documentation

Correct documentation affected by a change in the same commit. Record unrelated
findings in the [documentation maintenance queue](docs/TODO.md#documentation-maintenance).
Follow [Keeping documents true](docs/engineering-standards.md#keeping-documents-true).

## Configuration file

When a change adds, renames or removes a setting the configuration file keeps, update
`docs/redlink.cfg.example` in the same commit: every setting, at its default, with a short comment.

## Data and logic separation

Keep data separate from behavior. Do not embed substantial or externally
defined datasets in UI, renderer, or control-flow code. Store such data in an
appropriate data source, retain its provenance, and keep resource resolution
and override policy in the responsible data layer.

Read and follow `docs/00_START.md` before undertaking any work on Redlink. Consult additional project instruction and architecture documents linked from there when relevant to the task.

## Terminology

Use the [glossary](docs/glossary.md) in code, documentation and commit messages
for Doom and source-port terms, compatibility concepts and important architectural
concepts shared across Redlink. Add missing terms before using them. Cite the
source or community usage for established terms. Ordinary programming vocabulary
and local implementation details need no entry. If existing code uses a different
name for a covered concept, rename it in a dedicated mechanical commit or park
the rename in `docs/TODO.md`.

Keep Redlink's own terms apart from classic Doom terms and consensus
source-port and compatibility terms: the glossary keeps them in separate parts.
Never name a Redlink concept with a classic or community term, nor the
reverse.

## Developer tools and player options

Developer tools live only in `redlink-devtools`, behind the app's optional
`devtools` feature. The classic player options (`-iwad`, `-file`, `-warp` and
the others listed in [Developer tools and the
app](docs/engineering-standards.md#developer-tools-and-the-app)) live in the
`redlink` app. Moving, renaming or gating one needs a very serious
justification and the owner's approval first: ask, and never route around this
rule.

## Commits

Agents MUST follow the commit-size rules in
`docs/engineering-standards.md` ("Commit size") and this workflow:

1. **Stage by default.** The project owner reviews every staged change.
   Agents may commit only after the owner has reviewed that commit and
   explicitly approved it. Approval does not carry over to later commits.
2. **Plan before coding.** For any task likely to exceed one commit, state
   the planned commit series (one concern and rough size per commit) before
   writing code. Follow the [commit shape rules](docs/engineering-standards.md#shape-of-a-commit)
   when grouping related work.
3. **Version-step commits come last.** Every version series MUST end with a
   dedicated version-step commit after all feature, fix and documentation
   commits for that milestone. It updates the workspace version, lockfile,
   user-facing version display and dated changelog entry. Its commit message
   MUST contain only the target version (for example, `v0.1.0`), with no
   prefix or body.
4. **Use tags, not GitHub Releases.** Every version-step commit receives a
   matching Git tag (`vX.Y.Z`). The owner creates the tag after the commit.
   Do not create GitHub Release entries. Tags must not be pushed without
   explicit owner direction.
5. **Stop at every commit boundary.** When a planned commit is complete, or
   uncommitted production LOC approaches the 800-line work-in-progress
   budget, stop implementing. Then:
   1. Stage exactly that commit. Use `git update-index --cacheinfo` to stage
      a file's intermediate content when a file belongs to several commits;
      never modify the working tree to do so.
   2. Report the staged LOC per bucket (production, test, documentation)
      and the number of files, from `cargo xtask commit-size` with the
      planned `--subject`.
   3. Verify the staged snapshot in isolation with
      `cargo xtask check --staged`.
   4. Hand over a commit message with a subject at most 72 characters,
      following the impact-prefix and mechanical-operation rules in
      [Shape of a commit](docs/engineering-standards.md#shape-of-a-commit).
      The prefix identifies the affected subsystem within the crate, such as
      `resources/audio`, rather than only naming the crate. Cross-crate work
      uses the shared subsystem name.
      The version-step subject remains the exact target version. Include the
      reason when production staged LOC exceeds 300.
   5. Wait for the owner to confirm the commit before staging or
      implementing the next one.
6. **Never split after the fact as a substitute for planning.** If a change
   has grown past the limits, say so, propose the split, and get agreement
   before restaging.

## Changelog maintenance

We maintain a changelog in `CHANGELOG.md`. Agents MUST update
the current `Unreleased` section when they complete meaningful changelog-worthy work,
including features, bug fixes and architecture changes. Prioritize
user-visible changes such as documented public API changes, significant bug
fixes and new functionality.

Do not defer entries until a version step. Keep the draft concise and revise it
as the work grows; replace smaller entries when a broader summary is more
useful. Do not rewrite committed version entries except to correct factual
errors. If it is unclear whether work belongs in the changelog or how to
describe it, ask the project owner.

Follow `docs/versioning/changelog-policy.md`.

For historical version dates and LOC changes, use only
`docs/versioning/versions.md`. Do not reconstruct or source those facts from
Git history, tags, or the changelog. Add one row to that register during every
version step, using the milestone date and the bundled version LOC diff
workflow.

## Scope control

Agents MUST keep each task within its requested outcome. Park optional
adjacent features and cleanup in `docs/TODO.md`; expand scope only when
necessary to deliver the requested result or when the owner directs it.
Follow the [v1.0.0 acceptance criteria](docs/engineering-standards.md#v100-acceptance-criteria).
Development remains open unless the owner explicitly freezes a series. Until
`v1.0.0`, only the owner may expand the supported build targets. Fixes for
existing targets remain in scope. Publication requires a separate owner decision.

## Iterative debugging workflow

Where applicable, use a tight evidence-based loop: establish a baseline diagnostic, make one coherent change, run the narrowest headless check for the changed subsystem, inspect its structured output, and only then make the next change. Where applicable, do not repeatedly change code based only on intuition or compile/test success; compare each iteration against the last measured result and continue until the relevant diagnostic reaches its target.

Run the full `cargo xtask check` after the narrow check is green.

[Verification methodology](docs/verification.md) describes which check proves which claim, and how to run and report it.

## Temporary measures

Debug switches, environment-variable hooks, dump code and scratch edits are for
investigation only. Never stage or commit them. Keep them few and in known places, and
remove them before staging. Search the diff for them before every `git add`.

## Resolving ambiguity

Use the owner's instructions, architecture and coding rules to settle choices
where possible. If an unresolved choice affects a consequential design decision,
externally observable behavior or something expensive to reverse, ask the owner
a focused question. Explain the viable options and their practical consequences.
Continue independent work while waiting for the answer.

Resolve other small, reversible implementation choices autonomously. Explain
material assumptions in the handover. Explicit approval requirements still apply.
