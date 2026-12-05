# Crate upgrade guide

Use this workflow for direct and transitive crate upgrades. Scale verification
to the behavior Redlink relies on. A build helper may need only a clean build
and the workspace checks. A graphics backend also needs runtime checks on the
affected platforms.

## 1. Decide what the upgrade should accomplish

Record the locked version, candidate version, and reason for upgrading. A
specific bug fix, compatibility requirement, maintenance benefit, or needed
feature gives the review a concrete outcome to assess. If the upgrade addresses
a bug or performance problem, reproduce it or capture a measurement on the
current version so you can compare the candidate under the same conditions.
Record any existing check failures that could obscure the result.

## 2. Map upstream changes to Redlink

Read upstream release notes and migration guidance for the full version range.
Find the affected callers, enabled features, and target-specific dependencies.
For a transitive crate, trace which direct dependency brings it in. Cargo can
show the reverse dependency tree and the features that activate the crate.

```sh
cargo tree --locked -i <crate>
cargo tree --locked -e features -i <crate>
```

Use `<crate>@<version>` if the graph contains multiple versions. Add
`--target <target-triple>` when checking a platform-specific dependency.

Look beyond compile errors. Check for changed defaults, stricter validation,
different error behavior, altered file or wire formats, and changes to how
measurements are collected. Check the candidate's minimum supported Rust
version, target support, license, default features, and transitive dependencies
against the [dependency requirements](engineering-standards.md#dependencies-and-portability).

## 3. Keep the migration focused

Change the manifest where the version requirement or features need to change.
Resolve the candidate deliberately. For a lockfile-only upgrade within the
existing manifest constraints, target the package with
`cargo update -p <crate> --precise <version>`.

Inspect the manifest and lockfile diffs for unintended upgrades, duplicate
versions, feature changes, and dependency sources. Keep resolution changes
that are necessary for the candidate. Keep optional feature adoption and
unrelated fixes in separate commits. Follow the
[commit-size rules](engineering-standards.md#commit-size) when planning a
migration that needs multiple commits.

## 4. Verify the behavior the crate supports

Run the narrowest meaningful check first, then run `cargo xtask check` for the
workspace, including its dependency policy. For behavior that depends on a
driver, platform, external input, or existing data, exercise the affected path
with representative hardware or data. Record checks that skipped, targets
that were unavailable, and failures that reproduce on the baseline. Follow
the [required verification](engineering-standards.md#required-verification)
and [compatibility guidance](compatibility-status.md) when reporting results.

For example, a wgpu upgrade can compile while rejecting a shader pipeline at
runtime. Check actual pipeline creation and drawing, startup, resize,
presentation, and GPU readback on the affected backends. If the release
changes how GPU pass timestamps are recorded, compare frame times
independently of those timestamps using the same workload before and after.

## 5. Decide whether to land it

In the handover, state the version change, what Redlink gains, any meaningful
behavior or dependency changes, and the verification results. Land the
upgrade when the evidence covers the behavior Redlink relies on. For a
marginal improvement with significant unverified impact, record the missing
evidence or condition that would make the upgrade worth revisiting.
