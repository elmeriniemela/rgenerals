//! ObjectCreationList definitions from the stock catalog: the `CreateObject` and
//! `CreateDebris` nuggets (`GenericObjectCreationNugget::parseObject/parseDebris`).
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::factory::{boolean, flags, int, last, real, uint};
use rsage_assets::data::{Catalog, Entry, Value, table};
use rsage_assets::{Error, Result};
use rsage_sim::ocl::{self, Generic, Nugget, Ocl};

/// The debris object every `CreateDebris` nugget creates.
pub const DEBRIS_TEMPLATE: &str = "GenericDebris";

/// `parseDebrisObjectNames`: the loop reads a second token after each name and drops
/// it, so only the first, third, ... names are kept.
fn names(fields: &[Entry], token: &str) -> Vec<String> {
    fields
        .iter()
        .filter(|e| e.token == token)
        .flat_map(|e| match &e.value {
            Value::Tokens(t) => t.iter().step_by(2).cloned().collect(),
            _ => vec![],
        })
        .collect()
}

fn generic(fields: &[Entry], objects: bool) -> Result<Generic> {
    let mut unsupported = vec![];
    for (token, on) in [
        ("SpreadFormation", boolean(fields, "SpreadFormation", false)),
        (
            "ContainInsideSourceObject",
            boolean(fields, "ContainInsideSourceObject", false),
        ),
        ("DiesOnBadLand", boolean(fields, "DiesOnBadLand", false)),
        (
            "InheritsVeterancy",
            boolean(fields, "InheritsVeterancy", false),
        ),
        ("InvulnerableTime", uint(fields, "InvulnerableTime", 0) > 0),
        ("PutInContainer", last(fields, "PutInContainer").is_some()),
        (
            "MinHealth/MaxHealth",
            real(fields, "MinHealth", 1.0) != 1.0 || real(fields, "MaxHealth", 1.0) != 1.0,
        ),
    ] {
        if on {
            unsupported.push(token.to_owned());
        }
    }
    let disposition = flags(
        fields,
        "Disposition",
        table::names("DebrisDispositionNames").expect("generated disposition names"),
        &["ON_GROUND_ALIGNED"],
    );
    let mut bits = 0;
    for name in &disposition {
        bits |= match name.as_str() {
            "LIKE_EXISTING" => ocl::LIKE_EXISTING,
            "ON_GROUND_ALIGNED" => ocl::ON_GROUND_ALIGNED,
            "SEND_IT_FLYING" => ocl::SEND_IT_FLYING,
            "SEND_IT_UP" => ocl::SEND_IT_UP,
            "SEND_IT_OUT" => ocl::SEND_IT_OUT,
            "RANDOM_FORCE" => ocl::RANDOM_FORCE,
            "FLOATING" => ocl::FLOATING,
            "INHERIT_VELOCITY" => ocl::INHERIT_VELOCITY,
            "WHIRLING" => ocl::WHIRLING,
            other => return Err(Error(format!("unknown disposition {other}"))),
        };
    }
    let offset = match last(fields, "Offset") {
        Some(Value::Reals(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => [0.0; 3],
    };
    // parseFrictionPerSec: the value per second becomes per frame.
    let extra_friction = match last(fields, "ExtraFriction") {
        Some(Value::Tokens(t)) if t.len() == 1 => {
            rsage_assets::ini::scan_real(&t[0])? * (1.0_f32 / 30.0)
        }
        _ => 0.0,
    };
    Ok(Generic {
        names: names(fields, if objects { "ObjectNames" } else { "ModelNames" }),
        names_are_objects: objects,
        count: int(fields, "Count", 1),
        offset,
        disposition: bits,
        intensity: real(fields, "DispositionIntensity", 0.0),
        spin_rate: real(fields, "SpinRate", -1.0),
        yaw_rate: real(fields, "YawRate", -1.0),
        roll_rate: real(fields, "RollRate", -1.0),
        pitch_rate: real(fields, "PitchRate", -1.0),
        min_magnitude: real(fields, "MinForceMagnitude", 0.0),
        max_magnitude: real(fields, "MaxForceMagnitude", 0.0),
        min_pitch: real(fields, "MinForcePitch", 0.0),
        max_pitch: real(fields, "MaxForcePitch", 0.0),
        mass: real(fields, "Mass", 0.0),
        extra_friction,
        min_frames: uint(fields, "MinLifetime", 0),
        max_frames: uint(fields, "MaxLifetime", 0),
        min_health: real(fields, "MinHealth", 1.0),
        max_health: real(fields, "MaxHealth", 1.0),
        orient_in_force_direction: boolean(fields, "OrientInForceDirection", false),
        requires_live_player: boolean(fields, "RequiresLivePlayer", false),
        skip_if_airborne: boolean(fields, "SkipIfSignificantlyAirborne", false),
        anim_sets: fields.iter().filter(|e| e.token == "AnimationSet").count() as u32,
        unsupported,
    })
}

/// The named list (the last definition replaces earlier ones, as `ocl.clear()` does).
pub fn load(catalog: &Catalog, name: &str) -> Result<Option<Ocl>> {
    let Some(block) = catalog.definitions("ObjectCreationList", name).pop() else {
        return Ok(None);
    };
    let mut nuggets = vec![];
    for e in &block.fields {
        nuggets.push(match (&e.token[..], &e.value) {
            ("CreateObject", Value::Block { fields, .. }) => {
                Nugget::Generic(Box::new(generic(fields, true)?))
            }
            ("CreateDebris", Value::Block { fields, .. }) => {
                Nugget::Generic(Box::new(generic(fields, false)?))
            }
            (other, _) => Nugget::Unsupported { name: other.into() },
        });
    }
    Ok(Some(Ocl { nuggets }))
}

/// Template names the list's nuggets create.
pub fn templates(ocl: &Ocl) -> Vec<String> {
    let mut out = vec![];
    for nugget in &ocl.nuggets {
        if let Nugget::Generic(g) = nugget {
            if g.names_are_objects {
                out.extend(g.names.iter().cloned());
            } else if !g.names.is_empty() {
                out.push(DEBRIS_TEMPLATE.to_owned());
            }
        }
    }
    out
}
