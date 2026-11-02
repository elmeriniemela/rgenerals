# Sleepy-update scheduler

The original resident update heap orders every module update in the object world.
The schema-1 scheduled attack probes were removed (D33).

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

Commands run before module dispatch.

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

`--trace` buffers `tick_schedulers` outside the authoritative core; the final
`scheduler` is always inspectable in JSON.
