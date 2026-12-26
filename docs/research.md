# Redlink research findings

This index brings together investigations that can inform future Redlink work. Each linked record describes the revision or conditions it examined. Follow the subsystem architecture guides for current design.

To add a finding, link its record under the relevant topic. Keep the inspected revision, source references, measurement conditions, and open questions in the record. When later research revisits an earlier finding, link the records so readers can trace how the evidence changed.

## Cross-port compatibility

- [Doom Cross Port Collab](https://github.com/doom-cross-port-collab) is an external reference for Doom feature specifications and cross-port issue reports. Check its [issue tracker](https://github.com/doom-cross-port-collab/issue-tracker) for reproducible behavior differences when relevant to Redlink.

## Sky shading and draw order

A release build on Intel Tiger Lake GT1, Vulkan, 1280x720, rendered 32 fixed
views of Doom II MAP01 and MAP15. Each run warmed up once and measured three
rounds. The table gives approximate main-pass GPU milliseconds per view.
The headless run disabled interactive input. Screenshot readback and hashing
made wall time noisy, so the table uses GPU timestamps. Other machine activity
was not independently measured.

| Variant | MAP01 | MAP15 |
| --- | ---: | ---: |
| Baseline | 0.49 | 0.66 |
| Constant sky angle | 0.50 | 0.64 |
| Skip sky texture sample | 0.49 | 0.65 |
| Disable edge fade | 0.45 | 0.59 |
| All three disabled | 0.45 | 0.59 |
| Sky drawn last | 0.65 | 0.85 |

The component variants changed the picture and served only to estimate costs.
Their timings are not additive. Edge fade was the most promising target in
this experiment. Sky-last matched the baseline checksums on these views but
drew the scene twice and was slower. It can also reveal geometry behind sky
surfaces without a depth prepass, so the experiment does not establish
correctness for all maps. A fade shortcut showed no consistent improvement
and changed the combined checksum. No shader change was retained.

A later trial specialized the classic and dynamic sky fade to multiply by
the constant reciprocal of 28. Stretched skies retain their variable fade.
On RTX 3050 Ti, MAP15 main-pass time fell from about 1.96 to 1.92 ms over
32 fixed views. MAP01 was unchanged. Tiger Lake GT1 measurements varied
and did not show a reliable gain. All 32 MAP15 captures matched byte for
byte on the NVIDIA adapter. The result is limited to these workloads.
