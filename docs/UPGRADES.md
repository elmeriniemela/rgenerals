# Upgrades

Player upgrades are researched through a producer's queue and then change the objects
that carry upgrade modules. `MSG_QUEUE_UPGRADE` (`AIGroup::queueUpgrade`) charges the
upgrade's `BuildCost`, adds a `PRODUCTION_UPGRADE` entry to the queue and marks the
upgrade in production for the player; the entry runs for `BuildTime` seconds (no power
penalty, unlike units); on completion `Player::addUpgrade(COMPLETE)` and
`Player::onUpgradeCompleted` make every object of the player run
`Object::updateUpgradeModules`: each upgrade module whose `TriggeredBy` names are complete
(all of them with `RequiresAllTriggers`, none of its `ConflictsWith` names) fires once.
New objects run the same check when created or when a construction completes.

Upgrade command availability checks the player's ownership of each button Science
prerequisite (`ControlBar::getCommandAvailability`). The Strategy Center's MOAB
research becomes available with SCIENCE_DaisyCutter; merely having a Science field
does not disable research. Source-derived local integration:
`idle_workers_garrison_inventory_and_moab_buttons`.

OBJECT upgrades (`Type = OBJECT`) skip the affordability and player-state checks: the
producer must not own the upgrade yet and one of its upgrade modules must be able to fire
with it (`Object::affectedByUpgrade`); `Money::withdraw` takes at most the money left, and
completion is `Object::giveUpgrade` on the producer alone, whose modules see the player's
and its own completed upgrades. `MSG_CANCEL_UPGRADE` removes the entry and refunds. Evidence is source-derived logic plus
`base::upgrade_composite_armor`; no stock executable was used. In it the Strategy Center
researches Composite Armor ($2000, 1800 frames, visible in the HUD queue); at tick 1812 the existing Crusader goes from 480 to 680 health and a Crusader
built afterwards is born with 680.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Queue / cancel | `MSG_QUEUE_UPGRADE`, `AIGroup::queueUpgrade`, `ProductionUpdate::queueUpgrade/cancelUpgrade/isUpgradeInQueue`, `Object::canProduceUpgrade` | `objects/upgrade.rs`: `queue_upgrade`, `cancel_upgrade` |
| Research | `ProductionUpdate::update` (`PRODUCTION_UPGRADE`), `UpgradeTemplate::calcTimeToBuild` | `update_production` upgrade branch |
| Player state | `Player::addUpgrade`, `hasUpgradeComplete/InProduction`, `onUpgradeCompleted` | `World::player_upgrades`, `complete_upgrade` |
| Object state | `Object::hasUpgrade/affectedByUpgrade/giveUpgrade` | `Object::object_upgrades`, `affected_by_upgrade` |
| Modules | `UpgradeMux::wouldUpgrade/attemptUpgrade`, `Object::updateUpgradeModules` | `upgrade::Trigger`, `update_upgrade_modules` |
| Effects | `MaxHealthUpgrade`, `ExperienceScalarUpgrade`, `ActiveBody::setMaxHealth` | `Effect::MaxHealth`, `Effect::ExperienceScalar` |
| Power | `PowerPlantUpgrade::upgradeImplementation/onDelete`, `Energy::addPowerBonus/removePowerBonus` | `Effect::PowerPlant`, `add_power_bonus`, `remove_power_bonus` |

Stock data note: the Crusader carries two identical `MaxHealthUpgrade` modules for Composite
Armor (+100 each, `ADD_CURRENT_HEALTH_TOO`), so both fire.

The stock AI's Control Rods research in the playable skirmish is the object-upgrade
and PowerPlantUpgrade evidence (the plant's `EnergyBonus` raises its owner's production).

A module's `RemovesUpgrades` takes those object upgrades away when it fires. A captured
plant that is not disabled carries its PowerPlantUpgrade bonus to the new owner
(`PowerPlantUpgrade::onCapture`, `abilities::captured_control_rods_power_the_captor`).
An upgrade module this document does not cover reports a boundary note when it would
fire; modules that are also update modules stay stubs.

## Veterancy

Kills feed experience, experience sets a level, and levels change maximum health and
weapon damage and rate of fire, as in Zero Hour's `ExperienceTracker`. Evidence is
source-derived arithmetic, the synthetic veterancy tests and the experience and level
checks of `combat::crusader_attack_move` and `aircraft::comanche_attack`; no stock
executable was used. A Crusader that earns 200 experience becomes a veteran: 480 health becomes 576 with the same health fraction,
its shells hit for 66 and it fires every 50 frames instead of 60.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Kill credit | `ActiveBody::attemptDamage` → `Object::scoreTheKill` before `onDie` | `finish_hit` → `World::score_the_kill` |
| Rules for credit | playable victim side, `KINDOF_IGNORED_IN_GUI`, enemies only, none for objects under construction, victim's value at its own level | same checks (map players count as non-playable) |
| Experience | `ExperienceTracker::addExperiencePoints` (trainable killers, the level loop over `ExperienceRequired`) | `add_experience_points`, `veterancy::level_for` |
| Level change | `Object::onVeterancyLevelChanged`, `ActiveBody::onVeterancyLevelChanged` / `setMaxHealth(PRESERVE_RATIO)` | `on_veterancy_level_changed` |
| Weapon bonus | `Weapon::computeBonus`, `WeaponBonusSet::appendBonuses` (bonuses add relative to 1.0), GameData `WeaponBonus` lines and each weapon's own lines | `veterancy::Rules::compute`, `Definitions::bonus` |
| Applied bonuses | `getPrimaryDamage/Radius`, `getDelayBetweenShots`, `getClipReloadTime` (floor of the quotient), `onWeaponBonusChange` restarting a running delay | `World::fire`, `radius_damage`, the level change |
| Shells | `m_extraBonusFlags` = launcher's flags at launch, bonus at detonation | `Flight::bonus_flags` |

Bonus flags are the level's (VETERAN/ELITE/HERO) ORed with the object's
`m_weaponBonusCondition` ([weapon bonuses](#weapon-bonuses)); `RANGE` is computed but the
stock level bonuses leave it at 100%.

A level change runs the upgrade modules and gives the object the new level's
`Upgrade_Veterancy_VETERAN`/`ELITE`/`HEROIC` object upgrade (`UpgradeCenter` makes the
three; lowering a level removes none). The level also sets its WEAPONSET and ARMORSET
VETERAN/ELITE/HERO flag and clears the other two (REGULAR clears all three), so sets
conditioned on a level take over. Every object inherits the default
`AutoHealBehavior` they trigger: ELITE and HEROIC units repair 10 health a second, 5
seconds after their last damage (`combat::elite_units_repair_themselves`).

### Level gain feedback

Gaining a level above REGULAR (`Object::onVeterancyLevelChanged`) on an object not
IGNORED_IN_GUI adds GameData's LevelGainAnimationName (LevelGainedAnimation) as an
InGameUI world animation at the object's position plus its health box offset, shown for
LevelGainAnimationTime and rising LevelGainAnimationZRise a second, and plays MiscAudio
UnitPromoted on the object. Both are skipped while GameLogic's drawIconUI is off, and for
another player's stealthed, undetected and undisguised object
(`ingame::tests::stock_promoted_crusader_shows_the_level_gain_animation`).

### Experience routing

Experience sinks (`ExperienceSinkForRider`) and
`ExperienceScalarUpgrade` scale and redirect gains in `objects/veterancy.rs`. Pilot ejection (`EjectPilotDie`, `InheritsVeterancy`) and
`VeterancyGainCreate` (the pilot starts at least VETERAN) are in [OBJECTS](OBJECTS.md#pilots).
GarrisonContain and HelixContain set WEAPONBONUSCONDITION_GARRISONED on their riders
(GameData: 133% range, 125% damage); the solo difficulty conditions are in
[SCRIPTS](SCRIPTS.md#players-and-teams).

## Weapon bonuses

`objects/bonus.rs` ports the modules that set `m_weaponBonusCondition` bits; each change
restarts running shot delays (`onWeaponBonusChange`).

| Module | Original behavior | Rust |
|---|---|---|
| `WeaponBonusUpgrade` | PLAYER_UPGRADE on the upgraded object | `Effect::WeaponBonus` |
| `TempWeaponBonusHelper` | `doTempWeaponBonus`: the bonus lasts its frames; a different bonus replaces it, the same one restarts the timer | `do_temp_weapon_bonus` |
| `WeaponBonusUpdate` | every BonusDelay, allies alive within BonusRange (2D) and their passengers with all RequiredAffectKindOf and no ForbiddenAffectKindOf get the temporary bonus | `update_weapon_bonus` |
| `HordeUpdate` | infantry recount every UpdateRate, others once UpdateRate has passed; Count−1 allied matching members within Radius (bounding spheres) make a true member, and RubOffRadius of a true member an honorary one | `update_horde` |
| `evaluateMoraleBonus` | after each recount: HORDE, plus NATIONALISM and FANATICISM from the player's Upgrade_Nationalism/Upgrade_Fanaticism; `AllowedNationalism = No` removes both; a lost horde clears NATIONALISM but keeps FANATICISM (the original's quirk) | `evaluate_morale_bonus` |
| `PropagandaTowerBehavior` | first scan after one ScanDelay; every frame, armed SCORE objects in range get ENTHUSIASTIC (and SUBLIMINAL with UpgradeRequired) and HealPercentEachSecond (UpgradedHealPercentEachSecond); leaving the scan, selling, disabling, death or deletion removes the influence | `update_propaganda` |

Evidence: synthetic `objects::bonus::tests::temporary_bonus_expires_and_a_different_one_replaces_it`,
local `combat::speaker_tower_inspires_and_heals_nearby_allies` and
`combat::red_guards_horde_together`. A tower riding a vehicle that is itself contained
does not scan, as in the original. While a TempWeaponBonusHelper bonus runs (the Frenzy,
WeaponBonusUpdate) the unit takes TINT_STATUS_FRENZY: FRENZY_COLOR, or the stronger red
FRENZY_COLOR_INFANTRY on infantry, over 30 frames, below the disabled and subdual tints
(`presentation::tests::stock_frenzied_battlemaster_takes_the_frenzy_tint`). The horde
decal is in [MODELS](MODELS.md#shadows). Each scan plays the tower's PulseFX
(UpgradedPulseFX once the player has UpgradeRequired) at the tower
(`presentation::tests::stock_speaker_tower_pulses_each_scan`). Other players do not see
the pulse while the tower, or the Overlord carrying it, is stealthed and undetected.

## Overcharge

`objects/overcharge.rs` ports `OverchargeBehavior`. The TOGGLE_OVERCHARGE button sends
MSG_TOGGLE_OVERCHARGE, and `groupToggleOvercharge` toggles each selected reactor; the
CHECK_LIKE button shows checked while it is on. Script command buttons skip it, as in
the original. While on, the owner gets the template's EnergyBonus (`addPowerBonus`),
and every frame the reactor takes HealthPercentToDrainPerSecond of its maximum health
as PENALTY damage. Below NotAllowedWhenHealthBelowPercent it switches itself off.
Stock data gives 0%, so a reactor left on burns down. Disabling the reactor takes the
bonus away with its production (`onDisabledEdge`), and capture moves it to the new
owner. Evidence `base::china_reactor_overcharge_adds_power_and_drains_health`. It also
extends the rods ([MODELS](MODELS.md#condition-models)). Switching itself off tells the
owner GUI:OverchargeExhausted with an information radar event at the reactor
(`sounds::tests::stock_plan_and_overcharge_messages_reach_their_players`).

## Generals' promotions

`science.rs` ports `RankInfoStore`, `ScienceStore` and the Player's rank state. A kill gives
`addSkillPointsForKill` (`SkillPointValue`, else the victim's `ExperienceValue`), promotions
add purchase points and granted sciences, and MSG_PURCHASE_SCIENCE follows
`isCapableOfPurchasingScience`. `ProductionPrerequisite` sciences, button sciences and
`RequiredScience` powers read it. The game client's GENERAL panel lists the PlayerTemplate's
Rank 1, 3 and 8 sets, hiding missing and SCRIPT_ONLY buttons
(`populatePurchaseScience`; the USA rank-8 MOAB placeholder comes from the Strategy
Center's upgrade instead). A script's PLAYER_SCIENCE_AVAILABILITY puts a science on
the player's disabled or hidden list (`setScienceAvailability`), which greys out or
hides the button whose first science it is. Every added science, whether bought,
granted or from a promotion, runs `Player::addScience`: each of the player's special
power modules with that RequiredScience runs `onSpecialPowerCreation` and is then ready
at once (`setReadyFrame`). `grantScience` (scripts, `GrantScienceUpgrade`) adds only an
IsGrantable science. The skirmish AI spends points on a random AISideInfo SkillSet
(`doUpgradesAndSkills`) and fires the first ready source of each of its teams at
the richest enemy spot
(SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST, `computeSuperweaponTarget`; a player
without an AI fires nothing). Up to 10x10 spots over the enemy's structure positions
(the map without any; only x is inset by the radius), scanned from a random corner,
weigh each enemy object's build cost from 1 at the center to 0.5 at twice the
radius (`getPlayerSuperweaponValue`); a fine-tune pass at the radius then walks the
11-step diagonal the source's `(x-5)` offsets trace on both axes, averaging ties.
Command centers and superweapons count a tenth and flying aircraft not at all
(`abilities::script_artillery_barrage_prefers_tanks_beside_the_command_center`). For a
Sneak Attack they count five times, and base defenses and units other than dozers and
harvesters count five times against the spot. A skirmish AI's Cluster Mines instead
fall on its own base circle toward its Center, Flank or Backdoor path, chosen at
random (`AISkirmishPlayer::computeSuperweaponTarget`,
`abilities::script_cluster_mines_guard_the_ai_base_entrance`). A Sneak Attack
there moves to the first legal site for its ReferenceObject in rings around that spot
(`calcClosestConstructionZoneLocation`); a spot that is already clear counts as a failure
there, so it holds fire (`abilities::script_sneak_attack_finds_room_beside_the_enemy_base`). Skill points
gained scale by the script's PLAYER_AFFECT_RECEIVING_EXPERIENCE modifier
(`Player::setSkillPointsModifier`, rounded up).

`CashBountyPower` raises the player's `m_cashBountyPercent` to its Bounty and never
lowers it. This happens when its object is created and the player has the power's
RequiredScience (`onObjectCreated`), when that science is granted or bought, and, as in
the original, on every module when a SpecialPowerCreate building completes construction,
whatever the sciences. Each enemy kill then pays that share of the victim's build cost,
rounded up and counted as earned, with a yellow `GUI:AddCash` 10 above the killer
(`Player::doBountyForKill`). Victims under construction pay nothing. Evidence
`abilities::gla_cash_bounty`.

## Upgraded sets

`WeaponSetUpgrade` sets WEAPONSET_PLAYER_UPGRADE and `ArmorUpgrade` ARMORSET_PLAYER_UPGRADE
([weapon and armor sets](ATTACK.md#weapon-coverage)); the object keeps its template. A launch bone
that exists only on the upgraded model launches from the object's origin. The remaining
upgrade module types stay a boundary note.

## Drones

The stock Battle, Scout and Hellfire drone upgrades run `ObjectCreationUpgrade`'s OCL
through the normal production queue. `SlavedUpdate` reads its integer range fields
as integers and checks priorities every seven frames (30 / 4): urgent repair, the
master's victim, scouting its path destination, idle repair, then guard wandering.
Guard wandering retains the source's use of GuardMaxRange and its addition to the
previous pinned point. The Hellfire drone uses WINGS with RELATIVE_TO_HIGHEST_LAYER;
[aircraft destination reservations](PATHFINDING.md) keep drones over ground units
without stacking flying goals. Evidence is source-derived control flow and local
integration with stock data; no stock-executable comparison was run.

| Lifecycle | Original source | Core |
|---|---|---|
| Buy/create | ObjectCreationUpgrade; ObjectCreationList `reallyCreate`; SlavedUpdate `startSlavedEffects` | upgrade production → OCL → `enslave` (unselectable, guard offset, stealth grant) |
| Serve | SlavedUpdate `update`, `doAttackLogic`, `doScoutLogic`, `doGuardLogic` | `objects/slaved.rs`; Scout Drone's DRONE_SPOTTING flag feeds the existing weapon bonus calculation |
| Repair | SlavedUpdate `doRepairLogic`, `setRepairState`, `moveToNewRepairSpot`, `endRepair` | unpack (15 frames), random ready, extend (5), weld, retract (5); per-frame healing after welding begins, SET_PANIC and precise-Z movement between spots; arm model conditions |
| Lose master | SlavedUpdate `stopSlavedEffects`, `update`; PhysicsBehavior `update` | clear slave effects, DISABLED_UNMANNED, fall and ground death; live manned drones are exempt from KillWhenRestingOnGround |
| Lose drone | UpgradeDie; Object `removeUpgrade` | remove its upgrade from the producer, reset its fired upgrade modules, permit replacement |

OCL objects retain their source as producer. Evidence: `base::humvee_drone`,
`hellfire_drone_attacks_with_its_master`, `battle_drone_repairs_its_master`,
`scout_drone_reveals_and_follows`, `a_drone_crashes_when_its_master_dies` and
`lost_drone_can_be_bought_again`. The repair and master-loss tests use synthetic
initial damage on stock units. DRONE_SPOTTING sets only the bonuses authored on a
weapon; it is not a blanket range increase for every USA vehicle. Each weld start makes
RepairWeldingSys at the default model's pristine RepairWeldingFXBone, added unrotated to the
drone's position. Its particles live the weld's frames times 30 (the original's
setLifetimeRange quirk), and MiscAudio RepairSparks plays at the drone's position rather than
the bone. With StayOnSameLayerAsMaster the drone takes its master's bridge layer every
update. The arm's model condition (`setRepairModelConditionStates`) starts PACKING, then
shows UNPACKING to unpack, FIRING_B to extend, FIRING_C to retract between spots and PACKING
again when the repair ends.

## Battle plans

`BattlePlanUpdate` runs the Strategy Center's idle, unpacking, active and packing transitions;
the OPTION_ONE..THREE buttons choose the plan. Active plans set the player's army weapon bonus
conditions (GameData's BATTLEPLAN_* bonuses) for ValidMemberKindOf objects, and HoldTheLine
scales their damage taken and the center's maximum health. Ending a plan paralyzes the army for
BattlePlanChangeParalyzeTime. Search and Destroy multiplies its members' vision and shroud
clearing ranges by SearchAndDestroyPlanSightRangeScalar while any center runs it (new members
get the player's product of scalars), and the center's own by
StrategyCenterSearchAndDestroySightRangeScalar with its `StealthDetectorUpdate` enabled;
evidence `base::search_and_destroy_sight`. The center's StrategyCenterGun (AutoChooseSources NONE)
is locked as its weapon from creation and its turret (InitiallyDisabled) works only once Bombardment
unpacks; leaving Bombardment idles the center and recenters the turret, packing only once it is
centered, so a target in range (reacquired by the idle center) keeps the plan up. A disabled
turret's machine stops, as does a packed `DeployStyleAIUpdate` unit's; evidence
`base::bombardment_gun`. A new plan shows its MessageLabel to every player. The center's `SpecialAbility` module has no recharge here.

## Other upgrade modules

`CommandSetUpgrade` (`Object::setCommandSetStringOverride`; `offered_upgrades` includes the
template's alternative sets), `WeaponBonusUpgrade`, `StealthUpgrade`, `LocomotorSetUpgrade`
(SET_NORMAL_UPGRADED at once), `GrantScienceUpgrade`, `PassengersFireUpgrade`,
`ReplaceObjectUpgrade` and `GrantUpgradeCreate` take effect when triggered; `RemovesUpgrades`
forgets the upgrade and resets the modules it activated. `ReplaceObjectUpgrade` (the Demo
and Toxin generals' fake buildings made real) takes the old footprint off the pathfind map
before the replacement joins the same team at the same transform; the replacement then runs
its build-complete create modules (a supply stash becomes a working supply center) and counts
as a completed structure: power, a built building on the score, the AI player notified.
`RadarUpgrade` and
`CostModifierUpgrade` are read from the player's living fired modules (`has_radar`, `build_cost`),
so deletion and capture need no bookkeeping. Equal cost changes (KindOf and percent) count
once, as `Player::addKindOfProductionCostChange` reference-counts them: a second oil
refinery adds no discount (`base::oil_refinery_discounts_vehicles`). As `Object::onDisabledEdge` counts it, a
disabled object's radar does not count, and a brown-out disables every radar that is not
disable-proof (`Player::hasRadar`). Without radar the minimap is dark, and the local
player hears RadarNotifyOnlineSound or RadarNotifyOfflineSound when it changes.
`ModelConditionUpgrade` sets its ConditionFlag on the object for good
(`setModelConditionState`), and the game client picks condition states with it.
`StealthUpgrade` on a SPAWNS_ARE_THE_WEAPONS object also gives its current spawn
slaves CAN_STEALTH (`giveSlavesStealthUpgrade`; later replacements do not get it), and
such an object stealths only while every slave may (`areAllSlavesStealthed`), else it
marks them detected (`revealSlaves`). A fired `RadarUpgrade` runs the object's
`RadarUpdate::extendRadar`: RADAR_EXTENDING until the frame after RadarExtendTime has
passed, then RADAR_UPGRADED for good.

`SubObjectsUpgrade` appends all `ShowSubObjects` and `HideSubObjects` fields and,
when triggered, applies shows before hides. The authoritative object retains the
requests in insertion order, replacing repeated case-insensitive names in place
(`Drawable::showSubObject`). Removing an upgrade resets its trigger without undoing
these requests. The client applies them after condition-state visibility on every
model, including after damage replaces a model; [MODELS](MODELS.md#condition-models)
owns hierarchy propagation and shadow handling. No stock USA template uses this
module. The isolated stock-data gameplay test
`base::bomb_truck_upgrade_loads_follow_research` checks the five-second biological
and high-explosive research, combined load and independence of a second truck;
the source-derived synthetic test
`subobject_overrides_replace_names_in_place_and_survive_upgrade_removal` checks
replacement order and upgrade removal. This shared module evidence does not
establish GLA roster parity.
