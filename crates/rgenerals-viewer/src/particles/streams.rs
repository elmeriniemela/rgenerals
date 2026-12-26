//! `W3DProjectileStreamDraw`: additive SegmentedLineClass ribbons through a
//! ProjectileStreamUpdate's projectiles (`getAllPoints`). A gap or a vanished
//! projectile breaks the stream into separate lines, and one-point runs are skipped.
//! MaxSegments keeps only the newest points. Lines are reused by index and keep
//! their scrolling UV offset; surplus ones go. A line fully obscured by shroud is not
//! drawn but keeps scrolling.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::{LineStyle, Particles, Scene, last, reals, text};
use rgenerals_assets::data::Entry;

/// W3DProjectileStreamDrawModuleData.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamDraw {
    /// Lowercase texture file name.
    pub texture: String,
    pub width: f32,
    pub tile: f32,
    /// ScrollRate: V offset per second (`Set_UV_Offset_Rate(0, ScrollRate)`).
    pub scroll: f32,
    pub max_segments: usize,
}
impl StreamDraw {
    pub fn parse(fields: &[Entry]) -> Self {
        let real = |name| {
            last(fields, name)
                .and_then(|v| reals(v).first().copied())
                .unwrap_or(0.0)
        };
        StreamDraw {
            texture: last(fields, "Texture")
                .and_then(text)
                .unwrap_or_default()
                .to_ascii_lowercase(),
            width: real("Width"),
            // SegLineRendererClass::Set_Texture_Tile_Factor clamps to [0, 50].
            tile: real("TileFactor").clamp(0.0, 50.0),
            scroll: real("ScrollRate"),
            max_segments: real("MaxSegments").max(0.0) as usize,
        }
    }
}

/// The runs of consecutive nonzero points (`doDrawModule`'s staging), each with at
/// least two points, after skipping all but the newest `max` points (0: all).
pub fn runs(points: &[[f32; 3]], max: usize) -> Vec<Vec<[f32; 3]>> {
    let start = if max > 0 {
        points.len().saturating_sub(max)
    } else {
        0
    };
    points[start..]
        .split(|p| *p == [0.0; 3])
        .filter(|r| r.len() > 1)
        .map(<[_]>::to_vec)
        .collect()
}

impl Particles {
    /// One logic frame of every stream object's lines.
    pub(super) fn stream_frame(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        for o in core.objects() {
            let id = o.actor.id;
            let Some(d) = lib.stream_draws.get(o.template).and_then(Option::as_ref) else {
                continue;
            };
            let runs = runs(&core.stream_points(id), d.max_segments);
            let starts = self.stream_starts.entry(id).or_default();
            starts.truncate(runs.len());
            starts.resize(runs.len(), self.frame);
            if scene.object_fogged(o.position) {
                continue;
            }
            for (run, &start) in runs.into_iter().zip(starts.iter()) {
                // SegLineRendererClass::Render: the offset advances by the rate per
                // millisecond since the line was made, wrapped into [0, 1).
                let offset = d.scroll * (self.frame - start) as f32 / 30.0;
                let style = LineStyle {
                    texture: d.texture.clone(),
                    // _PresetAdditiveSpriteShader.
                    shader: super::Shader::Additive,
                    width: d.width,
                    color: [1.0; 3],
                    alpha: 1.0,
                    tile: d.tile,
                    offset: [0.0, offset - offset.floor()],
                    always: false,
                };
                self.lines.push((style, run));
            }
        }
        self.stream_starts
            .retain(|id, _| core.object(*id).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_runs_split_at_gaps_and_keep_the_newest_points() {
        let p = |x: f32| [x, 1.0, 2.0];
        let z = [0.0; 3];
        let points = [p(1.0), p(2.0), z, p(3.0), z, p(4.0), p(5.0), p(6.0)];
        assert_eq!(
            runs(&points, 0),
            [vec![p(1.0), p(2.0)], vec![p(4.0), p(5.0), p(6.0)]]
        );
        assert_eq!(runs(&points, 4), [vec![p(4.0), p(5.0), p(6.0)]]);
        assert!(runs(&points, 2).len() == 1 && runs(&points, 1).is_empty());
    }
}
