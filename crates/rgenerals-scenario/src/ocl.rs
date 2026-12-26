//! ObjectCreationList definitions from the stock catalog: creation, delivery,
//! weapon, random-force and attack nuggets.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::factory::{boolean, flags, int, last, real, uint};
use rgenerals_assets::data::{Catalog, Entry, Value, table};
use rgenerals_assets::{Error, Result};
use rgenerals_sim::ocl::{self, Delivery, Generic, Nugget, Ocl};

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
            rgenerals_assets::ini::scan_real(&t[0])? * (1.0_f32 / 30.0)
        }
        _ => 0.0,
    };
    Ok(Generic {
        names: names(fields, if objects { "ObjectNames" } else { "ModelNames" }),
        names_are_objects: objects,
        contain_inside: boolean(fields, "ContainInsideSourceObject", false),
        preserve_layer: boolean(fields, "PreserveLayer", true),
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
        inherits_veterancy: boolean(fields, "InheritsVeterancy", false),
        invulnerable_frames: uint(fields, "InvulnerableTime", 0),
        put_in_container: text(fields, "PutInContainer"),
        skip_if_airborne: boolean(fields, "SkipIfSignificantlyAirborne", false),
        ignore_primary: boolean(fields, "IgnorePrimaryObstacle", false),
        fade: if boolean(fields, "FadeOut", false) {
            Some((false, uint(fields, "FadeTime", 0)))
        } else if boolean(fields, "FadeIn", false) {
            Some((true, uint(fields, "FadeTime", 0)))
        } else {
            None
        },
        anim_sets: fields
            .iter()
            .filter(|e| e.token == "AnimationSet")
            .filter_map(|e| {
                let t: Vec<String> = match &e.value {
                    Value::Tokens(t) | Value::Strings(t) => t.clone(),
                    Value::Str(s) => s.split_whitespace().map(str::to_owned).collect(),
                    _ => vec![],
                };
                Some([t.first()?.clone(), t.get(1)?.clone(), t.get(2)?.clone()])
            })
            .collect(),
        fx_final: text(fields, "FXFinal").filter(|s| !s.eq_ignore_ascii_case("NONE")),
        spread_formation: boolean(fields, "SpreadFormation", false).then(|| {
            [
                real(fields, "MinDistanceAFormation", 0.0),
                real(fields, "MinDistanceBFormation", 0.0),
                real(fields, "MaxDistanceFormation", 0.0),
            ]
        }),
        dies_on_bad_land: boolean(fields, "DiesOnBadLand", false),
        fade_sounds: text(fields, "FadeSound")
            .map(|sound| {
                ["FadeIn", "FadeOut"]
                    .iter()
                    .filter(|t| boolean(fields, t, false))
                    .map(|_| sound.clone())
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub(crate) fn text_field(fields: &[Entry], token: &str) -> Option<String> {
    text(fields, token)
}
fn text(fields: &[Entry], token: &str) -> Option<String> {
    match last(fields, token)? {
        Value::Str(s) => Some(s.clone()),
        Value::Tokens(t) | Value::Strings(t) => t.first().cloned(),
        _ => None,
    }
}
/// `DeliverPayloadNugget::parse`; the locomotor values come from the host's template.
fn delivery(fields: &[Entry]) -> Delivery {
    let coord = |token: &str| match last(fields, token) {
        Some(Value::Reals(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => [0.0; 3],
    };
    let payload = fields
        .iter()
        .filter(|e| e.token == "Payload")
        .filter_map(|e| match &e.value {
            Value::Tokens(t) | Value::Strings(t) => Some((
                t.first()?.clone(),
                t.get(1).and_then(|n| n.parse().ok()).unwrap_or(1),
            )),
            Value::Str(s) => Some((s.clone(), 1)),
            _ => None,
        })
        .collect();
    Delivery {
        transport: text(fields, "Transport").unwrap_or_default(),
        // INI::parseUnsignedInt.
        formation_size: uint(fields, "FormationSize", 1) as i32,
        formation_spacing: real(fields, "FormationSpacing", 25.0),
        convergence_factor: real(fields, "WeaponConvergenceFactor", 0.0),
        error_radius: real(fields, "WeaponErrorRadius", 0.0),
        payload,
        put_in_container: text(fields, "PutInContainer"),
        distance_to_target: real(fields, "DeliveryDistance", 0.0),
        pre_open_distance: real(fields, "PreOpenDistance", 0.0),
        max_attempts: int(fields, "MaxAttempts", 0),
        drop_offset: coord("DropOffset"),
        drop_variance: coord("DropVariance"),
        drop_delay: uint(fields, "DropDelay", 0),
        delay_max: uint(fields, "DelayDeliveryMax", 0),
        sub_object: text(fields, "VisibleSubObjectBaseName"),
        drop_bone: text(fields, "VisibleDropBoneBaseName"),
        drop_bones: vec![],
        fire_weapon: boolean(fields, "FireWeapon", false),
        self_destruct: boolean(fields, "SelfDestructObject", false),
        visible_bones: int(fields, "VisibleNumBones", 0),
        visible_template: text(fields, "VisiblePayloadTemplateName"),
        visible_weapon: text(fields, "VisiblePayloadWeaponTemplate"),
        visible_per_interval: int(fields, "VisibleItemsDroppedPerInterval", 1),
        inherit_velocity: boolean(fields, "InheritTransportVelocity", false),
        parachute_directly: boolean(fields, "ParachuteDirectly", false),
        dive_start_distance: real(fields, "DiveStartDistance", 0.0),
        dive_end_distance: real(fields, "DiveEndDistance", 0.0),
        strafing_slot: text(fields, "StrafingWeaponSlot").and_then(|s| match &s[..] {
            "PRIMARY" => Some(0),
            "SECONDARY" => Some(1),
            "TERTIARY" => Some(2),
            _ => None,
        }),
        strafe_fx: text(fields, "StrafeWeaponFX"),
        start_at_preferred_height: boolean(fields, "StartAtPreferredHeight", true),
        start_at_max_speed: boolean(fields, "StartAtMaxSpeed", false),
        exit_pitch_rate: real(fields, "ExitPitchRate", 0.0),
        decal: fields.iter().any(|e| e.token == "DeliveryDecal").then(|| {
            (
                crate::templates::radius_decal_field(fields, "DeliveryDecal"),
                real(fields, "DeliveryDecalRadius", 0.0),
            )
        }),
        ..Default::default()
    }
}

/// `DeliverPayloadAIUpdate::deliverPayloadViaModuleData`'s DeliverPayloadData: the
/// module's DoorDelay, PutInContainer, DeliveryDistance, MaxAttempts, DropDelay,
/// DropOffset, DropVariance and delivery decal over the data's defaults (scripted
/// reinforcements only).
pub fn module_delivery(fields: &[Entry]) -> Delivery {
    let coord = |token: &str| match last(fields, token) {
        Some(Value::Reals(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => [0.0; 3],
    };
    Delivery {
        door_delay: uint(fields, "DoorDelay", 0),
        put_in_container: text(fields, "PutInContainer"),
        distance_to_target: real(fields, "DeliveryDistance", 0.0),
        max_attempts: int(fields, "MaxAttempts", 0),
        drop_delay: uint(fields, "DropDelay", 0),
        delay_max: 0,
        sub_object: None,
        drop_bone: None,
        drop_bones: vec![],
        drop_offset: coord("DropOffset"),
        drop_variance: coord("DropVariance"),
        decal: fields.iter().any(|e| e.token == "DeliveryDecal").then(|| {
            (
                crate::templates::radius_decal_field(fields, "DeliveryDecal"),
                real(fields, "DeliveryDecalRadius", 0.0),
            )
        }),
        ..Default::default()
    }
}

/// The named list (the last definition replaces earlier ones, as `ocl.clear()` does).
/// An undefined name (stock ChemicalGeneral.ini's `Chem_PoisonFieldGammaLarge`
/// SlowDeath OCL) is `INI::parseObjectCreationList`'s null list, which creates
/// nothing: an empty list.
pub fn load(catalog: &Catalog, name: &str) -> Result<Option<Ocl>> {
    let Some(block) = catalog.definitions("ObjectCreationList", name).pop() else {
        return Ok(Some(Ocl::default()));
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
            ("DeliverPayload", Value::Block { fields, .. }) => {
                Nugget::DeliverPayload(Box::new(delivery(fields)))
            }
            ("FireWeapon", Value::Block { fields, .. }) => Nugget::FireWeapon {
                weapon: text(fields, "Weapon").unwrap_or_default(),
            },
            ("ApplyRandomForce", Value::Block { fields, .. }) => Nugget::ApplyRandomForce {
                spin_rate: real(fields, "SpinRate", 0.0),
                min_magnitude: real(fields, "MinForceMagnitude", 0.0),
                max_magnitude: real(fields, "MaxForceMagnitude", 0.0),
                min_pitch: real(fields, "MinForcePitch", 0.0),
                max_pitch: real(fields, "MaxForcePitch", 0.0),
            },
            ("Attack", Value::Block { fields, .. }) => Nugget::Attack {
                slot: match text(fields, "WeaponSlot").as_deref() {
                    Some("SECONDARY") => 1,
                    Some("TERTIARY") => 2,
                    _ => 0,
                },
                shots: int(fields, "NumberOfShots", 1),
            },
            (other, _) => Nugget::Unsupported { name: other.into() },
        });
    }
    Ok(Some(Ocl { nuggets }))
}

/// Template names the list's nuggets create.
pub fn templates(catalog: &Catalog, ocl: &Ocl) -> Vec<String> {
    let mut out = vec![];
    for nugget in &ocl.nuggets {
        match nugget {
            Nugget::Generic(g) => {
                if g.names_are_objects {
                    out.extend(g.names.iter().cloned());
                } else if !g.names.is_empty() {
                    out.push(DEBRIS_TEMPLATE.to_owned());
                }
                out.extend(g.put_in_container.clone());
            }
            Nugget::DeliverPayload(d) => {
                out.push(d.transport.clone());
                out.extend(d.payload.iter().map(|(name, _)| name.clone()));
                out.extend(d.put_in_container.clone());
                out.extend(d.visible_template.clone());
            }
            // A FireWeapon nugget's projectile weapon creates its shell.
            Nugget::FireWeapon { weapon } => {
                out.extend(
                    crate::definitions::temp_weapon(catalog, weapon).and_then(|w| w.projectile),
                );
            }
            _ => {}
        }
    }
    out
}
