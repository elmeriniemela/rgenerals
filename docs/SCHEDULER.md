# Sleepy-update scheduler checkpoint

`scheduled_attack_probe_v1` composes the original resident update heap with the
existing aim/fire and weapon/body fixture. It is a third milestone 2 precursor.
Try either a single attacker or a mutual duel:

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-scheduled-attack.json
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json
./target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json --trace > artifacts/ranger-scheduled-duel-trace.json
./target/release/rsage --json sim bench --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json --repeats 100
```

The single-attacker fixture fires at frames 2, 6, 10, 32, 36, 40, and reaches
zero target health on frame 340. Registration during frame-zero setup defers
updates to frame 1; the first aim update then enters Fire, whose update occurs on
frame 2. The previous two probe scopes retain their frame-303/frame-339 results.

In the duel, actor 2 kills actor 1 on frame 340 and survives with health 5.
Both modules have the same priority: they alternate which one updates first as
rescheduling changes heap structure. With two equal-priority modules, firing on
frame 2 starts in reverse registration order. Reversing the scenario's actor list
reverses the survivor. This demonstrates the scheduler in a controlled fixture,
not a retail duel result. Actor storage stays sorted by ID; module registration
uses the scenario's declared actor order, an explicit privileged setup choice.

## Implemented source behavior

`rsage-sim::scheduler` owns stable module slots, packed priorities, heap indices,
resident heap order and the current update handle. Priorities use unsigned
`(min(frame, 0x3fffffff) << 2) | phase`; Initial, Physics, Normal and Final phases
are ordered before comparing equal-frame modules. Constructor priority is zero;
registration replaces a zero next-frame with `max(now, 1)` and packs its phase.
There is no actor-ID or insertion-sequence tie breaker. Equal parent/child values
do not swap, and equal children select the left child. Arbitrary erase replaces
the entry with the last and rebalances upward then downward. Normal dispatch
keeps the module resident and rebalances the root after assigning its next frame.

Wake requests preserve original rules: unchanged wake frames do nothing; self-wakes
while updating are ignored in favor of the update return; at `now > 0`, requesting
`now + 1` for a module already due at `now` preserves that due update. Requests
during object setup can change an unregistered module's priority. `getWakeFrame`
returns a relative delay with minimum one; AI `wakeUpNow` requests one only when
that delay is greater than one. Unsigned frame addition wraps before saturation.
Signed 32-bit update returns of zero or less use the original release fallback
of one frame.

Commands run before module dispatch. Every fixture module uses Normal phase and
returns a one-frame sleep, including inactive/dead fixture actors. There is one
module per actor, whose handle is its index in the sorted result `actors` array.
The actor list does not stand in for the original object's full Behavior module
construction/registration order. Full `AIUpdateInterface::update` and its sleep
calculation are not implemented. The fixture holds geometry/range/LOS valid and
still uses privileged Engage/Stop commands and loaded ammo. Dead actors remain
resident; normal death callbacks, disabled masks, pending-object destruction,
module creation/removal during callbacks and outer AI remain open.

The scheduler enforces source debug preconditions with assertions for invalid
handles, duplicate registration, past wake requests and unsupported mutation
inside an update. Empty heap remake/pop are safe no-ops. Stepping near the terminal
frame horizon is not a supported scenario; scenarios remain bounded to a million
frames. No clock, I/O or instrumentation enters the core scheduler.

## Evidence and inspection

`python3 tools/reference/scheduler.py --check` reproduces six script cases against
whole original heap/wake methods and selected registration/reschedule fragments.
Cases cover equality, phase order, erasure, re-registration, self-wake suppression,
due-now preservation, setup wakes, saturation, unsigned wake addition, nonpositive sleep returns, relative delays
and AI wake-up rules. Each operation compares heap order, packed priorities,
module indices, delays, current handle and selected update result.

The original optimized child rebalance forms pointers beyond the vector bounds.
The oracle selects the author's preserved index-based alternative in that same
method; Rust uses safe indices with the same comparisons/swaps. Source hashes and
compiler flags accompany the committed vectors. Lifetimes, list membership and
callback sleep values in the oracle are synthetic. These are source-derived
checks, not stock-executable verification. The integrated attack cadence is a
composition check against separately verified source layers.

`--trace` buffers `tick_schedulers` outside the authoritative core, alongside
attack snapshots, events and checksums; the final `scheduler` is always inspectable
in JSON. Default/benchmark runs avoid collecting snapshots. The SCH1 checksum
extension includes every module's priority, phase and heap index, heap order and
current handle. Scenario registration order also enters configuration identity.
Cloning/repeating a world preserves this state. Existing scope CRC layouts stay
unchanged. `tools/check_combat.py` checks supplied-data fixtures, trace/timing
invariance, benchmark resets and the duel assertions.

Next port controlled target geometry and the original attack legality/range/LOS
predicates, then normal player attack messages and outer AI callbacks/sleep rules.
Keep the fixture assumptions explicit until those providers exist. Complete death
selection/variance/effect RNG draws and kill/experience callbacks before closing
milestone 2; see [ATTACK.md](ATTACK.md).

Six source-derived scheduler cases compare 102 operation snapshots. The local
stock-data attack reaches zero health at tick 340 (checksum `0de7d213`); the duel
leaves actor 2 alive at health 5 (checksum `5b3a4104`). Traces, optional timings
and benchmark resets agree. These are scoped fixture outcomes, not retail combat.
