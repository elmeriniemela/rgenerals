# Next: lockstep network core

Milestone 9 ([PLAN](PLAN.md#milestones)) comes first in the D22 order
([DECISIONS](DECISIONS.md)): its saves and replays are done, and LAN/direct-IP play
between rsage clients is not started. Port the original GameNetwork lockstep core:
the frame-delayed command exchange (ConnectionManager, FrameData, run-ahead), the
per-frame CRC exchange and the desync report, between rsage cores. Peers exchange
the same GameMessages the viewer records; the simulation stays free of network I/O.
Then milestone 8's campaign walkthroughs and 7a's source-derived AI landmarks follow.

## Outcome

- Two rsage peers, first in one process and then as two processes over UDP loopback,
  play a stock AI-versus-AI skirmish with identical checksums every frame; one peer
  runs a different build profile.
- A forced divergence is reported as a desync on the frame it happens.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#architecture), D25, D26, D32 and D37 in
  [DECISIONS](DECISIONS.md), [VIEWER](VIEWER.md#saves) and
  [WORKFLOW](WORKFLOW.md#verification).
- GameNetwork's ConnectionManager, FrameData, FrameDataManager, NetCommandList and
  GameLogic's CRC check under `assets/CnC_Generals_Zero_Hour/GeneralsMD/Code`.

## Acceptance

- Installed tests cover the in-process and two-process matches and the desync report;
  source-derived synthetic Rust tests cover the frame-delay and command ordering.
  Relevant exact tests, formatting and Clippy pass.
