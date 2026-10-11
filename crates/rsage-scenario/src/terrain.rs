//! Read-only host adapter for authoritative logical terrain; no textures/GPU work.
use rsage_assets::{Error, Result, map, vfs::VirtualFileSystem};
use rsage_sim::terrain::{Info, Sample, Terrain};
use serde::Serialize;

pub fn load(vfs: &VirtualFileSystem, path: &str, active_boundary: usize) -> Result<Terrain> {
    let (map, _) = map::decode(&vfs.read(path)?)?;
    let cliff = map
        .blend
        .ok_or_else(|| Error("logical terrain requires BlendTileData cliff flags".into()))?
        .cliff_state;
    Terrain::new(
        map.width,
        map.height,
        map.border,
        map.samples,
        cliff,
        map.boundaries,
        active_boundary,
    )
    .map_err(Error)
}
#[derive(Debug, Serialize)]
pub struct Point {
    pub position: [f32; 2],
    pub sample: Sample,
}
#[derive(Debug, Serialize)]
pub struct Ray {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub clear: bool,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub terrain: Info,
    pub points: Vec<Point>,
    pub rays: Vec<Ray>,
}
pub fn inspect(terrain: &Terrain, points: &[[f32; 2]], rays: &[[f32; 6]]) -> Result<Report> {
    Ok(Report {
        terrain: terrain.info(),
        points: points
            .iter()
            .map(|p| {
                Ok(Point {
                    position: *p,
                    sample: terrain.sample(p[0], p[1]).map_err(Error)?,
                })
            })
            .collect::<Result<_>>()?,
        rays: rays
            .iter()
            .map(|r| {
                let from = [r[0], r[1], r[2]];
                let to = [r[3], r[4], r[5]];
                Ok(Ray {
                    from,
                    to,
                    clear: terrain.clear_line_of_sight(from, to).map_err(Error)?,
                })
            })
            .collect::<Result<_>>()?,
    })
}

#[derive(Debug, Serialize)]
pub struct Frame {
    pub tick: u32,
    pub report: Report,
}
