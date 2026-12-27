//! Synthetic definition-loading rules (constructed INI text, no game content).
use rgenerals_assets::data::{Catalog, Things, Value, table};

fn catalog(files: &[(&str, &str)]) -> rgenerals_assets::Result<Catalog> {
    let mut c = Catalog::empty();
    for (path, text) in files {
        c.load_file(text.as_bytes(), path)?;
    }
    Ok(c)
}
fn things(files: &[(&str, &str)]) -> rgenerals_assets::Result<Things> {
    Things::build(&catalog(files)?)
}
fn names(t: &rgenerals_assets::data::ThingTemplate) -> Vec<String> {
    t.modules()
        .map(|m| format!("{} {}", m.module.name, m.module.tag))
        .collect()
}
const DEFAULT: &str = "Object DefaultThingTemplate\n\
    InheritableModule\n Behavior = AutoHealBehavior ModuleTag_DefaultAutoHealBehavior\n  HealingAmount = 1\n End\n End\n\
    Behavior = PhysicsBehavior DefaultPhysics\n End\n\
    ArmorSet\n Conditions = None\n Armor = DefaultArmor\n End\n\
    KindOf = SELECTABLE\n\
    End\n";

#[test]
fn generated_tables_cover_the_original_registries() {
    assert!(
        table::table("ThingTemplate::s_objectFieldParseTable")
            .fields
            .len()
            > 80
    );
    let ai = table::module("AIUpdateInterface", table::ModuleKind::Behavior).unwrap();
    assert!(ai.ai && ai.interfaces & 1 != 0);
    let body = table::module("ActiveBody", table::ModuleKind::Behavior).unwrap();
    assert_eq!(body.interfaces, table::MODULEINTERFACE_BODY);
    assert!(table::module("W3DModelDraw", table::ModuleKind::Draw).is_some());
    assert!(table::module("W3DModelDraw", table::ModuleKind::Behavior).is_none());
    assert!(
        table::names("TheWeaponSlotTypeNames")
            .unwrap()
            .starts_with(&["PRIMARY", "SECONDARY"])
    );
    assert!(
        table::bit_names("KindOfMaskType::parseFromINI")
            .unwrap()
            .contains(&"INFANTRY")
    );
}

#[test]
fn fields_follow_original_parsers_and_errors_name_file_and_line() {
    let c = catalog(&[(
        "data/ini/weapon.ini",
        "Weapon Gun ; comment\n  PrimaryDamage = 12.5\n  DelayBetweenShots = Min:100 Max:250\n  ClipReloadTime = 700\n  \
         WeaponSpeed = 600\n  DamageType = SMALL_ARMS\n  RadiusDamageAffects = ALLIES ENEMIES\nEND\n",
    )])
    .unwrap();
    let w = &c.definitions("Weapon", "Gun")[0].fields;
    let get = |t: &str| &w.iter().find(|e| e.token == t).unwrap().value;
    assert_eq!(get("PrimaryDamage").real(), Some(12.5));
    assert!(matches!(get("DelayBetweenShots"), Value::Ints(v) if v == &[3, 8]));
    assert!(matches!(get("ClipReloadTime"), Value::UInt(21)));
    assert_eq!(get("WeaponSpeed").real(), Some(600.0 * (1.0 / 30.0)));
    assert!(matches!(get("DamageType"), Value::Index(_)));
    let e = catalog(&[("a.ini", "Weapon Gun\n PrimaryDamage = 1\n Bogus = 2\nEnd\n")])
        .err()
        .unwrap()
        .0;
    assert!(
        e.starts_with("a.ini:3:") && e.contains("unknown field 'Bogus'"),
        "{e}"
    );
    let e = catalog(&[("a.ini", "Weapon Gun\n PrimaryDamage = 1\n")])
        .err()
        .unwrap()
        .0;
    assert!(e.contains("missing END"), "{e}");
    let e = catalog(&[("a.ini", "weapon Gun\nEnd\n")]).err().unwrap().0;
    assert!(e.contains("unknown block 'weapon'"), "{e}");
    let e = catalog(&[(
        "a.ini",
        "Weapon Gun\n RadiusDamageAffects = ALLIES +ENEMIES\nEnd\n",
    )])
    .err()
    .unwrap()
    .0;
    assert!(e.contains("mix normal and +-"), "{e}");
    let e = catalog(&[("a.ini", "Weapon Gun\n DamageType = LASERS\nEnd\n")])
        .err()
        .unwrap()
        .0;
    assert!(e.contains("not a valid member"), "{e}");
}

#[test]
fn objects_copy_the_default_template_and_apply_module_overrides() {
    let t = things(&[(
        "o.ini",
        &format!(
            "{DEFAULT}Object Tank\n KindOf = +VEHICLE\n IsTrainable = Yes\n\
             Behavior = PhysicsBehavior Own\n End\n\
             Body = ActiveBody Body\n MaxHealth = 10\n End\n\
             Behavior = AIUpdateInterface AI\n End\n Locomotor = SET_NORMAL Loco\nEnd\n\
             Object Plain\nEnd\n"
        ),
    )])
    .unwrap();
    let tank = t.get("Tank").unwrap();
    // The inheritable default survives; the default physics is replaced by the
    // object's own module sharing its interface mask.
    assert_eq!(
        names(tank),
        [
            "AutoHealBehavior ModuleTag_DefaultAutoHealBehavior",
            "PhysicsBehavior Own",
            "ActiveBody Body",
            "AIUpdateInterface AI"
        ]
    );
    assert_eq!(tank.kind_of(), ["SELECTABLE", "VEHICLE"]);
    assert_eq!(tank.armor_sets.len(), 1);
    assert_eq!(tank.locomotors, [["SET_NORMAL", "Loco"]]);
    let plain = t.get("Plain").unwrap();
    assert!(plain.modules().all(|m| m.copied_from_default));
    assert_eq!(plain.id, 3);
    // Untrainable objects drop the inheritable default auto-heal when adding an update.
    let t = things(&[(
        "o.ini",
        &format!("{DEFAULT}Object Rock\n Behavior = PhysicsBehavior P\n End\nEnd\n"),
    )])
    .unwrap();
    assert_eq!(names(t.get("Rock").unwrap()), ["PhysicsBehavior P"]);
}

#[test]
fn add_remove_replace_and_reskin_follow_thing_template_rules() {
    let base = "Object A\n Behavior = PhysicsBehavior P1\n End\n Draw = W3DModelDraw D1\n End\n Geometry = BOX\nEnd\n";
    let t = things(&[(
        "o.ini",
        &format!(
            "{base}Object A\n AddModule\n  Behavior = AIUpdateInterface AI\n  End\n End\n \
             ReplaceModule P1\n  Behavior = PhysicsBehavior P2\n  End\n End\n RemoveModule D1\nEnd\n\
             ObjectReskin B A\n Draw = W3DModelDraw D2\n End\n Geometry = CYLINDER\nEnd\n"
        ),
    )])
    .unwrap();
    // ReplaceModule erases the old entry and appends the new one.
    assert_eq!(
        names(t.get("A").unwrap()),
        ["AIUpdateInterface AI", "PhysicsBehavior P2"]
    );
    let b = t.get("B").unwrap();
    assert_eq!(b.reskinned_from.as_deref(), Some("A"));
    assert_eq!(
        names(b),
        [
            "AIUpdateInterface AI",
            "PhysicsBehavior P2",
            "W3DModelDraw D2"
        ]
    );
    let geometry = |t: &rgenerals_assets::data::ThingTemplate| match t.field("Geometry") {
        Some(Value::Index(i)) => table::names("GeometryNames").unwrap()[*i as usize],
        _ => "",
    };
    assert_eq!(geometry(b), "CYLINDER");
    for (text, message) in [
        (
            "Object A\n RemoveModule Missing\nEnd\n",
            "RemoveModule Missing was not found",
        ),
        (
            "Object A\n Behavior = PhysicsBehavior P\n End\n ReplaceModule P\n  Behavior = AIUpdateInterface Q\n  End\n End\nEnd\n",
            "same type",
        ),
        (
            "Object A\n Behavior = PhysicsBehavior P\n End\n ReplaceModule P\n  Behavior = PhysicsBehavior P\n  End\n End\nEnd\n",
            "new, unique tag",
        ),
        (
            "Object A\n Locomotor = SET_NORMAL X\nEnd\n",
            "without an AIUpdate",
        ),
        (
            "ObjectReskin B Missing\nEnd\n",
            "must come after the original Object",
        ),
        (
            "Object A\n Behavior = ActiveBody B\n End\nEnd\n",
            "No Body allowed here",
        ),
        (
            "Object A\n Body = PhysicsBehavior B\n End\nEnd\n",
            "Only Body allowed here",
        ),
        (
            "Object A\n Behavior = NoSuchModule B\n End\nEnd\n",
            "unknown Behavior module 'NoSuchModule'",
        ),
        (
            "Object A\nEnd\nObjectReskin B A\n Behavior = PhysicsBehavior P\n End\nEnd\n",
            "unknown field 'Behavior'",
        ),
    ] {
        let e = things(&[("o.ini", text)]).err().unwrap().0;
        assert!(e.contains(message), "{message}: {e}");
    }
}

/// Source-derived W3DModelDrawModuleData::parseConditionState: condition names match
/// without case (ModelConditionFlags, stricmp), and a bare ConditionState is the blank
/// set, like `None`; flag lists keep the names' listed spelling.
#[test]
fn condition_states_read_their_flags_without_case() {
    let c = catalog(&[(
        "o.ini",
        "Object A\n Draw = W3DModelDraw D\n  ConditionState\n   Model = M\n  End\n  \
         ConditionState = None\n   Model = M\n  End\n  \
         ConditionState = reallyDamaged Rubble\n   Model = M\n  End\n  \
         AliasConditionState = snow\n End\nEnd\n",
    )])
    .unwrap();
    let a = Things::build(&c).unwrap();
    let draw = &a.get("A").unwrap().draws[0].module;
    let args: Vec<_> = draw.fields[..3]
        .iter()
        .map(|f| match &f.value {
            Value::Block { args, .. } => args.clone(),
            _ => panic!(),
        })
        .collect();
    assert_eq!(
        args,
        [vec!["NONE"], vec!["NONE"], vec!["REALLYDAMAGED", "RUBBLE"]]
    );
    assert!(matches!(&draw.fields[3].value, Value::Flags(f) if f == &["SNOW"]));
}

#[test]
fn nested_blocks_use_their_own_tables() {
    let c = catalog(&[(
        "o.ini",
        "Object A\n Draw = W3DModelDraw D\n  DefaultConditionState\n   Model = MODEL\n  End\n  \
         ConditionState = USING_WEAPON_A\n   Animation = MODEL.FIRE\n   AnimationMode = LOOP\n  End\n  \
         AliasConditionState = DAMAGED\n End\n UnitSpecificSounds\n  AnyName = SomeSound\n End\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Gun\n End\nEnd\n",
    )])
    .unwrap();
    let a = Things::build(&c).unwrap();
    let a = a.get("A").unwrap();
    let draw = &a.draws[0].module;
    assert_eq!(draw.fields.len(), 3);
    assert!(matches!(&draw.fields[2].value, Value::Flags(f) if f == &["DAMAGED"]));
    assert!(matches!(&a.weapon_sets[0][1].value, Value::Slot(0, w) if w == "Gun"));
    assert!(
        matches!(a.field("UnitSpecificSounds"), Some(Value::Block { fields, .. }) if fields[0].token == "AnyName")
    );
}
