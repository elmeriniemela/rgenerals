# Next task: garrisoning buildings

Infantry ride and fire from transports ([TRANSPORT](TRANSPORT.md)), but cannot
garrison civilian buildings.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Rangers ordered into a garrisonable civilian building on Tournament Desert (a map
object) enter it, the building changes owner, and they shoot approaching enemies from
its fire points; evacuating returns them. Deliver a stock-data scenario with
expectations.

## Active contract

- Port `GarrisonContain` (fire points with `attemptBestFirePointPosition`, ownership
  changes, evacuation and damage to garrisons) literally or as explicit boundaries,
  reusing the transport contain path.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `GarrisonContain.cpp`, `OpenContain.cpp`; a stock garrisonable building on the map;
  [TRANSPORT](TRANSPORT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
