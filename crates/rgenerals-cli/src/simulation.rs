use crate::{Sim, json};
use rgenerals_assets::Result;

pub fn run(
    command: Sim,
    as_json: bool,
    install: &rgenerals_assets::install::Installation,
    session: &mut rgenerals_scenario::Session,
) -> Result<bool> {
    match command {
        Sim::Factory { frames } => {
            let report = rgenerals_scenario::factory_report(session.mount(install)?, frames)?;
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
        Sim::Run { scenario, notes } => {
            let rgenerals_scenario::Prepared {
                tick_limit,
                initial,
                ..
            } = rgenerals_scenario::load_with_vfs(session.mount(install)?, &scenario)?;
            let mut world = initial;
            let mut shots = 0_u32;
            for _ in 0..tick_limit {
                world.step(|_| shots += 1);
            }
            if as_json {
                json(&serde_json::json!({
                    "ticks": world.tick(), "checksum": world.checksum(), "shots": shots,
                    "actors": world.actors(), "random": world.random(),
                    "messages": world.core().messages(),
                    "boundaries": world.core().boundaries(),
                }))?;
            } else {
                println!(
                    "{} ticks, {shots} shots, checksum {:08x}",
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
            }
            Ok(true)
        }
    }
}
