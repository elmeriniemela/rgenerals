use crate::{Sim, json};
use rsage_assets::Result;

pub fn run(command: Sim, as_json: bool, session: &mut rsage_scenario::Session) -> Result<bool> {
    match command {
        Sim::Factory { profile, frames } => {
            let report = rsage_scenario::factory_report(session.mount(&profile)?, frames)?;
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
            Ok(report.failures.is_empty())
        }
        Sim::Run {
            profile,
            scenario,
            notes,
        } => {
            let rsage_scenario::Prepared {
                scenario, initial, ..
            } = rsage_scenario::load_with_vfs(session.mount(&profile)?, &scenario)?;
            let mut world = initial;
            let mut shots = 0_u32;
            for _ in 0..scenario.tick_limit {
                world.step(|_| shots += 1);
            }
            let passed = scenario.assertions.iter().all(|a| world.check_assertion(a));
            if as_json {
                json(&serde_json::json!({
                    "ticks": world.tick(), "checksum": world.checksum(), "shots": shots,
                    "actors": world.actors(), "random": world.random(),
                    "messages": world.core().messages(),
                    "boundaries": world.core().boundaries(), "passed": passed,
                }))?;
            } else {
                println!(
                    "{}: {} ticks, {shots} shots, checksum {:08x}",
                    scenario.scope,
                    world.tick(),
                    world.checksum()
                );
                for a in world.actors().iter().filter(|a| a.player < 1000) {
                    println!(
                        "Actor {}: health {}, shots {}, death tick {:?}",
                        a.id, a.health, a.shots, a.death_tick
                    );
                }
                if notes {
                    for b in world.core().boundaries() {
                        println!("NOTE tick {} object {}: {}", b.tick, b.object, b.note);
                    }
                }
                println!("Assertions: {}", if passed { "PASS" } else { "FAIL" });
            }
            Ok(passed)
        }
    }
}
