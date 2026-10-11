# Profiling

Build optimized code with debug symbols:

```bash
cargo build --profile profiling --locked
./target/profiling/rsage --timings assets audit \
  --generals assets/Generals --zero-hour assets/ZeroHour
```

`--timings` emits one JSON line per coarse phase on stderr. It never changes the
JSON or raw-file payload on stdout. Current phases cover audit, verified mounting,
INI processing, and primitive verification. There is no per-object instrumentation
or simulation yet.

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

Asset audits include hashing/I/O and are not simulation benchmarks. Milestone 2
adds deterministic scenario benchmarks with explicit warmup and measured tick
windows, per-repeat initialization, percentiles, and content/build identities.
Keep timing results separate from outcomes/checksums; compare controlled workloads
and record instrumentation mode and overhead. GPU timing arrives with rendering.

