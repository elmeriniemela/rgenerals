# Profiling

Build optimized code with debug symbols:

```bash
cargo build --profile profiling --locked
./target/profiling/rsage --timings assets audit \
  --generals assets/Generals --zero-hour assets/ZeroHour
```

`--timings` emits one JSON line per coarse phase on stderr. It never changes the
JSON or raw-file payload on stdout. Current phases cover audit, verified mounting,
INI processing, primitive verification, shared profile/scenario preparation (`sim.prepare`) and simulation ticks.
Preparation includes verified mounting and typed definition loading. There is no per-object instrumentation yet.

For readable Linux sampling call stacks, build in a separate target directory so
the instrumentation settings do not mix with ordinary release artifacts:

```bash
CARGO_TARGET_DIR=target/frame-pointers RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build --profile profiling --locked
perf record -g --call-graph fp -- \
  ./target/frame-pointers/profiling/rsage assets audit \
  --generals assets/Generals --zero-hour assets/ZeroHour
perf report
```

Install `perf` manually on Arch if needed (`sudo pacman -Syu --needed perf`).
Use the system's permitted profiling configuration; no setup script changes system
settings. This sampling command is a documented workflow, not a verified hardware
profiling result for this machine.

Asset audits include hashing/I/O and are not simulation benchmarks. The probe now
has exact-tick benchmarks:

```bash
./target/release/rsage --json sim bench --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json --warmup 2 --repeats 100
```

Each warmup/repeat clones the initial world, including RNG and commands. Measured
runs execute the scenario's full tick limit and check assertions/final checksum.
Reports contain per-tick p50/p95/p99/max, repeat count, seed and content/engine
identities. They exclude loading and sorting, but include per-step host timer/sink
overhead. The example includes idle ticks after death and is a two-actor micro
workload; its timings do not predict full-game performance. Traces/per-tick CRCs
are disabled in benchmarks. Limits bound total samples to two million ticks.
Run longer supported scenarios or more repeats for sampling; profiling builds
have symbols, and the frame-pointer/perf workflow above also applies to `sim bench`.
Hardware `perf` collection has not been verified here.

Keep timing results separate from outcomes/checksums; compare controlled workloads
and record instrumentation mode and overhead. GPU timing arrives with rendering.


The scheduler layer can be profiled with the same `sim bench` command using
`scenarios/ranger-scheduled-duel.json`. This includes resident heap maintenance
and aim/fire updates. Trace mode also collects heap snapshots outside the core;
keep it disabled when measuring simulation cost. Full AI sleep/module populations
remain absent, so this fixture does not establish full-game scheduler performance.


The viewer builds in the same profiling profile (`target/profiling/rsage-viewer`).
Use the CLI scenario benchmark to measure authoritative stepping without GPU/UI
cost. Viewer profiling includes host pacing, diagnostic text geometry and Vulkan
presentation. The initial renderer has no GPU timestamp or frame-time report yet;
its smoke-test rendered-frame count is functional evidence, not a performance
benchmark. Both hosts share read-only preparation and the same simulation core.

Terrain inspection adds the optional CLI `assets.map` timing phase. For example,
`rsage --timings assets map --profile artifacts/stock.json 'maps/tournament desert/tournament desert.map'`
separates map read/decode/hash work from profile/VFS setup. The viewer uploads the
height mesh once; camera updates write an 80-byte uniform each frame. Terrain has
no simulation tick cost. GPU/frame profiling remains future host work; use the
profiling build and system profiler to investigate load or camera/render stalls.

Model inspection adds `assets.model` for asset reads, dependency resolution and
base-pose building. The viewer uploads the posed model once into static GPU
buffers and draws it with the existing host camera/depth pass. No model loading,
bone updates or diagnostic rendering enter authoritative simulation ticks.
