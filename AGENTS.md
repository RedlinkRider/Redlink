# AGENTS.md

Redlink is an independent, modern Doom source port and game engine written in Rust.

Primary goal: implementing the feature set of 1993 first-person shooter Doom. Ideally, as time goes on, extend this to other IWADs.

Secondary goal: compatibility with the advanced feature set commonly supported by modern Doom source ports. This is a very ambitious, long-term vision only, and is not meant to hinder the development of more fundamental or urgent needs.

Reproduction of historical engine quirks and limitations is preferred but not strived for. Demo playback compatibility is not intended.

Full-on compatibility with every IWAD is in order of preference as the order of their release date. Strife compatibility has the lowest preference.

Read and follow `docs/00_START.md` before undertaking any work on Redlink. Consult additional project instruction and architecture documents linked from there when relevant to the task.

## Iterative debugging workflow

Where applicable, use a tight evidence-based loop: establish a baseline diagnostic, make one coherent change, run the narrowest headless check for the changed subsystem, inspect its structured output, and only then make the next change. Where applicable, do not repeatedly change code based only on intuition or compile/test success; compare each iteration against the last measured result and continue until the relevant diagnostic reaches its target.

Run the full `cargo xtask check` after the narrow check is green.
