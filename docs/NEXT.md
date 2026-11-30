# Next: remaining logic sounds

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals and
audio. [VIEWER](VIEWER.md#audio) lists sounds that are not ported. In skirmish, a GLA
tunnel's unload sound plays at the network's primary tunnel instead of the tunnel the
unit leaves. Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- Each tunnel plays its own unload sounds (`TunnelContain::onRemoving`'s
  `doUnloadSound`).
- The other skirmish-reachable sounds on that list play as the original's call
  sites do.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The VIEWER audio boundary list, `crates/rsage-viewer/src/sounds.rs`, and the
  original `TunnelContain.cpp` and `OpenContain.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name tests cover each newly played sound. Relevant unit tests, formatting
  and Clippy pass headlessly.
