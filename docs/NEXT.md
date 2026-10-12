# Next task: USA base expansion by dozer (milestone 5)

Construction ([CONSTRUCTION](CONSTRUCTION.md)), Chinook flight
([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)), supply gathering ([SUPPLY](SUPPLY.md))
and unit production ([PRODUCTION](PRODUCTION.md)) are implemented, but only the dozer's
first power plant is buildable. [STATUS](STATUS.md) indexes capabilities;
[PARITY](PARITY.md) owns coverage; [UAT](UAT.md) owns user review.

## Outcome

One recorded USA game from a dozer, a power plant and starting money: the dozer builds a
barracks, a supply center near (but not on) supplies and a war factory, each completed
structure becomes a working producer or dock, and the new buildings produce a Ranger and a
Humvee and a Chinook that starts gathering. Completion hooks matter: `SupplyCenterCreate::
onBuildComplete` registers the center with the supply managers, producers get their queue.

## Active contract

- Retain [host-independent yaw rounding](LOCOMOTOR.md) and exact source-vector checks.
- Trace `BuildAssistant::isLocationLegalToBuild` for `CANNOT_BUILD_NEAR_SUPPLIES` and
  `isPossibleToMakeUnit`/prerequisite handling, `DozerAIUpdate` completion, and
  `Object::onBuildComplete` create modules before editing: predicates, transitions,
  accounting and cleanup. Reuse [CONSTRUCTION](CONSTRUCTION.md) and
  [PRODUCTION](PRODUCTION.md); do not copy them.
- Preserve update order, arithmetic and random draws. State unsupported upgrades, science
  prerequisites, non-box structures, rubble and bibs explicitly; use stock USA data.
- Expose build progress, money, power, queues and produced units in recorded scenarios
  with expectations through the existing CLI/viewer, without new viewer modes.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D31 and construction decisions.
- [SOURCE_INDEX](SOURCE_INDEX.md) construction and production rows, stock barracks,
  supply center and war factory definitions.

## Acceptance

- Finish focused cases before full checks: supply-adjacent placement rejection, missing
  prerequisites (war factory needs the supply center), insufficient money, a completed
  center gathering from the first Chinook, simultaneous builds, and cancellation.
- Use synthetic state tests and a stock-data scenario; verify deterministic replay and
  headless CLI/viewer agreement.
- Full installed-content acceptance and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); add new visual checks to [UAT](UAT.md).
