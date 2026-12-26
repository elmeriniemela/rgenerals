//! Shared host preparation for static ground classification diagnostics.
use rgenerals_assets::{Error, Result, map, vfs::VirtualFileSystem};
use rgenerals_sim::{
    pathfinding::{self, GroundGrid, Water, WaterPolygon},
    route::{Mover, NoUnits, Pathfinder},
    terrain::Terrain,
};
use serde::Serialize;
use std::sync::Arc;

/// The ground grid over an already prepared logical terrain (shared with the world).
pub fn with_terrain(
    vfs: &VirtualFileSystem,
    path: &str,
    terrain: Arc<Terrain>,
) -> Result<GroundGrid> {
    let (map, _) = map::decode(&vfs.read(path)?)?;
    GroundGrid::new(terrain, water(&map)?).map_err(Error)
}
fn water(map: &map::HeightMap) -> Result<Water> {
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
            name: p.name.clone(),
        })
        .collect();
    Water::new(polygons).map_err(Error)
}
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
    GroundGrid::new(Arc::new(terrain), water(map)?).map_err(Error)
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
}
#[derive(Serialize)]
pub struct Route {
    from: [f32; 2],
    to: [f32; 2],
    zones_connected: bool,
    /// Every node of the original path; `optimized` follows nextOptimized links.
    nodes: Option<Vec<[f32; 3]>>,
    optimized: Option<Vec<[f32; 3]>>,
}
/// A ground-layer infantry mover: Ranger GeometryMajorRadius 7, GROUND|RUBBLE.
pub fn infantry() -> Mover {
    Mover {
        id: 1,
        bounding_radius: 7.0,
        crusher: false,
        human: true,
        infantry: true,
        vehicle: false,
        dozer: false,
        harvester: false,
        no_collide: false,
        ignored_obstacle: 0,
        can_path_through_units: false,
        airborne: false,
        aircraft: false,
        adjusts_aircraft_destination: false,
        wings: false,
        not_path_around: 0,
        surfaces: pathfinding::LOCOMOTORSURFACE_GROUND | pathfinding::LOCOMOTORSURFACE_RUBBLE,
        downhill_only: false,
        layer: rgenerals_sim::route::LAYER_GROUND,
        minor_radius: 7.0,
    }
}
pub fn route(finder: &mut Pathfinder, mover: &Mover, from: [f32; 2], to: [f32; 2]) -> Route {
    let (a, b) = ([from[0], from[1], 0.0], [to[0], to[1], 0.0]);
    let path = finder.find_path(mover, &NoUnits, a, b);
    let optimized = path.as_ref().map(|p| {
        let mut out = vec![];
        let mut n = Some(0);
        while let Some(i) = n {
            out.push(p.nodes[i].pos);
            n = p.nodes[i].next_optimized;
        }
        out
    });
    Route {
        from,
        to,
        zones_connected: finder.quick_does_path_exist(mover.surfaces, a, b),
        nodes: path.map(|p| p.nodes.iter().map(|n| n.pos).collect()),
        optimized,
    }
}
pub fn inspect(
    grid: &GroundGrid,
    points: &[[f32; 2]],
    cells: bool,
    routes: &[[f32; 4]],
) -> Result<Report> {
    let mut finder = (!routes.is_empty())
        .then(|| Pathfinder::new(grid))
        .transpose()
        .map_err(Error)?;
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
        routes: routes
            .iter()
            .map(|r| {
                route(
                    finder.as_mut().unwrap(),
                    &infantry(),
                    [r[0], r[1]],
                    [r[2], r[3]],
                )
            })
            .collect(),
    })
}
