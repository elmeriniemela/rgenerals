use crate::{Sim, json, timed};
use rsage_assets::{Error, Result};
use std::time::Instant;

#[derive(serde::Serialize)]
struct AttackFrame {
    tick: u32,
    states: Vec<rsage_sim::attack::Snapshot>,
}

#[derive(serde::Serialize)]
struct AiFrame {
    tick: u32,
    objects: Vec<rsage_scenario::AiView>,
}

#[derive(serde::Serialize)]
struct SchedulerFrame {
    tick: u32,
    scheduler: rsage_sim::scheduler::Scheduler,
}

// Keep new fractional coordinates/query data typed: json! widens f32 to f64.
#[derive(serde::Serialize)]
struct RunReport<'a> {
    #[serde(flatten)]
    report: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    templates: Option<&'a [rsage_sim::objects::ThingTemplate]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_refs: Option<&'a [rsage_sim::objects::ModuleRef]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conditions: Option<Vec<rsage_sim::objects::Conditions>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tick_conditions: Option<Vec<rsage_scenario::ConditionFrame>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    messages: Option<&'a [rsage_sim::objects::MessageRecord]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ai: Option<Vec<rsage_scenario::AiView>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tick_ai: Option<Vec<AiFrame>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    boundaries: Option<&'a [rsage_sim::objects::Boundary]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    terrain: Option<rsage_scenario::terrain::Report>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tick_terrain: Vec<rsage_scenario::terrain::Frame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    partition: Option<rsage_sim::partition::Report>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tick_partition: Vec<rsage_sim::partition::Frame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    physics: Option<rsage_sim::physics::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    construction: Option<&'a rsage_sim::construction::Report>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tick_physics: Vec<rsage_sim::physics::Frame>,
    /// Pathfinder cells changed by object footprints: (cell, obstacle ID, type | pinched << 4).
    #[serde(skip_serializing_if = "Option::is_none")]
    obstacles: Option<Vec<([i32; 2], u32, u8)>>,
    positions: Option<&'a [[f32; 3]]>,
    range_queries: Option<Vec<rsage_sim::geometry::Query>>,
    review: &'a str,
    expectations: &'a [rsage_scenario::expect::Outcome],
    #[serde(skip_serializing_if = "<[ObservationRow]>::is_empty")]
    observations: &'a [ObservationRow],
}

pub fn run(
    command: Sim,
    as_json: bool,
    timings: bool,
    session: &mut rsage_scenario::Session,
) -> Result<bool> {
    if let Sim::Factory { profile, frames } = &command {
        let report = timed(timings, "sim.factory", || {
            rsage_scenario::factory_report(session.mount(profile)?, *frames)
        })?;
        if as_json {
            json(&report)?;
        } else {
            let stubs = report.modules.values().filter(|c| c[1] > 0).count();
            println!(
                "{} templates -> {} objects, {} update modules; {} module types ({} with stubs); {} stub updates in {} frames; checksum {:08x}",
                report.templates,
                report.objects,
                report.update_modules,
                report.modules.len(),
                stubs,
                report.stub_updates,
                report.frames,
                report.checksum
            );
            for (name, error) in &report.failures {
                println!("FAILED {name}: {error}");
            }
        }
        return Ok(report.failures.is_empty());
    }
    let (profile_path, scenario_path) = match &command {
        Sim::Run {
            profile, scenario, ..
        }
        | Sim::Bench {
            profile, scenario, ..
        } => (profile, scenario),
        Sim::Factory { .. } => unreachable!(),
    };
    let rsage_scenario::Prepared {
        scenario,
        initial,
        fingerprint,
        templates,
        review,
        expect,
        ..
    } = timed(timings, "sim.prepare", || {
        rsage_scenario::load_with_vfs(session.mount(profile_path)?, scenario_path)
    })?;
    match command {
        Sim::Run {
            trace,
            observe,
            only_fail,
            notes,
            ..
        } => {
            if let Some(o) = &observe
                && (initial.core().is_none() || o.ticks.iter().any(|&t| t > scenario.tick_limit))
            {
                return Err(Error(
                    "--observe requires a schema-2 world and ticks within tick_limit".into(),
                ));
            }
            let mut world = initial;
            let mut events = vec![];
            let mut checksums = vec![];
            let mut attack_trace = vec![];
            let mut scheduler_trace = vec![];
            let mut condition_trace = vec![];
            let mut ai_trace = vec![];
            let mut terrain_trace = vec![];
            let mut partition_trace = vec![];
            let mut physics_trace = vec![];
            let mut observations = vec![];
            let mut shots = 0_u32;
            let mut checker = rsage_scenario::expect::Checker::new(&expect);
            timed(timings, "sim.ticks", || {
                for _ in 0..scenario.tick_limit {
                    world.step(|event| {
                        shots += 1;
                        if trace {
                            events.push(event);
                        }
                    });
                    checker.observe(&world);
                    if let Some(o) = &observe
                        && o.ticks.contains(&world.tick())
                    {
                        for &object in &o.objects {
                            observations.push(ObservationRow {
                                tick: world.tick(),
                                object,
                                observed: rsage_scenario::expect::describe(&world, object),
                            });
                        }
                    }
                    if trace {
                        if let Some(report) = world.physics_report() {
                            physics_trace.push(rsage_sim::physics::Frame {
                                tick: world.tick(),
                                report,
                            });
                        }
                        if let Some(report) = world.partition_report() {
                            partition_trace.push(rsage_sim::partition::Frame {
                                tick: world.tick(),
                                report,
                            });
                        }
                        if let Some(report) = world.terrain_report() {
                            terrain_trace.push(rsage_scenario::terrain::Frame {
                                tick: world.tick(),
                                report,
                            });
                        }
                        if let Some(objects) = world.ai_views() {
                            ai_trace.push(AiFrame {
                                tick: world.tick(),
                                objects,
                            });
                        }
                        if let Some(objects) = world.conditions() {
                            condition_trace.push(rsage_scenario::ConditionFrame {
                                tick: world.tick(),
                                objects,
                            });
                        }
                        if let Some(scheduler) = world.scheduler() {
                            scheduler_trace.push(SchedulerFrame {
                                tick: world.tick() - 1,
                                scheduler: scheduler.clone(),
                            });
                        }
                        checksums.push(world.checksum());
                        if let Some(states) = world.attack_states() {
                            attack_trace.push(AttackFrame {
                                tick: world.tick() - 1,
                                states,
                            });
                        }
                    }
                }
                Ok(())
            })?;
            let assertions: Vec<_> = scenario
                .assertions
                .iter()
                .map(|a| serde_json::json!({"assertion": a, "passed": world.check_assertion(a)}))
                .collect();
            let passed =
                scenario.assertions.iter().all(|a| world.check_assertion(a)) && checker.passed();
            if as_json {
                json(&RunReport {
                    report: serde_json::json!({
                        "schema_version": 1, "engine_version": env!("CARGO_PKG_VERSION"),
                        "build": {"debug_assertions": cfg!(debug_assertions), "os": std::env::consts::OS, "arch": std::env::consts::ARCH},
                        "scope": scenario.scope, "rules": scenario.rules,
                        "evidence": "source-derived scoped simulation; stock executable unverified",
                        "content_fingerprint": fingerprint, "seed": scenario.seed,
                        "logic_hz": rsage_compat::LOGIC_FRAMES_PER_SECOND,
                        "termination": "tick_limit", "ticks": world.tick(),
                        "checksum_schema": world.checksum_schema(), "checksum": world.checksum(),
                        "definitions": world.definitions(), "actors": world.actors(),
                        "commands": world.commands(), "random": world.random(),
                        "attack_states": world.attack_states(),
                        "scheduler": world.scheduler(),
                        "shots": shots, "assertions": assertions, "passed": passed,
                        "trace_enabled": trace, "events": events, "tick_checksums": checksums,
                        "tick_attack_states": attack_trace,
                        "tick_schedulers": scheduler_trace,
                    }),
                    templates: world.module_refs().map(|_| templates.as_ref()),
                    module_refs: world.module_refs(),
                    conditions: world.conditions(),
                    tick_conditions: world.module_refs().map(|_| condition_trace),
                    messages: world.core().map(|c| c.messages()),
                    ai: world.ai_views(),
                    tick_ai: world.core().filter(|_| trace).map(|_| ai_trace),
                    boundaries: world.core().map(|c| c.boundaries()),
                    terrain: world.terrain_report(),
                    tick_terrain: terrain_trace,
                    partition: world.partition_report(),
                    tick_partition: partition_trace,
                    physics: world.physics_report(),
                    construction: world.core().and_then(|c| c.construction_report()),
                    tick_physics: physics_trace,
                    obstacles: world
                        .core()
                        .and_then(|c| c.pathfinder())
                        .map(|f| f.obstacles()),
                    positions: world.positions(),
                    range_queries: world.range_queries(),
                    review: &review,
                    expectations: &checker.outcomes,
                    observations: &observations,
                })?;
            } else {
                println!(
                    "{}: {} ticks, {shots} shots, checksum {:08x}",
                    scenario.scope,
                    world.tick(),
                    world.checksum()
                );
                if !review.is_empty() {
                    println!("Review: {review}");
                }
                for a in world.actors().iter().filter(|a| a.player < 1000) {
                    println!(
                        "Actor {}: health {}, shots {}, death tick {:?}",
                        a.id, a.health, a.shots, a.death_tick
                    );
                }
                for row in &observations {
                    println!("tick {} object {}: {}", row.tick, row.object, row.observed);
                }
                if notes && let Some(core) = world.core() {
                    for b in core.boundaries() {
                        println!("NOTE tick {} object {}: {}", b.tick, b.object, b.note);
                    }
                }
                for o in &checker.outcomes {
                    if (only_fail || observe.is_some()) && o.passed == Some(true) {
                        continue;
                    }
                    let e = &o.expectation;
                    println!(
                        "{} tick {} object {}: {} [{}]",
                        match o.passed {
                            Some(true) => "PASS",
                            Some(false) => "FAIL",
                            None => "NOT REACHED",
                        },
                        e.tick,
                        e.object,
                        e.see,
                        o.observed
                    );
                }
                println!(
                    "Assertions and expectations: {}. Full-unit gameplay remains unsupported.",
                    if passed { "PASS" } else { "FAIL" }
                );
            }
            Ok(passed)
        }
        Sim::Bench {
            warmup, repeats, ..
        } => {
            if repeats == 0
                || repeats > 1000
                || warmup > 100
                || u64::from(scenario.tick_limit) * u64::from(repeats + warmup) > 2_000_000
            {
                return Err(Error(
                    "benchmark requires 1..=1000 repeats, <=100 warmups and <=2000000 total ticks"
                        .into(),
                ));
            }
            for _ in 0..warmup {
                let mut world = initial.clone();
                for _ in 0..scenario.tick_limit {
                    world.step(|_| {});
                }
                std::hint::black_box(world.checksum());
            }
            let mut latencies = Vec::new();
            let mut expected = None;
            let mut passed = true;
            let start = Instant::now();
            for _ in 0..repeats {
                let mut world = initial.clone();
                for _ in 0..scenario.tick_limit {
                    let tick_start = Instant::now();
                    world.step(|_| {});
                    latencies.push(tick_start.elapsed().as_nanos() as u64);
                }
                let checksum = world.checksum();
                if expected.is_some_and(|v| v != checksum) {
                    return Err(Error("benchmark repeats diverged".into()));
                }
                expected = Some(checksum);
                passed &= scenario.assertions.iter().all(|a| world.check_assertion(a));
            }
            let elapsed_ns = start.elapsed().as_nanos();
            latencies.sort_unstable();
            let percentile = |p: usize| latencies[((latencies.len() - 1) * p) / 100];
            let report = serde_json::json!({"scope": scenario.scope,
                "engine_version": env!("CARGO_PKG_VERSION"),
                    "build": {"debug_assertions": cfg!(debug_assertions), "os": std::env::consts::OS, "arch": std::env::consts::ARCH}, "rules": scenario.rules,
                "content_fingerprint": fingerprint, "seed": scenario.seed,
                "warmup_runs": warmup, "repeats": repeats, "ticks_per_repeat": scenario.tick_limit,
                "total_measured_ticks": latencies.len(), "elapsed_ns": elapsed_ns,
                "tick_ns": {"p50": percentile(50), "p95": percentile(95), "p99": percentile(99), "max": latencies.last()},
                "checksum": expected, "assertions_passed": passed,
                "measurement": "host Instant per step; includes timer/sink overhead; excludes asset load, tracing, and percentile sorting"});
            if as_json {
                json(&report)?;
            } else {
                println!(
                    "{} repeats, {} ticks each; p50 {} ns, p99 {} ns; checksum {:08x}",
                    repeats,
                    scenario.tick_limit,
                    percentile(50),
                    percentile(99),
                    expected.unwrap()
                );
            }
            Ok(passed)
        }
        Sim::Factory { .. } => unreachable!(),
    }
}

#[derive(Debug, Clone)]
pub struct Observation {
    objects: Vec<u32>,
    ticks: Vec<u32>,
}
#[derive(serde::Serialize)]
struct ObservationRow {
    tick: u32,
    object: u32,
    observed: String,
}
pub fn parse_observe(input: &str) -> std::result::Result<Observation, String> {
    let (objects, ticks) = input.split_once('@').ok_or("expected OBJECTS@TICKS")?;
    let list = |s: &str| -> std::result::Result<Vec<u32>, String> {
        let mut values = s
            .split(',')
            .map(|v| {
                v.parse::<u32>()
                    .ok()
                    .filter(|&v| v > 0)
                    .ok_or_else(|| "IDs and ticks must be positive integers".to_string())
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        values.sort_unstable();
        values.dedup();
        Ok(values)
    };
    let objects = list(objects)?;
    let ticks = list(ticks)?;
    if objects.len().saturating_mul(ticks.len()) > 10000 {
        return Err("at most 10000 observation rows allowed".into());
    }
    Ok(Observation { objects, ticks })
}
