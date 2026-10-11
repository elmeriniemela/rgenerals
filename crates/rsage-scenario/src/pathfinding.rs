//! Shared host preparation for static ground classification diagnostics.
use rsage_assets::{Error, Result, map, vfs::VirtualFileSystem};
use rsage_sim::{
    pathfinding::{self, GroundGrid, Water, WaterPolygon},
    terrain::Terrain,
};
use serde::Serialize;
use std::sync::Arc;

pub fn from_map(map: &map::HeightMap, active_boundary: usize) -> Result<GroundGrid> {
    let cliff = map
        .blend
        .as_ref()
        .ok_or_else(|| Error("pathfinding requires cliff flags".into()))?
        .cliff_state
        .clone();
    let terrain = Terrain::new(
        map.width,
        map.height,
        map.border,
        map.samples.clone(),
        cliff,
        map.boundaries.clone(),
        active_boundary,
    )
    .map_err(Error)?;
    if map.polygons.as_ref().is_some_and(|p| p.version == 1) {
        return Err(Error(
            "legacy default water requires GlobalData WaterExtentX/Y; not ported".into(),
        ));
    }
    let polygons = map
        .polygons
        .iter()
        .flat_map(|p| &p.triggers)
        .filter(|p| p.water)
        .map(|p| WaterPolygon {
            id: p.id,
            points: p.points.clone(),
        })
        .collect();
    GroundGrid::new(Arc::new(terrain), Water::new(polygons).map_err(Error)?).map_err(Error)
}
pub fn load(vfs: &VirtualFileSystem, path: &str, active_boundary: usize) -> Result<GroundGrid> {
    let (map, _) = map::decode(&vfs.read(path)?)?;
    from_map(&map, active_boundary)
}
#[derive(Serialize)]
pub struct Point {
    position: [f32; 2],
    cell: Option<u8>,
    water: pathfinding::WaterSample,
    infantry_terrain_legal: bool,
    infantry_position_legal: bool,
}
#[derive(Serialize)]
pub struct Report {
    pub grid: pathfinding::Summary,
    pub points: Vec<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells_x_major: Option<Vec<u8>>,
}
pub fn inspect(grid: &GroundGrid, points: &[[f32; 2]], cells: bool) -> Result<Report> {
    let acceptable = pathfinding::LOCOMOTORSURFACE_GROUND | pathfinding::LOCOMOTORSURFACE_RUBBLE;
    Ok(Report {
        grid: grid.summary(),
        points: points
            .iter()
            .map(|&position| {
                let cell = grid.cell_at(position[0], position[1]).map_err(Error)?;
                Ok(Point {
                    position,
                    cell,
                    water: grid.water_sample(position[0], position[1]).map_err(Error)?,
                    infantry_terrain_legal: pathfinding::valid_terrain(cell, acceptable),
                    infantry_position_legal: pathfinding::valid_position(
                        cell, acceptable, false, false,
                    ),
                })
            })
            .collect::<Result<_>>()?,
        cells_x_major: cells.then(|| grid.cells().to_vec()),
    })
}
