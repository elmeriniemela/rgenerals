# Next: scripted letterbox and black-and-white views

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Port the related cinematic presentation actions for letterbox and black-and-white
views through the active client path. Trace transitions, interruption and control
bar behavior in the original before extending the renderer.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Stock letterbox actions hide/show the control bar and animate the original bars.
  Black-and-white actions apply and release the original view filter with their
  frame-based fade. Preserve transition replacement and update order; keep client
  timing outside simulation and remaining unsupported filters explicit.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c),
  [SCRIPTS](SCRIPTS.md#faction-script-calls), [VIEWER](VIEWER.md#stock-interface)
  and [WORKFLOW](WORKFLOW.md#verification).
- Scenario action decoding, script presentation requests, viewer scene composition
  and renderer; original `ScriptActions::doLetterBoxMode`, `doBlackWhiteMode`,
  `W3DDisplay::enableLetterBox`, letterbox drawing and W3DView view-filter/fade
  updates via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover transition timing, replacement,
  begin/end behavior and control bar effects. Local integration inventories and
  decodes the installed maps' actions headlessly. Relevant exact tests, formatting
  and Clippy pass. No graphical checks or copied stock assets.
