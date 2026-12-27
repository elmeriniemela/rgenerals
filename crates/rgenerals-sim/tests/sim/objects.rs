use rgenerals_sim::{
    Definitions, RULES,
    ai::{AI_ATTACK_OBJECT, AI_DEAD, AI_IDLE, AI_MOVE_TO},
    geometry::RangeDefinition,
    objects::*,
    scheduler::{Phase, SLEEP_FOREVER, SLEEP_NONE},
};
use std::sync::Arc;

fn spec(
    data: ModuleData,
    interfaces: u32,
    phase: Phase,
    construct: Vec<ConstructStep>,
) -> ModuleSpec {
    ModuleSpec {
        data,
        interfaces,
        phase,
        construct,
        created: vec![],
        helper: false,
    }
}
fn ai() -> ModuleSpec {
    spec(
        ModuleData::AiUpdate {
            tag: "ai".into(),
            dozer_bored_frames: None,
            dozer: None,
            forbid_player_commands: false,
            locomotor_sleep: SLEEP_FOREVER,
            force_idle_frames: 1,
            mood: None,
            turrets: vec![],
            jet: None,
            chinook: None,
            hack: None,
            deploy: None,
            assault: None,
            wander: false,
            deliver: false,
            script_delivery: None,
            railed: None,
            flight_deck: false,
            transport: false,
        },
        MODULEINTERFACE_UPDATE,
        Phase::Initial,
        vec![],
    )
}
fn select(tick: u32, player: u32, objects: &[u32]) -> MessageRecord {
    MessageRecord {
        tick,
        player,
        message: Message::CreateSelectedGroup {
            new_group: true,
            objects: objects.to_vec(),
        },
    }
}
fn order(tick: u32, player: u32, message: Message) -> MessageRecord {
    MessageRecord {
        tick,
        player,
        message,
    }
}
fn body() -> ModuleSpec {
    spec(
        ModuleData::ActiveBody {
            tag: "body".into(),
            max_health: 180.0,
            initial_health: 180.0,
            hive: vec![],
            swallow: vec![],
            subdual: None,
            life: Default::default(),
        },
        MODULEINTERFACE_BODY,
        Phase::Normal,
        vec![],
    )
}
fn setup() -> (Scenario, Arc<[ThingTemplate]>) {
    let definitions = Definitions {
        unit: "unit".into(),
        weapon_slots: None,
        excluded_modules: vec![],
        weapon_lock_shared: false,
        reload_time_shared: false,
        slots: [
            Some(rgenerals_sim::SlotWeapon {
                weapon: "gun".into(),
                damage: 5.0,
                damage_type: rgenerals_sim::damage_types::DamageType::SmallArms,
                delay_frames: 3,
                reload_frames: 21,
                clip_size: 3,
                pre_attack_delay: 0,
                pre_attack_per_clip: false,
                pre_attack_per_attack: false,
                leech_range: false,
                scatter_targets: vec![],
                request_assist_range: 0.0,
                continue_attack_range: 0.0,
                death_type: "NORMAL".into(),
                projectile: None,
                bonus: None,
                anti: rgenerals_sim::weapon_set::ANTI_GROUND,
                auto_reload_when_idle: 0,
                follows_waypoints: false,
                continuous_fire: [i32::MAX; 2],
                continuous_fire_coast: 0,
                aim_delta: 0.0,
                return_to_base: false,
                shows_ammo_pips: false,
                damage_status: None,
                attack_garrisoned: false,
                weapon_speed: None,
                laser_scatter: None,
                fire_ocl: Default::default(),
                blast: None,
                blast_at_self: false,
                delay_max: 0,
                range: Some(RangeDefinition {
                    attack_range: 100.0,
                    minimum_range: 0.0,
                    bounding_circle_radius: 7.0,
                }),
            }),
            None,
            None,
        ],
    };
    let update = MODULEINTERFACE_UPDATE;
    let template = ThingTemplate {
        name: "unit".into(),
        weapon_sets: vec![rgenerals_sim::weapon_set::SetSpec {
            definitions: Some(definitions),
            ..Default::default()
        }],
        armor_sets: vec![rgenerals_sim::armor::SetSpec {
            armor: Some(rgenerals_sim::armor::ArmorTable::default()),
            ..Default::default()
        }],
        modules: vec![
            body(),
            spec(
                ModuleData::DiagnosticSleep {
                    tag: "counter".into(),
                    frames: 7,
                },
                update,
                Phase::Normal,
                vec![],
            ),
            ai(),
        ],
        kind_of: vec!["SELECTABLE".into()],
        ..Default::default()
    };
    let objects = [(91, 1, 0.0), (7, 2, 100.0), (42, 2, 1000.0)]
        .into_iter()
        .map(|(id, player, x)| Setup {
            id: Some(id),
            player,
            unit: "unit".into(),
            position: [x, 0.0, 0.0],
            angle: 0.0,
            module_tags: None,
            team: None,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
        })
        .collect();
    (
        Scenario {
            schema_version: 2,
            rules: RULES.into(),
            seed: 7,
            tick_limit: 400,
            objects,
            messages: vec![
                select(0, 1, &[91]),
                order(0, 1, Message::DoAttackObject { target: 7 }),
            ],
            ..Default::default()
        },
        vec![template].into(),
    )
}
#[test]
fn modules_own_sleep_and_survive_heap_reordering_health_zero_and_explicit_destruction() {
    let (s, t) = setup();
    let mut w = World::new(&s, t).unwrap();
    assert_eq!(w.module_refs()[0].object, 91);
    assert_eq!(w.module_refs()[0].slot, 1);
    assert_eq!(w.module_refs()[1].object, 91);
    assert_eq!(w.module_refs()[1].slot, 2);
    for _ in 0..2 {
        w.step(|_| {});
    }
    assert_eq!(w.scheduler().modules()[0].next_frame(), 8);
    assert_eq!(w.scheduler().modules()[1].next_frame(), 2);
    let mut reference = w.clone();
    for _ in 2..400 {
        w.step(|_| {});
        reference.step(|_| {});
        assert_eq!(w.checksum(), reference.checksum());
    }
    assert_eq!(w.object(7).unwrap().actor.health, 0.0);
    assert_eq!(w.scheduler().heap().len(), 6); // death is not object/module destruction
    w.destroy(91).unwrap();
    assert_eq!(w.scheduler().heap().len(), 4);
    assert!(w.object(91).is_none());
    assert_eq!(w.object(7).unwrap().actor.id, 7);
    for _ in 0..30 {
        w.step(|_| {});
    }
    assert_eq!(w.object(42).unwrap().actor.shots, 0);
}
#[test]
fn queued_messages_replay_like_scripted_ones() {
    let (mut s, t) = setup();
    s.messages = vec![
        select(0, 1, &[91]),
        order(40, 1, Message::DoAttackObject { target: 7 }),
        order(40, 1, Message::DoStop),
        order(90, 1, Message::DoAttackObject { target: 42 }),
    ];
    let scripted = World::new(&s, t.clone()).unwrap();
    // The session starts with the first and last messages; the others are input.
    let input = s.messages[1..3].to_vec();
    s.messages = vec![s.messages[0].clone(), s.messages[3].clone()];
    let mut live = World::new(&s, t).unwrap();
    let mut replay = scripted.clone();
    assert_eq!(
        live.checksum(),
        replay.checksum(),
        "messages are not identity"
    );
    for tick in 0..200 {
        if tick == 40 {
            assert!(live.queue_message(order(39, 1, Message::DoStop)).is_err());
            assert!(live.queue_message(order(40, 0, Message::DoStop)).is_err());
            for m in &input {
                live.queue_message(m.clone()).unwrap();
            }
        }
        live.step(|_| {});
        replay.step(|_| {});
        assert_eq!(live.checksum(), replay.checksum(), "tick {tick}");
    }
    assert_eq!(live.messages(), scripted.messages());
}

#[test]
fn range_state_and_scheduler_compose_and_aim_provider_is_not_forced_aligned() {
    let (mut s, t) = setup();
    let mut inside = World::new(&s, t.clone()).unwrap();
    assert!(inside.query(91, 7).unwrap().within_range);
    assert!(!inside.query(91, 42).unwrap().within_range);
    s.messages[1].message = Message::DoAttackObject { target: 42 };
    let mut outside = World::new(&s, t.clone()).unwrap();
    s.messages[1].message = Message::DoAttackObject { target: 7 };
    s.objects[0].aim_inputs.relative_angle = 1.0;
    let mut unaligned = World::new(&s, t).unwrap();
    for _ in 0..100 {
        inside.step(|_| {});
        outside.step(|_| {});
        unaligned.step(|_| {});
    }
    assert!(inside.object(91).unwrap().actor.shots > 0);
    assert_eq!(outside.object(91).unwrap().actor.shots, 0);
    assert_eq!(unaligned.object(91).unwrap().actor.shots, 0);
}
#[test]
fn invalid_modules_and_bad_selection_are_rejected_before_ticks() {
    let (mut s, t) = setup();
    let mut bad = t.to_vec();
    bad[0].modules[0].interfaces = MODULEINTERFACE_UPDATE; // a body without the body interface
    assert!(
        World::new(&s, bad.into())
            .unwrap_err()
            .contains("invalid module")
    );
    let mut bad = t.to_vec();
    bad[0].modules.push(spec(
        ModuleData::Stub {
            tag: "x".into(),
            name: "Draw".into(),
        },
        0,
        Phase::Normal,
        vec![ConstructStep::Wake {
            phase: Phase::Normal,
            delay: SLEEP_NONE,
        }],
    ));
    assert!(
        World::new(&s, bad.into()).is_err(),
        "wake without update interface"
    );
    let mut bad = t.to_vec();
    bad[0].weapon_sets[0].definitions.as_mut().unwrap().slots[0]
        .as_mut()
        .unwrap()
        .range = None;
    // A unit that cannot attack fails its attack (cannotPossiblyAttackObject) -> idle.
    let mut w = World::new(&s, bad.into()).unwrap();
    w.step(|_| {});
    assert_eq!(w.object(91).unwrap().ai().unwrap().state(), Some(AI_IDLE));
    s.objects[0].module_tags = Some(vec!["missing".into()]);
    assert!(World::new(&s, t).is_err());
}
#[test]
fn damage_uses_target_armor_and_body_not_shooter_parameters() {
    let (mut s, t) = setup();
    let mut templates = t.to_vec();
    let mut other = templates[0].clone();
    other.name = "armored".into();
    other.weapon_sets[0].definitions.as_mut().unwrap().unit = "armored".into();
    let armor = other.armor_sets[0].armor.as_mut().unwrap();
    armor.0[rgenerals_sim::damage_types::DamageType::SmallArms as usize] = 0.5;
    for m in &mut other.modules {
        if let ModuleData::ActiveBody {
            max_health,
            initial_health,
            ..
        } = &mut m.data
        {
            (*max_health, *initial_health) = (500.0, 500.0);
        }
    }
    templates.push(other);
    s.objects[1].unit = "armored".into();
    let mut w = World::new(&s, templates.into()).unwrap();
    let mut events = vec![];
    for _ in 0..10 {
        w.step(|e| events.push(e));
    }
    assert!(!events.is_empty());
    assert_eq!(events[0].damage, 2.5);
    assert_eq!(events[0].health, 497.5);
}
#[test]
fn condition_projection_keeps_primary_loop_through_reload() {
    let (s, t) = setup();
    let mut w = World::new(&s, t).unwrap();
    let mut saw_reload = false;
    let mut shots = 0;
    for _ in 0..100 {
        w.step(|_| {});
        let o = w.object(91).unwrap();
        assert_eq!(o.conditions.primary_shot, o.actor.shots > shots);
        if o.conditions.primary_shot {
            assert!(!o.conditions.between_primary);
        }
        shots = o.actor.shots;
        if o.actor.shots == 3 && o.actor.ready_at > w.tick() + 6 {
            assert!(o.conditions.using_primary);
            assert!(!o.conditions.between_primary);
            use rgenerals_sim::objects::WeaponCondition::{Firing, None, Reloading};
            let phase = if o.conditions.primary_shot {
                Firing
            } else {
                Reloading
            };
            assert_eq!(o.conditions.weapons, [phase, None, None]);
            saw_reload = true;
        }
        assert!(!w.object(42).unwrap().conditions.using_primary);
    }
    assert!(saw_reload);
}
#[test]
fn draw_data_does_not_change_simulation_identity() {
    let (s, t) = setup();
    let mut changed = t.to_vec();
    changed[0].draw = Some(DrawData {
        idle_animation: None,
        damaged_model: None,
        rubble_model: None,
        model: "presentation".into(),
        primary_animation: None,
        primary_mode: None,
        primary_firing_only: false,
        primary_finish_between: false,
        moving_animation: None,
        dying_animation: None,
        turret: None,
        ..Default::default()
    });
    let a = World::new(&s, t).unwrap();
    let b = World::new(&s, changed.into()).unwrap();
    assert_eq!(a.checksum(), b.checksum());
}
#[test]
fn commands_wake_only_attack_modules_and_destroyed_targets_are_safe() {
    let (mut s, t) = setup();
    s.messages.push(order(3, 1, Message::DoStop));
    let mut w = World::new(&s, t).unwrap();
    w.destroy(7).unwrap();
    for _ in 0..5 {
        w.step(|_| panic!("destroyed target cannot receive shots"));
    }
    assert_eq!(w.scheduler().modules()[0].next_frame(), 8);
    assert!(w.object(91).unwrap().actor.target.is_none());
    assert_eq!(w.scheduler().heap().len(), 4);
}
#[test]
fn constructors_draw_randoms_and_pack_their_own_phase() {
    let (mut s, t) = setup();
    let mut templates = t.to_vec();
    let update = MODULEINTERFACE_UPDATE;
    let helper = |tag: &str, final_phase: Phase, derived: Vec<ConstructStep>| {
        let mut construct = vec![ConstructStep::Wake {
            phase: Phase::Normal,
            delay: SLEEP_FOREVER,
        }];
        construct.extend(derived);
        ModuleSpec {
            data: ModuleData::Stub {
                tag: tag.into(),
                name: tag.into(),
            },
            interfaces: update,
            phase: final_phase,
            construct,
            created: vec![],
            helper: true,
        }
    };
    templates.push(ThingTemplate {
        name: "rock".into(),
        modules: vec![
            // FiringTracker: the derived FOREVER wake is a no-op, so NORMAL stays packed.
            helper(
                "tracker",
                Phase::Final,
                vec![ConstructStep::Wake {
                    phase: Phase::Final,
                    delay: SLEEP_FOREVER,
                }],
            ),
            // ObjectWeaponStatusHelper: the derived wake repacks with FINAL.
            helper(
                "status",
                Phase::Final,
                vec![ConstructStep::Wake {
                    phase: Phase::Final,
                    delay: SLEEP_NONE,
                }],
            ),
            spec(
                ModuleData::Stub {
                    tag: "heal".into(),
                    name: "AutoHealBehavior".into(),
                },
                update,
                Phase::Normal,
                vec![ConstructStep::WakeRandom {
                    phase: Phase::Normal,
                    lo: 1,
                    hi: 30,
                    at_least_one: false,
                }],
            ),
            spec(
                ModuleData::Stub {
                    tag: "stealth".into(),
                    name: "StealthUpdate".into(),
                },
                update,
                Phase::Normal,
                vec![ConstructStep::ClientReal { lo: 0.0, hi: 3.0 }],
            ),
            spec(
                ModuleData::Stub {
                    tag: "death".into(),
                    name: "InstantDeathBehavior".into(),
                },
                0x2,
                Phase::Normal,
                vec![],
            ),
        ],
        ..Default::default()
    });
    // Two allocated identities after the explicit 91/7/42.
    for _ in 0..2 {
        let mut rock = s.objects[2].clone();
        rock.id = None;
        rock.unit = "rock".into();
        s.objects.push(rock);
    }
    let mut w = World::new(&s, templates.into()).unwrap();
    let ids: Vec<u32> = w.objects().map(|o| o.actor.id).collect();
    assert_eq!(ids, [91, 7, 42, 92, 93]);
    let first = w.object(92).unwrap();
    assert_eq!(first.modules.len(), 5);
    assert_eq!(first.actor.health, 0.0); // no ported body
    let modules = w.scheduler().modules();
    let rock: Vec<_> = (0..w.module_refs().len())
        .filter(|&h| w.module_refs()[h].object == 92)
        .collect();
    assert_eq!(rock.len(), 4);
    let tracker = &modules[rock[0]];
    assert_eq!(
        (tracker.next_frame(), tracker.priority() & 3),
        (SLEEP_FOREVER, Phase::Normal as u32)
    );
    let status = &modules[rock[1]];
    assert_eq!(
        (status.next_frame(), status.priority() & 3),
        (1, Phase::Final as u32)
    );
    let heal = modules[rock[2]].next_frame();
    assert!((1..=30).contains(&heal));
    // Unscheduled modules wake on registration (frame >= 1).
    assert_eq!(modules[rock[3]].next_frame(), 1);
    let fresh = rgenerals_compat::random::RandomStreams::new(s.seed);
    assert_ne!(w.random().logic, fresh.logic);
    assert_ne!(w.random().client, fresh.client);
    assert_eq!(w.random().audio, fresh.audio);
    // Stubs run once, do nothing and sleep forever.
    w.step(|_| {});
    w.step(|_| {});
    assert!(w.stub_updates() >= 4);
    assert_eq!(w.scheduler().modules()[rock[3]].next_frame(), SLEEP_FOREVER); // clamped
    // Objects without an AI ignore commands, as getAIUpdateInterface() is NULL.
    s.messages = vec![
        select(0, 2, &[92]),
        order(0, 2, Message::DoAttackObject { target: 91 }),
    ];
    let mut w = World::new(&s, w.templates().to_vec().into()).unwrap();
    w.step(|_| {});
    assert!(w.object(92).unwrap().ai().is_none());
    // The stubs that ran report themselves; the refused command records nothing.
    let notes: Vec<_> = w.boundaries().iter().map(|b| b.note.as_ref()).collect();
    assert!(notes.iter().any(|n| n.starts_with("module: ")), "{notes:?}");
    assert!(
        !notes.iter().any(|n| n.starts_with("command:")),
        "{notes:?}"
    );
}

#[test]
fn messages_route_through_selection_groups_to_the_ai_state_machine() {
    let (mut s, t) = setup();
    // Creation enters AIIdleState: the three nested attack-move machines and the
    // main machine draw once each, per AI; three AIs.
    let w = World::new(&s, t.clone()).unwrap();
    let mut expected = rgenerals_compat::random::RandomStreams::new(s.seed).logic;
    for _ in 0..3 * (1 + rgenerals_sim::ai::NESTED_IDLE_MACHINES) {
        expected.int(0, 60);
    }
    assert_eq!(w.random().logic, expected);
    assert!(
        w.objects()
            .all(|o| o.ai().unwrap().state() == Some(AI_IDLE))
    );

    s.messages.extend([
        order(
            5,
            1,
            Message::DoMoveTo {
                position: [50.0, 60.0, 0.0],
            },
        ),
        order(8, 1, Message::DoStop),
    ]);
    let mut w = World::new(&s, t.clone()).unwrap();
    w.step(|_| {});
    // Two messages, plus the selected object: three AIGroups.
    assert_eq!(w.next_group_id(), 3);
    assert_eq!(w.selection(1), [91]);
    let ai = |w: &World, id| w.object(id).unwrap().ai().unwrap().state();
    assert_eq!(ai(&w, 91), Some(AI_ATTACK_OBJECT));
    for _ in 1..6 {
        w.step(|_| {});
    }
    // Move clears the attack and holds position at the locomotor boundary.
    assert_eq!(ai(&w, 91), Some(AI_MOVE_TO));
    assert_eq!(
        w.object(91).unwrap().ai().unwrap().goal_position(),
        [50.0, 60.0, 0.0]
    );
    assert_eq!(w.object(91).unwrap().position, [0.0, 0.0, 0.0]);
    assert!(!w.object(91).unwrap().conditions.attacking);
    assert!(w.boundaries().iter().any(|b| b.note.contains("locomotor")));
    for _ in 6..9 {
        w.step(|_| {});
    }
    assert_eq!(ai(&w, 91), Some(AI_IDLE));

    // An enemy-owned object in the selection voids the whole command.
    s.messages = vec![
        MessageRecord {
            tick: 0,
            player: 1,
            message: Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![91, 7],
            },
        },
        order(0, 1, Message::DoAttackObject { target: 42 }),
    ];
    let mut w = World::new(&s, t.clone()).unwrap();
    w.step(|_| {});
    assert_eq!(w.selection(1), [91, 7]);
    assert_eq!(ai(&w, 91), Some(AI_IDLE));

    // A map's objectSelectable = No keeps the object out of a group it is added to.
    let mut w = World::new(&s, t.clone()).unwrap();
    w.set_selectable(7, false);
    assert!(w.selectable(91) && !w.selectable(7));
    w.step(|_| {});
    assert_eq!(w.selection(1), [91]);
}

#[test]
fn attacks_end_in_idle_when_the_victim_dies_and_the_dead_ignore_orders() {
    let (mut s, t) = setup();
    let mut w = World::new(&s, t.clone()).unwrap();
    let mut died = None;
    for _ in 0..400 {
        w.step(|e| {
            if e.died {
                died = Some(e.tick);
            }
        });
    }
    let died = died.unwrap();
    let o = w.object(91).unwrap();
    assert_eq!(o.ai().unwrap().state(), Some(AI_IDLE));
    assert!(o.actor.target.is_none() && !o.conditions.attacking);
    // The dead victim no longer responds to commands.
    s.messages.extend([
        select(died + 2, 2, &[7]),
        order(died + 2, 2, Message::DoAttackObject { target: 91 }),
    ]);
    let mut w = World::new(&s, t).unwrap();
    for _ in 0..(died + 5) {
        w.step(|_| {});
    }
    assert_eq!(w.object(7).unwrap().ai().unwrap().state(), Some(AI_IDLE));
}

#[test]
fn slow_death_marks_and_locks_ai_after_update_and_deselects_the_victim() {
    let (mut s, t) = setup();
    let mut templates = t.to_vec();
    templates[0].modules.push(spec(
        ModuleData::SlowDeath {
            tag: "death".into(),
            data: std::sync::Arc::new(death::SlowDeath {
                sink_delay: 1000,
                ..death_data(1000)
            }),
        },
        MODULEINTERFACE_UPDATE,
        Phase::Normal,
        vec![],
    ));
    s.messages.push(select(0, 2, &[7]));
    let mut w = World::new(&s, templates.clone().into()).unwrap();
    while w.object(7).unwrap().actor.death_tick.is_none() {
        w.step(|_| {});
    }
    assert!(w.selection(2).is_empty());
    assert!(w.object(7).unwrap().ai().unwrap().is_dead());
    let died = w.object(7).unwrap().actor.death_tick.unwrap();
    s.messages.extend([
        select(died + 2, 2, &[7]),
        order(died + 2, 2, Message::DoAttackObject { target: 91 }),
        order(
            died + 3,
            2,
            Message::DoMoveTo {
                position: [50.0, 0.0, 0.0],
            },
        ),
        order(died + 4, 2, Message::DoStop),
    ]);
    let mut w = World::new(&s, templates.into()).unwrap();
    for _ in 0..500 {
        w.step(|_| {});
    }
    let victim = w.object(7).unwrap();
    let ai = victim.ai().unwrap().snapshot();
    assert_eq!(ai.state, Some(AI_DEAD));
    assert!(ai.dead && ai.locked);
    assert!(ai.last_source.is_none());
    assert_eq!(victim.actor.shots, 0);
    assert_eq!(victim.position, [100.0, 0.0, 0.0]);
}

#[test]
fn logical_terrain_is_prepared_by_hosts_and_hashed_without_changing_object_setup() {
    let (mut s, templates) = setup();
    let plain = World::new(&s, templates.clone()).unwrap();
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    assert!(World::new(&s, templates.clone()).is_err());
    let terrain = |height| {
        Arc::new(
            rgenerals_sim::terrain::Terrain::new(
                5,
                5,
                1,
                vec![height; 25],
                vec![0; 5],
                vec![[3, 3]],
                0,
            )
            .unwrap(),
        )
    };
    let mut a = World::with_terrain(&s, templates.clone(), Some(terrain(10))).unwrap();
    let b = World::with_terrain(&s, templates, Some(terrain(11))).unwrap();
    assert_ne!(a.checksum(), b.checksum());
    assert_ne!(a.checksum(), plain.checksum());
    assert_eq!(
        a.object(91).unwrap().position,
        plain.object(91).unwrap().position
    );
    assert_eq!(a.random().logic, plain.random().logic);
    assert_eq!(a.random().client, plain.random().client);
    let mut clone = a.clone();
    for _ in 0..10 {
        a.step(|_| {});
        clone.step(|_| {});
        assert_eq!(a.checksum(), clone.checksum());
        assert_eq!(a.terrain().unwrap().sample(0.0, 0.0).unwrap().height, 6.25);
    }
}

#[test]
fn authoritative_position_lifecycle_changes_range_immediately_and_coverage_after_updates() {
    use rgenerals_sim::partition::{Geometry, Shape};
    let (mut s, t) = setup();
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    let terrain = Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let mut w = World::with_terrain(&s, t.clone(), Some(terrain)).unwrap();
    let no_partition = w.checksum();
    let rng = w.random().clone();
    let g = Geometry {
        shape: Shape::Cylinder,
        small: true,
        major: 7.0,
        minor: 1.0,
    };
    w.enable_partition(50.0, &[g]).unwrap();
    assert_ne!(w.checksum(), no_partition);
    assert_eq!(w.checksum_schema(), "rgenerals-object-world-spatial-v2");
    assert_eq!(
        w.partition().unwrap().entry(7).unwrap().center_cell,
        Some([2, 0])
    );
    w.set_position(7, [500.0, 0.0, 0.0]).unwrap();
    assert!(!w.query(91, 7).unwrap().within_range);
    assert_eq!(
        w.partition().unwrap().entry(7).unwrap().center_cell,
        Some([2, 0])
    );
    let dirty_checksum = w.checksum();
    assert!(w.set_position(7, [f32::NAN; 3]).is_err());
    assert!(w.set_orientation(7, f32::NAN).is_err());
    assert_eq!(w.checksum(), dirty_checksum);
    let mut clone = w.clone();
    w.step(|_| {});
    clone.step(|_| {});
    assert_eq!(w.checksum(), clone.checksum());
    assert_eq!(
        w.partition().unwrap().entry(7).unwrap().center_cell,
        Some([10, 0])
    );
    assert_eq!(w.partition().unwrap().report().last_update.processed, [7]);
    w.set_position(7, [50.0, 0.0, 0.0]).unwrap();
    assert!(w.query(91, 7).unwrap().within_range);
    w.set_orientation(7, 1.0).unwrap();
    assert_eq!(w.partition().unwrap().entry(7).unwrap().angle, 1.0);
    w.destroy(7).unwrap();
    assert!(w.partition().unwrap().entry(7).is_none());
    assert!(
        !w.partition()
            .unwrap()
            .report()
            .cells
            .iter()
            .any(|c| c.objects.contains(&7))
    );
    assert!(w.partition().unwrap().report().dirty_order.is_empty());
    assert_eq!(w.random().client, rng.client);
    // One AI initial idle draw at tick zero; partition/transform/removal draw none.
    assert_eq!(w.random().logic, clone.random().logic);
}

/// A flat 1200x1200 synthetic map with a full-height cliff wall at x = 600,
/// optionally with one gap.
fn movement_world(gap: bool) -> World {
    movement_world_with(
        gap,
        Message::DoMoveTo {
            position: [903.0, 297.0, 0.0],
        },
    )
}
fn movement_world_with(gap: bool, command: Message) -> World {
    build_movement_world(Some(gap), command)
}
/// `wall: None` replaces the cliff wall with a 40x300 box structure (ID 50) at x = 600.
fn build_movement_world(wall: Option<bool>, command: Message) -> World {
    build_movement_group(wall, command, false)
}
fn build_movement_group(wall: Option<bool>, command: Message, group: bool) -> World {
    use rgenerals_sim::partition::{Geometry, Shape};
    let (mut s, t) = setup();
    s.objects.truncate(2);
    s.objects[0].position = [300.0, 300.0, 0.0]; // 91, player 1
    s.objects[1].position = [900.0, 650.0, 0.0]; // 7, player 2
    s.messages = vec![select(0, 1, &[91]), order(20, 1, command)];
    if group {
        for (id, position) in [(92, [300.0, 325.0, 0.0]), (93, [320.0, 350.0, 0.0])] {
            let mut o = s.objects[0].clone();
            o.id = Some(id);
            o.position = position;
            s.objects.push(o);
        }
        s.messages[0] = select(0, 1, &[91, 92, 93]);
    }
    s.tick_limit = 4000;
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    let mut templates = t.to_vec();
    templates[0].kind_of.push("INFANTRY".into());
    templates[0].modules.push(spec(
        ModuleData::Physics {
            tag: "physics".into(),
            bounce: false,
        },
        MODULEINTERFACE_UPDATE,
        Phase::Physics,
        vec![ConstructStep::Wake {
            phase: Phase::Physics,
            delay: 1,
        }],
    ));
    if wall.is_none() {
        templates.push(ThingTemplate {
            name: "hut".into(),
            kind_of: vec!["STRUCTURE".into(), "IMMOBILE".into()],
            weapon_sets: vec![],
            modules: vec![],
            ..templates[0].clone()
        });
        let mut hut = s.objects[1].clone();
        (hut.id, hut.unit, hut.position) = (Some(50), "hut".into(), [600.0, 300.0, 0.0]);
        s.objects.push(hut);
    }
    let (width, border) = (122usize, 1usize);
    let mut cliff = vec![0u8; 16 * width];
    for y in 0..121 {
        if wall.is_some_and(|gap| !(gap && (80..86).contains(&y))) {
            let (hx, hy) = (60 + border, y + border);
            cliff[hy * 16 + hx / 8] |= 1 << (hx % 8);
        }
    }
    let terrain = Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            cliff,
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let grid =
        rgenerals_sim::pathfinding::GroundGrid::new(terrain.clone(), Default::default()).unwrap();
    let mut w = World::with_terrain(&s, templates.into(), Some(terrain)).unwrap();
    let unit = Geometry {
        shape: Shape::Cylinder,
        small: true,
        major: 7.0,
        minor: 7.0,
    };
    let hut = Geometry {
        shape: Shape::Box,
        small: false,
        major: 20.0,
        minor: 150.0,
    };
    w.enable_partition(40.0, &[unit, hut][..templates_len(wall)])
        .unwrap();
    let physics = Some(rgenerals_sim::physics::Definition {
        mass: 5.0,
        gravity: -0.1,
        forward_friction: 0.15,
        lateral_friction: 0.15,
        aerodynamic_friction: 0.0,
        min_fall_speed: 2.0,
        fall_damage_factor: 1.0,
        allow_bounce: false,
        kill_when_resting: false,
        pitch_roll_yaw_factor: 2.0,
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    });
    w.enable_physics(&[physics, None][..templates_len(wall)])
        .unwrap();
    let before = w.random().clone();
    let spec = Some(rgenerals_sim::objects::MoveSpec {
        locomotor: rgenerals_sim::locomotor::Definition {
            speed: 1.0,
            wheels: None,
            treads: false,
            climber: false,
            tread_pivot: None,
            damaged_speed: 0.5,
            turn_rate: 0.3,
            damaged_turn_rate: 0.1,
            acceleration: 0.1,
            damaged_acceleration: 0.05,
            braking: 0.1,
            wander_width: 0.0,
            wander_length: 1.0,
            wander_about_point_radius: 0.0,
            downhill_only: false,
            allow_airborne_motive: false,
            stick_to_ground: true,
            airborne_friction: false,
            extra_2d_friction: 0.0,
            works_when_dead: false,
            slide_into_place: 0.0,
            airborne_targeting_height: rgenerals_sim::locomotor::never_airborne(),
            air: None,
            thrust: None,
            ground_hover: None,
            sway: Default::default(),
        },
        crusher: false,
        crusher_level: 0,
        close_enough: 1.0,
        close_enough_3d: false,
        group_priority: 1,
        surfaces: rgenerals_sim::pathfinding::LOCOMOTORSURFACE_GROUND,
        alternates: Vec::new(),
        bounding_radius: 7.0,
        infantry: true,
        line_of_sight: true,
        taxi: None,
        upgraded: None,
        panic: None,
        freefall: None,
        supersonic: None,
        sluggish: None,
        wander: None,
    });
    if group {
        w.set_group_config(GroupConfig {
            distance_requires_group: 250.0,
            ..Default::default()
        })
        .unwrap();
    }
    w.enable_movement(
        &[spec, None][..templates_len(wall)],
        &[[12.0, 6.0], [20.0, 10.0]][..templates_len(wall)],
        &grid,
    )
    .unwrap();
    // Three constructor draws per mover, in object order.
    let mut draws = before.logic;
    for _ in 0..if group { 4 } else { 2 } {
        draws.real(-std::f32::consts::PI / 6.0, std::f32::consts::PI / 6.0);
        draws.real(0.8, 1.2);
        draws.int(0, 1);
    }
    assert_eq!(w.random().logic, draws);
    w
}

#[test]
fn move_order_routes_through_the_cliff_gap_arrives_and_settles() {
    use rgenerals_sim::ai::{AI_IDLE, AI_MOVE_TO};
    let mut w = movement_world(true);
    assert_eq!(w.checksum_schema(), "rgenerals-object-world-movement-v2");
    // Initial position occupancy: radius-1 non-centered footprints (2x2 cells).
    let finder = w.pathfinder().unwrap();
    assert_eq!(finder.unit_cells(91).current, [30, 30]);
    assert_eq!(finder.occupancy().len(), 8);
    let mut clone = w.clone();
    let mut max_y: f32 = 0.0;
    let mut arrived = None;
    for tick in 0..2400 {
        w.step(|_| {});
        clone.step(|_| {});
        assert_eq!(w.checksum(), clone.checksum(), "tick {tick}");
        let p = w.object(91).unwrap().position;
        max_y = max_y.max(p[1]);
        if tick == 5 {
            // doInitIdleState settles onto the goal cell on frames 0-1.
            assert_eq!(p[..2], [300.5, 300.5]);
            assert_eq!(w.object(7).unwrap().position[..2], [900.5, 650.5]);
        }
        let state = w.object(91).unwrap().ai().unwrap().state();
        if tick == 21 {
            assert_eq!(state, Some(AI_MOVE_TO));
        }
        if tick > 21 && state == Some(AI_IDLE) && arrived.is_none() {
            arrived = Some(tick);
        }
        // The straight line crosses the wall; the unit never does.
        assert!(
            !(p[0] > 590.0 && p[0] < 620.0 && p[1] < 790.0),
            "tick {tick} {p:?}"
        );
    }
    let arrived = arrived.expect("unit returned to idle");
    assert!(
        arrived > 1000,
        "the route detours through the gap: {arrived}"
    );
    assert!(max_y > 790.0 && max_y < 880.0, "{max_y}");
    let p = w.object(91).unwrap().position;
    let goal = w.object(91).unwrap().ai().unwrap().goal_position();
    assert!(
        (p[0] - goal[0]).abs() < 1.0 && (p[1] - goal[1]).abs() < 1.0,
        "{p:?} {goal:?}"
    );
    assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
    let finder = w.pathfinder().unwrap();
    // Goal occupancy stays on the arrival cell; the unit is UNIT_PRESENT_FIXED there.
    let cells = finder.unit_cells(91);
    assert_eq!(cells.goal, cells.current);
    assert!(
        finder
            .occupancy()
            .iter()
            .any(|o| o.flags == 3 && o.pos_unit == 91)
    );
}

fn templates_len(wall: Option<bool>) -> usize {
    if wall.is_some() { 1 } else { 2 }
}

/// A unit placed at 30% health (a map object's objectInitialHealth) is REALLYDAMAGED
/// under the stock thresholds and drives at its locomotor's damaged speed.
#[test]
fn really_damaged_units_move_at_their_damaged_speed() {
    use rgenerals_sim::objects::body::{BodyDamage, BodyRules};
    let top_speed = |percent: i32| {
        let mut w = build_movement_world(
            None,
            Message::DoMoveTo {
                position: [300.0, 600.0, 0.0],
            },
        );
        w.set_body_rules(BodyRules {
            damaged: 0.7,
            really_damaged: 0.35,
            movement_penalty: BodyDamage::ReallyDamaged,
        })
        .unwrap();
        w.set_initial_health(91, percent).unwrap();
        // doInitIdleState settles onto the cell center on frames 0-1.
        for _ in 0..5 {
            w.step(|_| {});
        }
        let (mut top, mut last) = (0.0_f32, w.object(91).unwrap().position);
        for _ in 0..400 {
            w.step(|_| {});
            let p = w.object(91).unwrap().position;
            top = top.max(((p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2)).sqrt());
            last = p;
        }
        (top, w.object(91).unwrap().actor.health)
    };
    let (pristine, _) = top_speed(100);
    let (damaged, health) = top_speed(30);
    assert!((pristine - 1.0).abs() < 0.01, "{pristine}");
    assert!((damaged - 0.5).abs() < 0.01, "{damaged}");
    assert!((health - 54.0).abs() < 0.01, "{health}");
}

#[test]
fn move_order_routes_around_a_structure_footprint() {
    use rgenerals_sim::ai::AI_IDLE;
    let mut w = build_movement_world(
        None,
        Message::DoMoveTo {
            position: [903.0, 297.0, 0.0],
        },
    );
    // addObjectToPathfindMap: the box marks obstacle cells and dirty zones, so the
    // frame-2 pathfind queue recalculates zones instead of searching.
    let footprint = |w: &World| -> Vec<_> {
        w.pathfinder()
            .unwrap()
            .obstacles()
            .into_iter()
            .filter(|c| c.1 == 50)
            .collect()
    };
    let cells = footprint(&w);
    assert!(
        cells.iter().all(|c| c.2 == 4 && (57..63).contains(&c.0[0])),
        "{cells:?}"
    );
    // REAL_TO_INT_CEIL(2 * 20 / 5 = 8.0) is 9 under the game FPU mode: a fifth column.
    assert_eq!(cells.len(), 5 * 31, "{cells:?}");
    assert_eq!(w.pathfinder().unwrap().next_zone_calculation(), 2);
    let mut clone = w.clone();
    let mut arrived = None;
    let mut extreme: f32 = 300.0;
    for tick in 0..2400 {
        w.step(|_| {});
        clone.step(|_| {});
        assert_eq!(w.checksum(), clone.checksum(), "tick {tick}");
        let p = w.object(91).unwrap().position;
        assert!(
            !(p[0] > 582.0 && p[0] < 618.0 && p[1] > 152.0 && p[1] < 448.0),
            "tick {tick} {p:?}"
        );
        if (p[1] - 300.0).abs() > (extreme - 300.0).abs() {
            extreme = p[1];
        }
        let state = w.object(91).unwrap().ai().unwrap().state();
        if tick > 21 && state == Some(AI_IDLE) && arrived.is_none() {
            arrived = Some(tick);
        }
    }
    assert!(arrived.is_some());
    assert!(
        !(150.0..=450.0).contains(&extreme),
        "detour around the box: {extreme}"
    );
    assert_eq!(w.pathfinder().unwrap().next_zone_calculation(), u32::MAX);
    assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
    // removeObjectFromPathfindMap clears the footprint and schedules a recalculation.
    let tick = w.tick();
    w.destroy(50).unwrap();
    assert!(footprint(&w).is_empty());
    assert_eq!(w.pathfinder().unwrap().next_zone_calculation(), tick + 300);
}

#[test]
fn unreachable_move_follows_the_closest_path_to_the_wall_and_idles() {
    use rgenerals_sim::ai::{AI_IDLE, AI_MOVE_TO};
    let mut w = movement_world(false);
    let mut arrived = None;
    for tick in 0..400 {
        w.step(|_| {});
        let state = w.object(91).unwrap().ai().unwrap().state();
        if tick == 20 {
            assert_eq!(state, Some(AI_MOVE_TO));
        }
        if tick > 20 && arrived.is_none() && state == Some(AI_IDLE) {
            arrived = Some(tick);
        }
    }
    // findPath fails across the zones; computePath's findClosestPath fallback walks
    // to the closest reachable cell this side of the cliff, where the move ends.
    assert_eq!(arrived, Some(297));
    let p = w.object(91).unwrap().position;
    assert!(
        (p[0] - 569.8).abs() < 0.001 && (p[1] - 300.5).abs() < 0.001,
        "{p:?}"
    );
    assert!(w.boundaries().is_empty());
}

#[test]
fn attack_order_approaches_through_the_gap_then_fires() {
    use rgenerals_sim::ai::AI_ATTACK_OBJECT;
    // Attack the out-of-range unit across the wall on frame 20.
    let mut w = movement_world_with(true, Message::DoAttackObject { target: 7 });
    let mut clone = w.clone();
    let start = w.object(91).unwrap().position;
    let mut first_shot = None;
    let mut moved_while_attacking = false;
    for tick in 0..2400 {
        let mut shots = vec![];
        w.step(|e| shots.push(e.tick));
        clone.step(|_| {});
        assert_eq!(w.checksum(), clone.checksum(), "tick {tick}");
        let ai = w.object(91).unwrap().ai().unwrap();
        if ai.state() == Some(AI_ATTACK_OBJECT) && w.object(91).unwrap().position != start {
            moved_while_attacking = true;
        }
        if first_shot.is_none() && !shots.is_empty() {
            first_shot = Some(tick);
            assert!(w.query(91, 7).unwrap().within_range);
        }
    }
    assert!(moved_while_attacking);
    let first_shot = first_shot.expect("the approach reached firing range");
    assert!(first_shot > 300, "{first_shot}");
    let p = w.object(91).unwrap().position;
    assert!(p[0] > 600.0, "crossed the wall through the gap: {p:?}");
}

#[test]
fn idle_enemies_acquire_and_return_fire_without_messages() {
    use rgenerals_sim::{
        ai::Mood,
        partition::{Geometry, Shape},
    };
    let (mut s, templates) = setup();
    s.messages.clear();
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    s.objects[0].position = [50.5, 50.5, 0.0];
    s.objects[1].position = [100.5, 50.5, 0.0];
    s.objects[2].position = [900.5, 50.5, 0.0];
    let mut template = templates[0].clone();
    template.kind_of.push("INFANTRY".into());
    for spec in &mut template.modules {
        if let ModuleData::AiUpdate { mood, .. } = &mut spec.data {
            *mood = Some(Mood {
                idle: true,
                stealthed: false,
                auto_acquire: true,
                not_while_attacking: false,
                attack_buildings: false,
                check_rate: 60,
                vision_range: 150.0,
                ai_vision_range: 0.0,
                alert: 0.0,
                aggressive: 0.0,
                guard: Default::default(),
            });
        }
    }
    let terrain = Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let mut world = World::with_terrain(&s, vec![template].into(), Some(terrain)).unwrap();
    world
        .enable_partition(
            50.0,
            &[Geometry {
                shape: Shape::Cylinder,
                small: true,
                major: 7.0,
                minor: 1.0,
            }],
        )
        .unwrap();
    let mut events = vec![];
    for _ in 0..100 {
        world.step(|e| events.push(e));
    }
    assert!(events.iter().any(|e| e.source == 91 && e.target == 7));
    assert!(events.iter().any(|e| e.source == 7 && e.target == 91));
    assert!(!events.iter().any(|e| e.source == 42 || e.target == 42));
    for id in [91, 7] {
        assert_eq!(
            world
                .object(id)
                .unwrap()
                .ai()
                .unwrap()
                .snapshot()
                .last_source,
            Some(rgenerals_sim::ai::CommandSource::Ai)
        );
    }
}

#[test]
fn group_march_follows_columns_and_preserves_goal_occupancy() {
    let mut w = build_movement_group(
        Some(true),
        Message::DoMoveTo {
            position: [903.0, 297.0, 0.0],
        },
        true,
    );
    let mut clone = w.clone();
    let mut following = false;
    for tick in 0..4000 {
        w.step(|_| {});
        clone.step(|_| {});
        assert_eq!(w.checksum(), clone.checksum(), "tick {tick}");
        following |= [91, 92, 93].iter().any(|&id| {
            w.object(id).unwrap().ai().unwrap().state() == Some(rgenerals_sim::ai::AI_FOLLOW_PATH)
        });
    }
    assert!(following, "original column state was entered");
    for id in [91, 92, 93] {
        let o = w.object(id).unwrap();
        assert_eq!(o.ai().unwrap().state(), Some(AI_IDLE));
        assert!(o.position[0] > 800.0, "unit {id}: {:?}", o.position);
        let cells = w.pathfinder().unwrap().unit_cells(id);
        assert_eq!(cells.goal, cells.current, "unit {id}");
    }
    assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
}
#[test]
fn group_gather_uses_distinct_closest_goals_and_returns_to_idle() {
    let mut w = build_movement_group(
        Some(true),
        Message::DoMoveTo {
            position: [310.0, 325.0, 0.0],
        },
        true,
    );
    let mut tighten = false;
    let mut clone = w.clone();
    for tick in 0..1000 {
        w.step(|_| {});
        clone.step(|_| {});
        assert_eq!(w.checksum(), clone.checksum(), "tick {tick}");
        tighten |= [91, 92, 93].iter().any(|&id| {
            w.object(id).unwrap().ai().unwrap().state()
                == Some(rgenerals_sim::ai::AI_MOVE_AND_TIGHTEN)
        });
    }
    assert!(tighten);
    let mut goals = vec![];
    for id in [91, 92, 93] {
        let o = w.object(id).unwrap();
        assert_eq!(o.ai().unwrap().state(), Some(AI_IDLE));
        assert!(
            (o.position[0] - 310.0).abs() < 40.0 && (o.position[1] - 325.0).abs() < 40.0,
            "{:?}",
            o.position
        );
        let cells = w.pathfinder().unwrap().unit_cells(id);
        assert_eq!(cells.goal, cells.current);
        goals.push(cells.goal);
    }
    goals.sort();
    goals.dedup();
    assert_eq!(goals.len(), 3);
    assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
}

fn death_data(delay: u32) -> death::SlowDeath {
    death::SlowDeath {
        mux: death::DieMux {
            death_types: vec!["NORMAL".into()],
            veterancy_levels: vec!["REGULAR".into()],
            exempt_status: vec![],
            required_status: vec![],
        },
        sink_rate: 0.5,
        sink_delay: 3,
        sink_variance: 0,
        destruction_delay: delay,
        destruction_variance: 0,
        probability: 10,
        overkill_bonus: 0.0,
        fx: [vec!["FX_Test".into()], vec![], vec![]],
        ocl: Default::default(),
        weapons: Default::default(),
        fling: None,
        heli: None,
        jet: None,
        neutron: vec![],
        neutron_scorch: 0.0,
        bus: None,
    }
}
#[test]
fn normal_death_sinks_then_removes_all_modules_and_selection_at_original_frame() {
    let (mut s, t) = setup();
    let mut t = t.to_vec();
    t[0].modules.push(spec(
        ModuleData::SlowDeath {
            tag: "death".into(),
            data: std::sync::Arc::new(death_data(12)),
        },
        MODULEINTERFACE_UPDATE,
        Phase::Normal,
        vec![ConstructStep::Wake {
            phase: Phase::Normal,
            delay: SLEEP_FOREVER,
        }],
    ));
    s.messages.push(select(0, 2, &[7]));
    let mut w = World::new(&s, t.into()).unwrap();
    while w.object(7).unwrap().actor.death_tick.is_none() {
        w.step(|_| {});
    }
    let death = w.object(7).unwrap().actor.death_tick.unwrap();
    assert!(w.selection(2).is_empty());
    let mut reference = w.clone();
    while w.tick() <= death + 12 {
        let now = w.tick();
        w.step(|_| {});
        reference.step(|_| {});
        assert_eq!(w.checksum(), reference.checksum());
        if now < death + 12 {
            let o = w.object(7).unwrap();
            assert!(o.conditions.dying);
            assert_eq!(
                o.position[2],
                if now < death + 3 {
                    0.0
                } else {
                    -0.5 * (now - death - 2) as f32
                }
            );
        } else {
            assert!(w.object(7).is_none());
        }
    }
    for (handle, r) in w
        .module_refs()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.object == 7)
    {
        let _ = r;
        assert!(w.scheduler().modules()[handle].index().is_none());
    }
    for _ in 0..30 {
        w.step(|_| {});
    }
    assert!(w.object(91).unwrap().actor.target.is_none());
}
#[test]
fn source_derived_slow_death_draw_order_and_mux_filters() {
    let mut d = death_data(240);
    d.sink_delay = 90;
    let mut rng = rgenerals_compat::random::Random::new(11);
    let mut expected = rng.clone();
    expected.int(1, 10); // onDie chooses the sole applicable behavior
    expected.int(0, 0); // sink variance still draws
    expected.int(0, 0); // destruction variance still draws
    let midpoint = expected.int(84, 156); // 35%..65%, truncated
    expected.int(0, 0); // INITIAL FX choice
    assert_eq!(
        rng.int(1, d.weight(5.0, 5.0, 180.0)),
        1 + (rgenerals_compat::random::Random::new(11).next_u32() % 10) as i32
    );
    let state = d.begin(100, &mut rng, false);
    rng.int(0, d.fx[0].len() as i32 - 1); // INITIAL FX choice
    assert_eq!(
        (state.sink, state.midpoint, state.destruction),
        (190, 100 + midpoint as u32, 340)
    );
    assert_eq!(state.wake_delay, 90.min(midpoint as u32));
    assert_eq!(rng, expected);
    // SCRIPTING_OVERRIDE_HULK_LIFETIME: a hulk sinks at once, gone in a second,
    // drawing nothing.
    let hulk = d.begin(100, &mut rng, true);
    assert_eq!(
        (hulk.sink, hulk.midpoint, hulk.destruction),
        (101, 116, 131)
    );
    assert_eq!(hulk.wake_delay, 1);
    assert_eq!(rng, expected);
    assert!(d.mux.applicable("NORMAL", "REGULAR", &[]));
    assert!(!d.mux.applicable("EXPLODED", "REGULAR", &[]));
    assert!(!d.mux.applicable("NORMAL", "HEROIC", &[]));
    d.mux.exempt_status.push("HELD".into());
    d.mux.required_status.extend(["A".into(), "B".into()]);
    assert!(!d.mux.applicable("NORMAL", "REGULAR", &["A"]));
    assert!(d.mux.applicable("NORMAL", "REGULAR", &["A", "B"]));
    assert!(!d.mux.applicable("NORMAL", "REGULAR", &["A", "B", "HELD"]));
    d.probability = -10;
    d.overkill_bonus = 20.0;
    assert_eq!(d.weight(40.9, 20.0, 100.0), 1); // integer overkill, final max(1)
    d.probability = 10;
    assert_eq!(d.weight(40.9, 20.0, 100.0), 14);
}

#[test]
fn destroy_die_and_slow_death_filters_observe_original_callback_order() {
    let run = |destroy_first| {
        let (s, t) = setup();
        let mut t = t.to_vec();
        let mut data = death_data(12);
        data.mux.exempt_status.push("DESTROYED".into());
        let slow = spec(
            ModuleData::SlowDeath {
                tag: "slow".into(),
                data: std::sync::Arc::new(data),
            },
            MODULEINTERFACE_UPDATE,
            Phase::Normal,
            vec![ConstructStep::Wake {
                phase: Phase::Normal,
                delay: SLEEP_FOREVER,
            }],
        );
        let destroy = spec(
            ModuleData::DestroyDie {
                tag: "destroy".into(),
                mux: death_data(12).mux,
            },
            0,
            Phase::Normal,
            vec![],
        );
        t[0].modules.extend(if destroy_first {
            vec![destroy, slow]
        } else {
            vec![slow, destroy]
        });
        let mut w = World::new(&s, t.into()).unwrap();
        while w.object(7).is_some() {
            w.step(|_| {});
        }
        for (h, r) in w
            .module_refs()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.object == 7)
        {
            let _ = r;
            assert!(w.scheduler().modules()[h].index().is_none());
        }
        w
    };
    let first = run(true);
    let last = run(false);
    assert_eq!(first.tick(), last.tick());
    assert_ne!(
        first.random().logic,
        last.random().logic,
        "SlowDeath before DestroyDie draws; after it the DESTROYED exemption rejects"
    );
}

fn armor_world(s: &Scenario, templates: Arc<[ThingTemplate]>) -> World {
    use rgenerals_sim::partition::{Geometry, Shape};
    let mut s = s.clone();
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    let terrain = Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let geometries = vec![
        Geometry {
            shape: Shape::Cylinder,
            small: true,
            major: 7.0,
            minor: 1.0
        };
        templates.len()
    ];
    let mut w = World::with_terrain(&s, templates, Some(terrain)).unwrap();
    w.enable_partition(50.0, &geometries).unwrap();
    w
}

#[test]
fn typed_damage_uses_target_only_tables_and_preserves_death_cleanup_and_replay() {
    use rgenerals_sim::{armor::ArmorTable, damage_types::DamageType};
    for kind in [
        DamageType::ArmorPiercing,
        DamageType::ComancheVulcan,
        DamageType::Unresistable,
    ] {
        let (mut s, t) = setup();
        s.tick_limit = 200;
        let mut templates = t.to_vec();
        templates[0].weapon_sets[0]
            .definitions
            .as_mut()
            .unwrap()
            .slots[0]
            .as_mut()
            .unwrap()
            .damage_type = kind;
        let mut victim = templates[0].clone();
        victim.name = "victim".into();
        victim.weapon_sets = vec![];
        let mut armor = ArmorTable::default();
        armor.set("Default", 0.0).unwrap();
        armor.set("SMALL_ARMS", 0.01).unwrap();
        armor.set("COMANCHE_VULCAN", 2.0).unwrap();
        victim.armor_sets[0].armor = Some(armor);
        victim.modules = vec![
            body(),
            spec(
                ModuleData::DestroyDie {
                    tag: "die".into(),
                    mux: death_data(12).mux,
                },
                0,
                Phase::Normal,
                vec![],
            ),
        ];
        templates.push(victim);
        s.objects[1].unit = "victim".into();
        let templates: Arc<[ThingTemplate]> = templates.into();
        let mut w = armor_world(&s, templates.clone());
        let mut replay = armor_world(&s, templates);
        let mut events = vec![];
        for _ in 0..s.tick_limit {
            w.step(|e| events.push(e));
            replay.step(|_| {});
            assert_eq!(w.checksum(), replay.checksum());
        }
        // WeaponSet::chooseBestWeaponForTarget never picks a weapon the target's armor
        // reduces to no damage, unless it is unresistable: the shooter holds fire.
        if kind == DamageType::ArmorPiercing {
            assert!(events.is_empty(), "a zero-damage weapon never fires");
            assert!(w.object(7).is_some());
            continue;
        }
        let damage = if kind == DamageType::ComancheVulcan {
            10.0
        } else {
            5.0
        };
        assert!(!events.is_empty());
        assert!(events.iter().all(|e| e.damage == damage));
        if damage == 10.0 {
            assert!(
                w.object(7).is_none(),
                "normal die cleanup runs for typed damage"
            );
            assert_eq!(events.iter().filter(|e| e.died).count(), 1);
        } else {
            assert!(w.object(7).is_some());
        }
    }
}

#[test]
fn armorless_target_takes_raw_damage_and_armor_is_in_identity() {
    let (mut s, t) = setup();
    let mut templates = t.to_vec();
    let mut target = templates[0].clone();
    target.name = "target".into();
    target.weapon_sets = vec![];
    target.armor_sets = vec![];
    templates.push(target);
    s.objects[1].unit = "target".into();
    let mut w = armor_world(&s, templates.clone().into());
    let before = w.checksum();
    let mut hits = 0;
    for _ in 0..10 {
        w.step(|_| hits += 1);
    }
    assert!(hits > 0, "Armor::adjustDamage leaves the amount as it is");
    templates[1].armor_sets = vec![rgenerals_sim::armor::SetSpec {
        armor: Some(rgenerals_sim::armor::ArmorTable::default()),
        ..Default::default()
    }];
    let identity = armor_world(&s, templates.into()).checksum();
    assert_ne!(
        before, identity,
        "target-only armor participates in configuration identity"
    );
}

#[test]
fn target_only_armor_numeric_domain_is_validated_before_commands() {
    let (s, t) = setup();
    let mut templates = t.to_vec();
    let mut target = templates[0].clone();
    target.name = "target".into();
    target.weapon_sets = vec![];
    target.armor_sets[0].armor = Some(rgenerals_sim::armor::ArmorTable(vec![1.0]));
    templates.push(target);
    assert!(World::new(&s, templates.clone().into()).is_err());
    let mut armor = rgenerals_sim::armor::ArmorTable::default();
    armor.set("Default", 2.0).unwrap();
    templates[1].armor_sets[0].armor = Some(armor);
    templates[0].weapon_sets[0]
        .definitions
        .as_mut()
        .unwrap()
        .slots[0]
        .as_mut()
        .unwrap()
        .damage = f32::MAX;
    assert!(World::new(&s, templates.into()).is_err());
}

#[test]
fn kills_grant_experience_and_levels_scale_health_and_rate_of_fire() {
    use rgenerals_sim::veterancy::{Bonus, BonusSet, Experience, Rules};
    let (s, mut t) = setup();
    let mut templates = t.to_vec();
    templates[0].experience = Some(Experience {
        required: [0, 20, 40, 60],
        value: [20, 20, 40, 60],
        skill_points: None,
        trainable: true,
    });
    t = templates.into();
    let rules = || {
        let mut veteran = Bonus::default();
        veteran.0[rgenerals_sim::veterancy::RATE_OF_FIRE] = 1.2;
        veteran.0[rgenerals_sim::veterancy::DAMAGE] = 1.1;
        Rules {
            weapon_bonus: BonusSet(vec![Bonus::default(), veteran]),
            condition_bits: [1, 1, 1],
            health: [1.0, 1.2, 1.3, 1.5],
            solo_health: [[1.0; 3]; 2],
            solo_bits: [[0; 3]; 2],
        }
    };
    let mut world = World::new(&s, t.clone()).unwrap();
    world.enable_veterancy(rules()).unwrap();
    let mut shots_after_kill = None;
    for _ in 0..400 {
        world.step(|_| {});
        if world.object(7).unwrap().actor.health == 0.0 && shots_after_kill.is_none() {
            shots_after_kill = Some(world.veterancy_of(91).unwrap());
        }
    }
    // Killing unit 7 (20 experience) promotes the killer to veteran: 20 experience.
    assert_eq!(shots_after_kill, Some((20, 1)));
    assert_eq!(world.veterancy_of(91), Some((20, 1)));
    // Maximum health x1.2 (single-precision) with the ratio kept: full stays full.
    let scaled = 180.0f32 * 1.2f32;
    assert_eq!(world.max_health_of(91), Some(scaled));
    assert_eq!(world.object(91).unwrap().actor.health, scaled);
    // Victims are not credited and untrainable templates gain nothing.
    assert_eq!(world.veterancy_of(7), Some((0, 0)));
    // Replays agree with the veterancy state hashed in.
    let mut a = World::new(&s, t.clone()).unwrap();
    let mut b = World::new(&s, t).unwrap();
    a.enable_veterancy(rules()).unwrap();
    b.enable_veterancy(rules()).unwrap();
    for _ in 0..400 {
        a.step(|_| {});
        b.step(|_| {});
        assert_eq!(a.checksum(), b.checksum());
    }
    assert_eq!(a.checksum(), world.checksum());
}

/// PhysicsBehavior: a body without a locomotor dropped from 300 lands at about
/// sqrt(2 * 0.1 * 300) = 7.7 per frame, over the 2.0 MinFallHeightForDamage speed, and
/// takes (7.7 - 2.0) * mass 5 * FallHeightDamageFactor 1 as DAMAGE_FALLING.
#[test]
fn falling_bodies_take_falling_damage_on_landing() {
    let (mut s, t) = setup();
    s.objects.truncate(1);
    s.objects[0].position = [300.0, 300.0, 300.0];
    s.terrain = Some(TerrainSetup {
        map: "synthetic.map".into(),
        active_boundary: 0,
    });
    let mut templates = t.to_vec();
    templates[0].modules.push(spec(
        ModuleData::Physics {
            tag: "physics".into(),
            bounce: false,
        },
        MODULEINTERFACE_UPDATE,
        Phase::Physics,
        vec![ConstructStep::Wake {
            phase: Phase::Physics,
            delay: 1,
        }],
    ));
    let terrain = Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0u8; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let mut w = World::with_terrain(&s, templates.into(), Some(terrain)).unwrap();
    let unit = rgenerals_sim::partition::Geometry {
        shape: rgenerals_sim::partition::Shape::Cylinder,
        small: true,
        major: 7.0,
        minor: 7.0,
    };
    w.enable_partition(40.0, &[unit]).unwrap();
    let physics = rgenerals_sim::physics::Definition {
        mass: 5.0,
        gravity: -0.1,
        forward_friction: 0.15,
        lateral_friction: 0.15,
        aerodynamic_friction: 0.0,
        min_fall_speed: 2.0,
        fall_damage_factor: 1.0,
        allow_bounce: false,
        kill_when_resting: false,
        pitch_roll_yaw_factor: 2.0,
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    };
    w.enable_physics(&[Some(physics)]).unwrap();
    for _ in 0..77 {
        w.step(|_| {});
    }
    assert_eq!(w.object(91).unwrap().actor.health, 180.0, "still falling");
    w.step(|_| {});
    let o = w.object(91).unwrap();
    assert_eq!(o.position[2], 0.0);
    assert!((o.actor.health - 151.5).abs() < 0.01, "{}", o.actor.health);
    assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
}

/// Source-derived phase order and retained logical position; save mid-collapse
/// and continue both worlds through the final rubble transition.
#[test]
fn structure_collapse_phases_keep_rubble_and_restore_in_flight() {
    let (s, t) = setup();
    let mut t = t.to_vec();
    t[0].modules.push(spec(
        ModuleData::StructureCollapse {
            tag: "collapse".into(),
            data: structure_death::CollapseData {
                mux: death_data(1).mux,
                delay: [3, 3],
                burst_delay: [2, 2],
                damping: 0.0,
                shudder: 0.6,
                big_burst_frequency: 1,
                height: 20.0,
                gravity: -1.0,
                fx: [
                    vec!["initial".into()],
                    vec!["delay".into()],
                    vec!["burst".into()],
                    vec!["final".into()],
                ],
                ocl: Default::default(),
            },
        },
        MODULEINTERFACE_UPDATE,
        Phase::Normal,
        vec![ConstructStep::Wake {
            phase: Phase::Normal,
            delay: SLEEP_FOREVER,
        }],
    ));
    let mut w = World::new(&s, t.into()).unwrap();
    while w.object(7).unwrap().actor.death_tick.is_none() {
        w.step(|_| {});
    }
    assert!(w.effects().iter().any(|e| e.fx == "initial"));
    let died = w.object(7).unwrap().actor.death_tick.unwrap();
    let position = w.object(7).unwrap().position;
    let mut restored = w.restore(&w.save()).unwrap();
    let mut phases = vec![];
    let mut sunk = false;
    for _ in 0..30 {
        w.step(|_| {});
        restored.step(|_| {});
        assert_eq!(w.checksum(), restored.checksum());
        assert_eq!(w.object(7).unwrap().position, position);
        for e in w.effects() {
            if ["burst", "final"].contains(&e.fx.as_str()) {
                phases.push((w.tick() - 1, e.fx.clone()));
            }
        }
        sunk |= w.structure_death_transform(7).unwrap().translation()[2] < position[2];
    }
    assert!(sunk);
    assert_eq!(phases.first(), Some(&(died + 3, "burst".into())));
    assert_eq!(phases.last().unwrap().1, "final");
    assert_eq!(phases.iter().filter(|(_, f)| f == "final").count(), 1);
    assert!(w.post_collapse(7));
    assert_eq!(
        w.structure_death_transform(7).unwrap().translation(),
        position
    );
    assert!(w.boundaries().is_empty());
}

#[test]
fn map_script_disables_and_indestructible_body_survive_restore() {
    let (s, templates) = setup();
    let mut invulnerable = World::new(&s, templates.clone()).unwrap();
    invulnerable.set_indestructible(7);
    let mut invulnerable_restored = invulnerable.restore(&invulnerable.save()).unwrap();
    let mut disabled = World::new(&s, templates).unwrap();
    disabled.set_script_status(
        91,
        ScriptStatus {
            disabled: true,
            ..Default::default()
        },
    );
    let mut restored = disabled.restore(&disabled.save()).unwrap();
    for _ in 0..200 {
        invulnerable.step(|_| {});
        invulnerable_restored.step(|_| {});
        assert_eq!(invulnerable.checksum(), invulnerable_restored.checksum());
        disabled.step(|_| {});
        restored.step(|_| {});
        assert_eq!(disabled.checksum(), restored.checksum());
    }
    let attacker = invulnerable.object(91).unwrap();
    assert!(attacker.actor.shots > 0 && attacker.actor.shots < 200 / 3);
    assert_eq!(invulnerable.object(7).unwrap().actor.health, 180.0);
    assert_eq!(disabled.object(91).unwrap().actor.shots, 0);
    assert_eq!(disabled.object(7).unwrap().actor.health, 180.0);
    assert!(disabled.object(91).unwrap().disabled(200));
}
/// Source-derived Player hotkey squads: MSG_CREATE_TEAMn moves the found objects out
/// of any other squad, MSG_SELECT_TEAMn replaces the selection with the squad's live
/// objects and MSG_ADD_TEAMn appends them; the squads persist in a save.
#[test]
fn hotkey_squads_create_select_add_and_save() {
    let (mut s, t) = setup();
    let team = |tick, message| order(tick, 2, message);
    s.messages = vec![
        team(
            0,
            Message::CreateTeam {
                hotkey: 3,
                objects: vec![7, 42, 999],
            },
        ),
        team(
            0,
            Message::CreateTeam {
                hotkey: 5,
                objects: vec![42],
            },
        ),
        team(1, Message::SelectTeam { hotkey: 3 }),
        team(2, Message::AddTeam { hotkey: 5 }),
        team(3, Message::SelectTeam { hotkey: 0 }),
    ];
    let mut w = World::new(&s, t).unwrap();
    w.step(|_| {});
    assert_eq!(w.squad_live_objects(2, 3), [7]);
    assert_eq!(w.squad_number(2, 42), Some(5));
    assert_eq!(w.squad_number(1, 42), None);
    w.step(|_| {});
    assert_eq!(w.selection(2), [7]);
    let restored = w.restore(&w.save()).unwrap();
    assert_eq!(restored.squad_number(2, 7), Some(3));
    w.step(|_| {});
    assert_eq!(w.selection(2), [7, 42]);
    w.step(|_| {});
    assert!(w.selection(2).is_empty());
}
