//! Simulation templates from the stock catalog: Object::Object's behavior array
//! (helpers, then template behaviors) with each module's ported constructor
//! effects on shared state. Original source copyright Electronic Arts; see
//! docs/LICENSE.md and docs/NOTICE.md.
use crate::definitions;
use rsage_assets::data::{Catalog, Entry, ThingTemplate as Thing, Value, table};
use rsage_assets::{Error, Result};
use rsage_sim::objects::{ConstructStep, ModuleData, ModuleSpec, ThingTemplate};
use rsage_sim::scheduler::{Phase, SLEEP_FOREVER, SLEEP_NONE};

// BaseType.h `3.14159265359f` rounds to the same f32.
const PI: f32 = std::f32::consts::PI;
const LOGICFRAMES_PER_SECOND: u32 = 30;

fn phase(name: &str) -> Result<Phase> {
    Ok(match name {
        "Initial" => Phase::Initial,
        "Physics" => Phase::Physics,
        "Normal" => Phase::Normal,
        "Final" => Phase::Final,
        _ => return Err(Error(format!("unknown update phase {name}"))),
    })
}
fn last<'a>(fields: &'a [Entry], token: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|e| e.token == token)
        .map(|e| &e.value)
}
fn uint(fields: &[Entry], token: &str, default: u32) -> u32 {
    match last(fields, token) {
        Some(Value::UInt(v)) => *v,
        _ => default,
    }
}
fn int(fields: &[Entry], token: &str, default: i32) -> i32 {
    match last(fields, token) {
        Some(Value::Int(v)) => *v,
        _ => default,
    }
}
fn real(fields: &[Entry], token: &str, default: f32) -> f32 {
    last(fields, token).and_then(Value::real).unwrap_or(default)
}
fn boolean(fields: &[Entry], token: &str, default: bool) -> bool {
    match last(fields, token) {
        Some(Value::Bool(v)) => *v,
        _ => default,
    }
}

/// Global data the constructors read (GameData / AIData, last definition wins).
pub struct Globals {
    base_regen_health_percent_per_second: f32,
    enable_repulsors: bool,
}
impl Globals {
    pub fn new(catalog: &Catalog) -> Self {
        let all = |kind: &str| -> Vec<Entry> {
            catalog
                .of_kind(kind)
                .flat_map(|b| b.fields.iter().cloned())
                .collect()
        };
        let game = all("GameData");
        let ai = all("AIData");
        Self {
            base_regen_health_percent_per_second: real(
                &game,
                "BaseRegenHealthPercentPerSecond",
                0.0,
            ),
            enable_repulsors: boolean(&ai, "EnableRepulsors", false),
        }
    }
}

/// Literal constructor effects of `class` (setWakeFrame / random draws).
fn constructor(
    class: &str,
    in_phase: Phase,
    f: &[Entry],
    thing: &Thing,
    globals: &Globals,
) -> Result<Vec<ConstructStep>> {
    use ConstructStep::*;
    let wake = |delay: u32| {
        vec![Wake {
            phase: in_phase,
            delay,
        }]
    };
    let random_wake = |lo: u32, hi: u32, at_least_one: bool| WakeRandom {
        phase: in_phase,
        lo: lo as i32,
        hi: hi as i32,
        at_least_one,
    };
    Ok(match class {
        "AIUpdateInterface"
        | "PhysicsBehavior"
        | "GrantStealthBehavior"
        | "CountermeasuresBehavior"
        | "PropagandaTowerBehavior"
        | "BunkerBusterBehavior"
        | "ParkingPlaceBehavior"
        | "FlightDeckBehavior"
        | "TechBuildingBehavior"
        | "MinefieldBehavior"
        | "SmartBombTargetHomingUpdate"
        | "WeaponBonusUpdate"
        | "PointDefenseLaserUpdate"
        | "PilotFindVehicleUpdate" => wake(SLEEP_NONE),
        "NeutronBlastBehavior"
        | "OverchargeBehavior"
        | "PoisonedBehavior"
        | "SupplyWarehouseCripplingBehavior"
        | "ToppleUpdate"
        | "RadiusDecalUpdate"
        | "FireSpreadUpdate"
        | "FlammableUpdate"
        | "CommandButtonHuntUpdate"
        | "DefaultProductionExitUpdate"
        | "SpawnPointProductionExitUpdate"
        | "SpyVisionUpdate"
        | "SpecialAbilityUpdate"
        | "SupplyCenterProductionExitUpdate"
        | "StickyBombUpdate"
        | "StructureToppleUpdate"
        | "StructureCollapseUpdate"
        | "PowerPlantUpdate" => wake(SLEEP_FOREVER),
        "SlowDeathBehavior" => {
            if int(f, "ProbabilityModifier", 10) < 1 {
                return Err(Error("ProbabilityModifier must be >= 1".into()));
            }
            wake(SLEEP_FOREVER)
        }
        "AutoHealBehavior" => {
            if boolean(f, "StartsActive", false) {
                vec![random_wake(1, uint(f, "HealingDelay", u32::MAX), false)]
            } else {
                wake(SLEEP_FOREVER)
            }
        }
        "BaseRegenerateUpdate" => wake(if globals.base_regen_health_percent_per_second == 0.0 {
            SLEEP_FOREVER
        } else {
            SLEEP_NONE
        }),
        "StealthDetectorUpdate" => {
            if boolean(f, "InitiallyDisabled", false) {
                wake(SLEEP_FOREVER)
            } else {
                vec![random_wake(1, uint(f, "DetectionRate", 1), false)]
            }
        }
        "StealthUpdate" => vec![
            ClientReal { lo: 0.0, hi: PI },
            Wake {
                phase: in_phase,
                delay: if boolean(f, "GrantedBySpecialPower", false) {
                    SLEEP_FOREVER
                } else {
                    SLEEP_NONE
                },
            },
        ],
        // calcSleepDelay; LifetimeUpdate's hulk override defaults to -1 (unused).
        "DeletionUpdate" | "LifetimeUpdate" => {
            vec![random_wake(
                uint(f, "MinLifetime", 0),
                uint(f, "MaxLifetime", 0),
                true,
            )]
        }
        "HordeUpdate" => vec![random_wake(
            1,
            uint(f, "UpdateRate", LOGICFRAMES_PER_SECOND),
            false,
        )],
        "EnemyNearUpdate" | "CheckpointUpdate" => vec![LogicInt {
            lo: 0,
            hi: uint(f, "ScanDelayTime", LOGICFRAMES_PER_SECOND) as i32,
        }],
        "EMPUpdate" => vec![
            LogicReal {
                lo: real(f, "TargetScaleMin", 1.0),
                hi: real(f, "TargetScaleMax", 1.0),
            },
            LogicReal { lo: -PI, hi: PI },
        ],
        "ParachuteContain" => {
            let pitch = real(f, "PitchRateMax", 0.0);
            let roll = real(f, "RollRateMax", 0.0);
            vec![
                LogicReal {
                    lo: -pitch,
                    hi: pitch,
                },
                LogicReal {
                    lo: -roll,
                    hi: roll,
                },
            ]
        }
        "MobMemberSlavedUpdate" => vec![
            LogicInt { lo: 0, hi: 20 },
            LogicReal { lo: 0.2, hi: 0.4 },
            LogicReal { lo: 0.2, hi: 0.4 },
            LogicReal { lo: 0.2, hi: 0.4 },
        ],
        _ => {
            return Err(Error(format!(
                "{}: constructor effects of {class} are not ported",
                thing.name
            )));
        }
    })
}

/// Object::Object helper modules, in creation order. Each helper's ObjectHelper
/// base constructor wakes FOREVER while getUpdatePhase() still resolves to NORMAL.
fn helpers(thing: &Thing, catalog: &Catalog, globals: &Globals) -> Vec<ModuleSpec> {
    use ConstructStep::Wake;
    let helper = |name: &str, tag: &str, final_phase: Phase, derived: Option<(Phase, u32)>| {
        let mut construct = vec![Wake {
            phase: Phase::Normal,
            delay: SLEEP_FOREVER,
        }];
        construct.extend(derived.map(|(phase, delay)| Wake { phase, delay }));
        ModuleSpec {
            data: ModuleData::Stub {
                tag: tag.into(),
                name: name.into(),
            },
            interfaces: rsage_sim::objects::MODULEINTERFACE_UPDATE,
            phase: final_phase,
            construct,
            helper: true,
        }
    };
    let n = Phase::Normal;
    let mut out = vec![helper("ObjectSMCHelper", "ModuleTag_SMCHelper", n, None)];
    if !thing
        .behaviors
        .iter()
        .any(|m| m.module.name == "InactiveBody")
    {
        out.push(helper(
            "StatusDamageHelper",
            "ModuleTag_StatusDamageHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
        out.push(helper(
            "SubdualDamageHelper",
            "ModuleTag_SubdualDamageHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
    }
    if globals.enable_repulsors && thing.is_kind_of("CAN_BE_REPULSED") {
        out.push(helper(
            "ObjectRepulsorHelper",
            "ModuleTag_RepulsorHelper",
            n,
            None,
        ));
    }
    if !thing.is_kind_of("SHRUBBERY") {
        out.push(helper(
            "ObjectDefectionHelper",
            "ModuleTag_DefectionHelper",
            n,
            None,
        ));
    }
    // canPossiblyHaveAnyWeapon: a weapon slot names an existing weapon template.
    let any_weapon = thing.weapon_sets.iter().flatten().any(|e| {
        matches!(&e.value, Value::Slot(_, name) if !catalog.definitions("Weapon", name).is_empty())
    });
    if any_weapon {
        let f = Phase::Final;
        out.push(helper(
            "ObjectWeaponStatusHelper",
            "ModuleTag_WeaponStatusHelper",
            f,
            Some((f, SLEEP_NONE)),
        ));
        out.push(helper(
            "FiringTracker",
            "ModuleTag_FiringTrackerHelper",
            f,
            Some((f, SLEEP_FOREVER)),
        ));
        out.push(helper(
            "TempWeaponBonusHelper",
            "ModuleTag_TempWeaponBonusHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
    }
    out
}

/// The simulation template for one catalog thing template.
pub fn template(catalog: &Catalog, globals: &Globals, thing: &Thing) -> Result<ThingTemplate> {
    let definitions = definitions::load_named(catalog, thing, true).ok();
    let attack = definitions.as_ref().is_some_and(|d| d.range.is_some());
    let mut modules = helpers(thing, catalog, globals);
    for m in &thing.behaviors {
        let entry = table::module(&m.module.name, m.module.kind)
            .ok_or_else(|| Error(format!("unregistered module {}", m.module.name)))?;
        let fields = &m.module.fields;
        let mut construct = vec![];
        for (class, in_phase) in entry.constructors {
            construct.extend(constructor(
                class,
                phase(in_phase)?,
                fields,
                thing,
                globals,
            )?);
        }
        let tag = m.module.tag.clone();
        let data = match m.module.name.as_str() {
            "ActiveBody" => ModuleData::ActiveBody {
                tag,
                max_health: real(fields, "MaxHealth", 0.0),
                initial_health: real(fields, "InitialHealth", 0.0),
            },
            "AIUpdateInterface" if attack => ModuleData::AttackUpdate { tag },
            name => ModuleData::Stub {
                tag,
                name: name.into(),
            },
        };
        modules.push(ModuleSpec {
            data,
            interfaces: entry.interfaces,
            phase: phase(entry.phase)?,
            construct,
            helper: false,
        });
    }
    Ok(ThingTemplate {
        name: thing.name.clone(),
        definitions,
        modules,
        build_variations: match thing.field("BuildVariations") {
            Some(Value::Strings(v)) => v.clone(),
            _ => vec![],
        },
        draw: crate::templates::draw(thing)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_generated_constructor_effect_is_ported() {
        let thing = Thing::default();
        let globals = Globals {
            base_regen_health_percent_per_second: 0.0,
            enable_repulsors: false,
        };
        // Draw/client-update modules belong to the client Drawable (not built here;
        // W3DPoliceCarDraw draws from the client stream there).
        let behaviors = rsage_assets::data::tables::MODULES
            .iter()
            .filter(|m| m.kind == rsage_assets::data::table::ModuleKind::Behavior);
        for m in behaviors {
            for (class, in_phase) in m.constructors {
                let steps = constructor(class, phase(in_phase).unwrap(), &[], &thing, &globals)
                    .unwrap_or_else(|e| panic!("{}: {}", m.name, e.0));
                assert!(!steps.is_empty(), "{class}");
                if steps.iter().any(|s| {
                    matches!(
                        s,
                        ConstructStep::Wake { .. } | ConstructStep::WakeRandom { .. }
                    )
                }) {
                    assert!(
                        m.interfaces & rsage_sim::objects::MODULEINTERFACE_UPDATE != 0,
                        "{class}"
                    );
                }
            }
        }
    }
}
