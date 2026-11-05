mod simulation;

use clap::{Parser, Subcommand};
use rsage_assets::{
    Error, Result, ini,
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
        help = "Emit coarse phase timings as JSON lines on stderr"
    )]
    timings: bool,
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
    Compat {
        #[command(subcommand)]
        command: Compat,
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
        #[arg(long)]
        profile: PathBuf,
        #[arg(default_value = "")]
        prefix: String,
    },
    /// Copy a virtual file to stdout or a new output file; JSON uses hex bytes.
    Read {
        #[arg(long)]
        profile: PathBuf,
        path: String,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Decode stock map height data and report hashes, dimensions and chunk inventory.
    Map {
        #[arg(long)]
        profile: PathBuf,
        path: String,
        /// Emit the decoded objects, sides, teams, waypoint links and world info.
        #[arg(long)]
        world: bool,
    },
    /// Decode a script file (default: the skirmish AI scripts) and report each
    /// player's scripts and the condition/action types they use.
    Scripts {
        #[arg(long)]
        profile: PathBuf,
        #[arg(default_value = "data/scripts/skirmishscripts.scb")]
        path: String,
        /// Emit the decoded scripts, groups, conditions, actions and teams.
        #[arg(long)]
        full: bool,
    },
    /// Query original logical ground heights, normals, cliffs, extents and terrain LOS.
    Terrain {
        #[arg(long)]
        profile: PathBuf,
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
        #[arg(long)]
        profile: PathBuf,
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
    Model {
        #[arg(long)]
        profile: PathBuf,
        path: String,
    },
    /// Inspect a selected raw animation and sample the original non-interpolated pose.
    Animation {
        #[arg(long)]
        profile: PathBuf,
        #[arg(long, default_value = "art/w3d/airngr_skn.w3d")]
        model: String,
        #[arg(long, default_value = "0", allow_hyphen_values = true)]
        frame: Vec<f32>,
        path: String,
    },
    /// Load every stock INI definition through the original block/FieldParse tables.
    Definitions {
        #[arg(long)]
        profile: PathBuf,
        #[arg(
            long,
            help = "Print one resolved thing template instead of the summary"
        )]
        object: Option<String>,
    },
    /// Inspect original INI line processing and tokens (not game-definition schemas).
    Ini {
        #[arg(long)]
        profile: PathBuf,
        path: String,
    },
}
#[derive(Subcommand)]
enum Sim {
    /// Run a deterministic combat probe (full-unit gameplay is unsupported).
    Run {
        #[arg(long)]
        profile: PathBuf,
        scenario: PathBuf,
        #[arg(long, help = "Include damage events and per-tick checksums")]
        trace: bool,
        /// Object IDs @ completed ticks, for example 1,3,5@100,200,400.
        #[arg(long, value_parser = simulation::parse_observe)]
        observe: Option<simulation::Observation>,
        /// Print only the summary, failures, observations and notes.
        #[arg(long)]
        only_fail: bool,
        /// Print refusal/unsupported boundary notes with tick and object.
        #[arg(long)]
        notes: bool,
    },
    /// Create every stock thing template through the object factory in one world.
    Factory {
        #[arg(long)]
        profile: PathBuf,
        #[arg(long, default_value_t = 30)]
        frames: u32,
    },
    /// Benchmark exact ticks with a fresh world for every repeat.
    Bench {
        #[arg(long)]
        profile: PathBuf,
        scenario: PathBuf,
        #[arg(long, default_value_t = 1)]
        warmup: u32,
        #[arg(long, default_value_t = 5)]
        repeats: u32,
    },
}
#[derive(Subcommand)]
enum Compat {
    Verify,
}

fn json(value: &impl Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    Ok(())
}

fn timed<T>(enabled: bool, phase: &str, work: impl FnOnce() -> Result<T>) -> Result<T> {
    if !enabled {
        return work();
    }
    let start = Instant::now();
    let result = work();
    eprintln!(
        "{}",
        serde_json::json!({"phase": phase, "elapsed_ns": start.elapsed().as_nanos(), "success": result.is_ok()})
    );
    result
}

fn new_output(path: &Path, profile: &Profile) -> Result<std::fs::File> {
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
        .create_new(true)
        .open(absolute)?)
}

fn run(cli: Cli, session: &mut rsage_scenario::Session) -> Result<bool> {
    match cli.command {
        Command::Sim { command } => simulation::run(command, cli.json, cli.timings, session),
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
            let audit = timed(cli.timings, "assets.audit", || {
                profile::audit(&generals, &zero_hour, provenance)
            })?;
            if let Some(output) = output {
                let mut file = new_output(&output, &audit.profile)?;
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
            let path = match &command {
                Assets::List { profile, .. }
                | Assets::Read { profile, .. }
                | Assets::Ini { profile, .. }
                | Assets::Definitions { profile, .. }
                | Assets::Map { profile, .. }
                | Assets::Scripts { profile, .. }
                | Assets::Pathfinding { profile, .. }
                | Assets::Terrain { profile, .. }
                | Assets::Model { profile, .. }
                | Assets::Animation { profile, .. } => profile,
                _ => unreachable!(),
            };
            let profile = if matches!(
                &command,
                Assets::Read {
                    output: Some(_),
                    ..
                }
            ) {
                Some(Profile::load(path)?)
            } else {
                None
            };
            let vfs = timed(cli.timings, "assets.verify_and_mount", || {
                session.mount(path)
            })?;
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
                Assets::Read { path, output, .. } => {
                    if cli.json && output.is_some() {
                        return Err(Error("choose JSON stdout or --output, not both".into()));
                    }
                    if let Some(output) = output {
                        vfs.copy_to(&path, &mut new_output(&output, profile.as_ref().unwrap())?)?;
                    } else if cli.json {
                        let bytes = vfs.read(&path)?;
                        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                        json(
                            &serde_json::json!({"path": path, "source": vfs.source(&path)?, "encoding": "hex", "data": hex}),
                        )?;
                    } else {
                        vfs.copy_to(&path, &mut io::stdout().lock())?;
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
                                "{} / frame {} / SHA256 {}",
                                animation.clip.name, pose.sampled_frame, pose.geometry_sha256
                            );
                        }
                    }
                }

                Assets::Definitions { object, .. } => {
                    let catalog = timed(cli.timings, "assets.definitions", || {
                        rsage_assets::data::Catalog::load(vfs)
                    })?;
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
                    let model = timed(cli.timings, "assets.model", || {
                        rsage_assets::w3d::load(vfs, &path)
                    })?;
                    if cli.json {
                        json(&model)?;
                    } else {
                        println!(
                            "{} / {} / {} posed meshes / SHA256 {}",
                            model.name,
                            model.hierarchy,
                            model.meshes.len(),
                            model.posed_geometry_sha256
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
                    let loaded = timed(cli.timings, "assets.map", || {
                        rsage_assets::map::load(vfs, &path)
                    })?;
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
                            "Heights {}..{}; SHA-256 {}",
                            loaded.summary.min_height_sample,
                            loaded.summary.max_height_sample,
                            loaded.summary.heights_sha256
                        );
                        println!(
                            "{} top-level chunks. Height samples decoded; other map systems remain unsupported.",
                            loaded.summary.chunks.len()
                        );
                    }
                }
                Assets::Scripts { path, full, .. } => {
                    use rsage_assets::map::scripts;
                    let file = timed(cli.timings, "assets.scripts", || {
                        scripts::decode(&vfs.read(&path)?)
                    })?;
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
                Assets::Ini { path, .. } => {
                    let lines = timed(cli.timings, "assets.ini", || {
                        ini::lines(&vfs.read(&path)?, &path)
                    })?;
                    let processed: Vec<_> = lines.iter().map(|line| serde_json::json!({"line": line.number, "text": line.text, "tokens": ini::Tokens::new(&line.text).collect::<Vec<_>>()})).collect();
                    if cli.json {
                        json(
                            &serde_json::json!({"path": path, "source": vfs.source(&path)?, "lines": processed}),
                        )?;
                    } else {
                        for line in lines {
                            println!("{:5}: {}", line.number, line.text);
                        }
                    }
                }
                _ => unreachable!(),
            }
            Ok(true)
        }
        Command::Compat {
            command: Compat::Verify,
        } => {
            let report = timed(cli.timings, "compat.verify", || {
                Ok(rsage_compat::verify::verify())
            })?;
            if cli.json {
                json(&report)?;
            } else {
                println!(
                    "{} comparisons; {}",
                    report.checks,
                    if report.failures.is_empty() {
                        "PASS"
                    } else {
                        "FAIL"
                    }
                );
                println!("Evidence: {}", report.evidence);
                for failure in &report.failures {
                    println!("First mismatch: {failure}");
                }
            }
            Ok(report.failures.is_empty())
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
    fn output_protection_and_no_overwrite() {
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
        assert!(new_output(&profile.zero_hour.join("new/report.json"), &profile).is_err());
        assert!(!profile.zero_hour.join("new").exists());
        assert!(new_output(&base.join("../escape.json"), &profile).is_err());
        let output = base.join("reports/report.json");
        drop(new_output(&output, &profile).unwrap());
        assert!(new_output(&output, &profile).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&profile.zero_hour, base.join("linked")).unwrap();
            assert!(new_output(&base.join("linked/report.json"), &profile).is_err());
        }
        fs::remove_dir_all(base).unwrap();
    }
}
