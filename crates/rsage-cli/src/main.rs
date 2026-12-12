mod simulation;

use clap::{Parser, Subcommand};
use rsage_assets::{
    Error, Result,
    profile::{self, Profile},
};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

#[derive(Parser)]
#[command(
    name = "rsage",
    version,
    about = "Zero Hour compatibility toolkit and headless simulation"
)]
struct Cli {
    #[arg(long, global = true, help = "Emit machine-readable JSON reports")]
    json: bool,
    #[arg(
        long,
        global = true,
        help = "Content profile (default: the nearest artifacts/stock.json)"
    )]
    profile: Option<PathBuf>,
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
    /// Inventory and hash installations; optionally capture an explicit allowlist.
    Audit {
        #[arg(long)]
        generals: PathBuf,
        #[arg(long)]
        zero_hour: PathBuf,
        #[arg(
            long,
            help = "Write a new profile; existing files are never overwritten"
        )]
        output: Option<PathBuf>,
        #[arg(
            long,
            default_value = "User-supplied installation; stock executable authenticity unverified"
        )]
        provenance: String,
    },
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
    /// Run a scenario (such as an exported viewer session) to its tick limit.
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

/// The content profile given with `--profile`, else the nearest local one.
fn content(profile: Option<PathBuf>) -> Result<PathBuf> {
    profile
        .or_else(profile::local)
        .ok_or_else(|| Error("no content profile; create artifacts/stock.json".into()))
}

fn json(value: &impl Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    Ok(())
}

/// The output file outside both installations, replacing any earlier one.
fn open_output(path: &Path, profile: &Profile) -> Result<std::fs::File> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    if absolute
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(Error("output paths cannot contain parent traversal".into()));
    }
    let parent = absolute
        .parent()
        .ok_or_else(|| Error("output has no parent directory".into()))?;
    // Resolve the existing ancestor before creating directories. This also catches
    // symlinked output directories and parent components pointing into input roots.
    let mut ancestor = parent;
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| Error("invalid output parent".into()))?;
    }
    let ancestor = fs::canonicalize(ancestor)?;
    for root in [&profile.zero_hour, &profile.generals] {
        if ancestor.starts_with(fs::canonicalize(root)?) {
            return Err(Error("outputs must be outside game installations".into()));
        }
    }
    fs::create_dir_all(parent)?;
    let canonical_parent = fs::canonicalize(parent)?;
    for root in [&profile.zero_hour, &profile.generals] {
        if canonical_parent.starts_with(fs::canonicalize(root)?) {
            return Err(Error("outputs must be outside game installations".into()));
        }
    }
    Ok(OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(absolute)?)
}

fn run(cli: Cli, session: &mut rsage_scenario::Session) -> Result<bool> {
    match cli.command {
        Command::Sim { command } => {
            simulation::run(command, cli.json, &content(cli.profile)?, session)
        }
        Command::Assets {
            command:
                Assets::Audit {
                    generals,
                    zero_hour,
                    output,
                    provenance,
                },
        } => {
            let start = Instant::now();
            let audit = profile::audit(&generals, &zero_hour, provenance)?;
            if let Some(output) = output {
                let mut file = open_output(&output, &audit.profile)?;
                serde_json::to_writer_pretty(&mut file, &audit.profile)?;
                writeln!(file)?;
            }
            if cli.json {
                json(&audit)?;
            } else {
                println!(
                    "{} archives / {} entries; {} loose files",
                    audit.archive_count, audit.archive_entries, audit.loose_count
                );
                println!("Fingerprint: {}", audit.fingerprint);
                println!(
                    "{} overridden virtual paths (inspect --json or assets list for provenance)",
                    audit.overrides.len()
                );
                println!("Baseline: {}", audit.baseline_status);
                for issue in &audit.issues {
                    println!("Issue: {issue}");
                }
                println!("Audit elapsed: {:.3}s", start.elapsed().as_secs_f64());
            }
            Ok(audit.issues.is_empty())
        }
        Command::Assets { command } => {
            let vfs = session.mount(&content(cli.profile)?)?;
            match command {
                Assets::List { prefix, .. } => {
                    let files = vfs.list(&prefix)?;
                    if cli.json {
                        json(&serde_json::json!({"fingerprint": vfs.fingerprint, "files": files}))?;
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
                    let model = rsage_assets::w3d::load(vfs, &model)?;
                    let animation = rsage_assets::w3d::animation::load(vfs, &path, &model)?;
                    let vertices: usize = model.meshes.iter().map(|m| m.vertex_count).sum();
                    if frame.len() > 512 || vertices.saturating_mul(frame.len()) > 4_000_000 {
                        return Err(Error("animation sample batch limit".into()));
                    }
                    let poses = frame
                        .iter()
                        .map(|frame| {
                            rsage_assets::w3d::animation::sample(&model, &animation.clip, *frame)
                        })
                        .collect::<rsage_assets::Result<Vec<_>>>()?;
                    if cli.json {
                        json(&rsage_assets::w3d::animation::Inspection {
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
                    let catalog = rsage_assets::data::Catalog::load(vfs)?;
                    let things = rsage_assets::data::Things::build(&catalog)?;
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
                                rsage_assets::data::catalog::GAMEPLAY_BLOCKS.contains(kind);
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
                    let model = rsage_assets::w3d::load(vfs, &path)?;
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
                    let grid = rsage_scenario::pathfinding::load(vfs, &path, active_boundary)?;
                    json(&rsage_scenario::pathfinding::inspect(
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
                    let terrain = rsage_scenario::terrain::load(vfs, &path, active_boundary)?;
                    let points = point.as_chunks::<2>().0;
                    let rays = ray.as_chunks::<6>().0;
                    let report = rsage_scenario::terrain::inspect(&terrain, points, rays)?;
                    json(&report)?;
                }
                Assets::Map { path, world, .. } => {
                    let loaded = rsage_assets::map::load(vfs, &path)?;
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
                    use rsage_assets::map::scripts;
                    if path.to_ascii_lowercase().ends_with(".map") {
                        // A map's sides, teams and per-side script lists.
                        let (terrain, _) = rsage_assets::map::decode(&vfs.read(&path)?)?;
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
                _ => unreachable!(),
            }
            Ok(true)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse(), &mut rsage_scenario::Session::default()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("rsage: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_protection_and_overwrite() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/test-cli/{}", std::process::id()));
        let zh = base.join("zh");
        let generals = base.join("gen");
        fs::create_dir_all(&zh).unwrap();
        fs::create_dir_all(&generals).unwrap();
        let profile = Profile {
            schema_version: 1,
            zero_hour: fs::canonicalize(&zh).unwrap(),
            generals: fs::canonicalize(&generals).unwrap(),
            provenance: "synthetic".into(),
            files: vec![],
        };
        let base = fs::canonicalize(&base).unwrap();
        assert!(open_output(&profile.zero_hour.join("new/report.json"), &profile).is_err());
        assert!(!profile.zero_hour.join("new").exists());
        assert!(open_output(&base.join("../escape.json"), &profile).is_err());
        let output = base.join("reports/report.json");
        drop(open_output(&output, &profile).unwrap());
        fs::write(&output, "old").unwrap();
        drop(open_output(&output, &profile).unwrap());
        assert_eq!(fs::read(&output).unwrap(), b"");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&profile.zero_hour, base.join("linked")).unwrap();
            assert!(open_output(&base.join("linked/report.json"), &profile).is_err());
        }
        fs::remove_dir_all(base).unwrap();
    }
}
