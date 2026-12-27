mod simulation;

use clap::{Parser, Subcommand};
use rgenerals_assets::{
    Error, Result,
    install::{self, Installation},
};
use serde::Serialize;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "rgenerals-cli",
    version,
    about = "Zero Hour compatibility toolkit and headless simulation"
)]
struct Cli {
    #[arg(long, global = true, help = "Emit machine-readable JSON reports")]
    json: bool,
    /// Mod folder of BIG files, or one BIG file, mounted over the game data (`-mod`).
    #[arg(long = "mod", global = true)]
    mod_path: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Sim {
        #[command(subcommand)]
        command: Sim,
    },
    Assets {
        #[command(subcommand)]
        command: Assets,
    },
}
#[derive(Subcommand)]
enum Assets {
    /// List effective virtual files, their winning source, and shadowed sources.
    List {
        #[arg(default_value = "")]
        prefix: String,
    },
    /// Decode stock map height data and report dimensions and chunk inventory.
    Map {
        path: String,
        /// Emit the decoded objects, sides, teams, waypoint links and world info.
        #[arg(long)]
        world: bool,
    },
    /// Decode a script file (default: the skirmish AI scripts) and report each
    /// player's scripts and the condition/action types they use; a `.map` path emits
    /// the map's sides, teams and script lists as JSON.
    Scripts {
        #[arg(default_value = "data/scripts/skirmishscripts.scb")]
        path: String,
        /// Emit the decoded scripts, groups, conditions, actions and teams.
        #[arg(long)]
        full: bool,
    },
    /// Query original logical ground heights, normals, cliffs, extents and terrain LOS.
    Terrain {
        path: String,
        #[arg(long, default_value_t = 0)]
        active_boundary: usize,
        #[arg(long, num_args = 2, allow_hyphen_values = true)]
        point: Vec<f32>,
        #[arg(long, num_args = 6, allow_hyphen_values = true)]
        ray: Vec<f32>,
    },
    /// Inspect original static ground classification (polygon water, grid disabled).
    Pathfinding {
        path: String,
        #[arg(long, default_value_t = 0)]
        active_boundary: usize,
        #[arg(long, num_args = 2, allow_hyphen_values = true)]
        point: Vec<f32>,
        #[arg(long)]
        cells: bool,
        /// Original ground findPath for a Ranger-sized infantry mover: FROM_X FROM_Y TO_X TO_Y.
        #[arg(long, num_args = 4, allow_hyphen_values = true)]
        route: Vec<f32>,
    },
    /// Inspect a W3D HLOD model, resolve its hierarchy and build a static base pose.
    Model { path: String },
    /// Inspect a selected raw animation and sample the original non-interpolated pose.
    Animation {
        #[arg(long, default_value = "art/w3d/airngr_skn.w3d")]
        model: String,
        #[arg(long, default_value = "0", allow_hyphen_values = true)]
        frame: Vec<f32>,
        path: String,
    },
    /// Load every stock INI definition through the original block/FieldParse tables.
    Definitions {
        #[arg(
            long,
            help = "Print one resolved thing template instead of the summary"
        )]
        object: Option<String>,
    },
}
#[derive(Subcommand)]
enum Sim {
    /// Run a scenario (such as an exported game client session) to its tick limit.
    Run {
        scenario: PathBuf,
        /// Print refusal/unsupported boundary notes with tick and object.
        #[arg(long)]
        notes: bool,
    },
    /// Create every stock thing template through the object factory in one world.
    Factory {
        #[arg(long, default_value_t = 30)]
        frames: u32,
    },
}

/// The nearest `assets/ZeroHour` and `assets/Generals`, with the mod and the player's
/// `assets/Overrides` over them.
fn content(mod_path: Option<&Path>) -> Result<Installation> {
    let install = install::local().ok_or_else(|| {
        Error("no game data; put it in assets/ZeroHour and assets/Generals".into())
    })?;
    let install = install.with_overrides()?;
    match mod_path {
        Some(path) => install.with_mod(path),
        None => Ok(install),
    }
}

fn json(value: &impl Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    Ok(())
}

fn run(cli: Cli, session: &mut rgenerals_scenario::Session) -> Result<bool> {
    match cli.command {
        Command::Sim { command } => simulation::run(
            command,
            cli.json,
            &content(cli.mod_path.as_deref())?,
            session,
        ),
        Command::Assets { command } => {
            let vfs = session.mount(&content(cli.mod_path.as_deref())?)?;
            match command {
                Assets::List { prefix, .. } => {
                    let files = vfs.list(&prefix)?;
                    if cli.json {
                        json(&serde_json::json!({"files": files}))?;
                    } else {
                        for f in files {
                            println!(
                                "{}\t{} bytes\t{:?}:{}\t{} shadowed",
                                f.path,
                                f.winner.size,
                                f.winner.root,
                                f.winner.file,
                                f.shadowed.len()
                            );
                        }
                    }
                }
                Assets::Animation {
                    path, model, frame, ..
                } => {
                    let model = rgenerals_assets::w3d::load(vfs, &model)?;
                    let animation = rgenerals_assets::w3d::animation::load(vfs, &path, &model)?;
                    let vertices: usize = model.meshes.iter().map(|m| m.vertex_count).sum();
                    if frame.len() > 512 || vertices.saturating_mul(frame.len()) > 4_000_000 {
                        return Err(Error("animation sample batch limit".into()));
                    }
                    let poses = frame
                        .iter()
                        .map(|frame| {
                            rgenerals_assets::w3d::animation::sample(
                                &model,
                                &animation.clip,
                                *frame,
                            )
                        })
                        .collect::<rgenerals_assets::Result<Vec<_>>>()?;
                    if cli.json {
                        json(&rgenerals_assets::w3d::animation::Inspection {
                            animation: &animation,
                            poses,
                        })?;
                    } else {
                        for pose in poses {
                            println!(
                                "{} / frame {} / bounds {:?}..{:?}",
                                animation.clip.name,
                                pose.sampled_frame,
                                pose.bounds_min,
                                pose.bounds_max
                            );
                        }
                    }
                }

                Assets::Definitions { object, .. } => {
                    let catalog = rgenerals_assets::data::Catalog::load(vfs)?;
                    let things = rgenerals_assets::data::Things::build(&catalog)?;
                    let report = &catalog.report;
                    if let Some(name) = object {
                        let t = things
                            .get(&name)
                            .ok_or_else(|| Error(format!("no thing template {name}")))?;
                        if cli.json {
                            json(t)?;
                        } else {
                            println!("{} #{} from {}", t.name, t.id, t.file);
                            for m in t.modules() {
                                println!(
                                    "  {:?} {} {} ({} fields)",
                                    m.module.kind,
                                    m.module.name,
                                    m.module.tag,
                                    m.module.fields.len()
                                );
                            }
                            println!("  KindOf {}", t.kind_of().join(" "));
                        }
                    } else if cli.json {
                        json(report)?;
                    } else {
                        println!(
                            "{} files, {} blocks, {} fields ({} typed), {} module instances; source {}",
                            report.files.len(),
                            catalog.blocks.len(),
                            report.stats.fields,
                            report.stats.typed,
                            report.modules.values().sum::<usize>(),
                            report.source_sha256
                        );
                        println!("{} thing templates", things.templates.len());
                        for (kind, n) in &report.blocks {
                            let gameplay =
                                rgenerals_assets::data::catalog::GAMEPLAY_BLOCKS.contains(kind);
                            println!(
                                "{kind:<32} {n:>6}{}",
                                if gameplay { "" } else { "  (client)" }
                            );
                        }
                        for missing in &report.missing_files {
                            println!("missing optional file {missing}");
                        }
                    }
                }
                Assets::Model { path, .. } => {
                    let model = rgenerals_assets::w3d::load(vfs, &path)?;
                    if cli.json {
                        json(&model)?;
                    } else {
                        println!(
                            "{} / {} / {} posed meshes",
                            model.name,
                            model.hierarchy,
                            model.meshes.len()
                        );
                    }
                }
                Assets::Pathfinding {
                    path,
                    active_boundary,
                    point,
                    cells,
                    route,
                    ..
                } => {
                    let grid = rgenerals_scenario::pathfinding::load(vfs, &path, active_boundary)?;
                    json(&rgenerals_scenario::pathfinding::inspect(
                        &grid,
                        point.as_chunks::<2>().0,
                        cells,
                        route.as_chunks::<4>().0,
                    )?)?;
                }
                Assets::Terrain {
                    path,
                    active_boundary,
                    point,
                    ray,
                    ..
                } => {
                    let terrain = rgenerals_scenario::terrain::load(vfs, &path, active_boundary)?;
                    let points = point.as_chunks::<2>().0;
                    let rays = ray.as_chunks::<6>().0;
                    let report = rgenerals_scenario::terrain::inspect(&terrain, points, rays)?;
                    json(&report)?;
                }
                Assets::Map { path, world, .. } => {
                    let loaded = rgenerals_assets::map::load(vfs, &path)?;
                    if world {
                        json(&loaded.terrain.world)?;
                    } else if cli.json {
                        json(&loaded)?;
                    } else {
                        println!(
                            "{}: {} x {} samples, border {}, {}",
                            loaded.path,
                            loaded.summary.width,
                            loaded.summary.height,
                            loaded.summary.border,
                            loaded.summary.compression
                        );
                        println!(
                            "Heights {}..{}",
                            loaded.summary.min_height_sample, loaded.summary.max_height_sample
                        );
                        println!(
                            "{} top-level chunks. Height samples decoded; other map systems remain unsupported.",
                            loaded.summary.chunks.len()
                        );
                    }
                }
                Assets::Scripts { path, full, .. } => {
                    use rgenerals_assets::map::scripts;
                    if path.to_ascii_lowercase().ends_with(".map") {
                        // A map's sides, teams and per-side script lists.
                        let (terrain, _) = rgenerals_assets::map::decode(&vfs.read(&path)?)?;
                        json(&terrain.world.sides)?;
                        return Ok(true);
                    }
                    let file = scripts::decode(&vfs.read(&path)?)?;
                    if full {
                        json(&file)?;
                    } else {
                        let report = scripts::Report::new(&file);
                        if cli.json {
                            json(&report)?;
                        } else {
                            for p in &report.players {
                                println!(
                                    "{}: {} scripts in {} groups, {} condition and {} action types",
                                    p.name,
                                    p.scripts,
                                    p.groups,
                                    p.conditions.len(),
                                    p.actions.len()
                                );
                            }
                            println!(
                                "{} teams; all players use {} of {} condition and {} of {} action types. Scripts are decoded, not run.",
                                file.teams.len(),
                                report.conditions.len(),
                                scripts::CONDITIONS.len(),
                                report.actions.len(),
                                scripts::ACTIONS.len()
                            );
                        }
                    }
                }
            }
            Ok(true)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse(), &mut rgenerals_scenario::Session::default()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("rgenerals-cli: {e}");
            ExitCode::from(2)
        }
    }
}
