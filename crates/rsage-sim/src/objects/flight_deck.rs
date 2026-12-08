//! FlightDeckBehavior: the aircraft carrier's deck as a parking place, its payload,
//! queue cleanup, replacements and launch waves, and the orders it passes to its
//! aircraft, from FlightDeckBehavior.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! See docs/AIRCRAFT.md.
use super::*;
use crate::production::{self as prod, DeckOrder, DeckSpec};

const FOREVER: u32 = u32::MAX;
/// calcBestParkingAssignment's answer: where to park and, when promoted, (the jet's
/// space, the better space).
type BestParking = ([f32; 3], Option<(usize, usize)>);

impl World {
    /// The flight deck spec of a carrier producer.
    pub(super) fn deck_spec(&self, producer: u32) -> Option<&DeckSpec> {
        self.parking_spec(producer)?.deck.as_deref()
    }
    /// The carrier's position and yaw.
    fn deck_transform(&self, producer: u32) -> ([f32; 3], f32) {
        let o = self.object(producer).unwrap();
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(producer))
            .map_or(o.angle, |e| e.angle);
        (o.position, angle)
    }
    pub(super) fn deck_transform_angle(&self, producer: u32) -> f32 {
        self.deck_transform(producer).1
    }
    fn deck_world(&self, producer: u32, v: [f32; 3]) -> [f32; 3] {
        let (position, angle) = self.deck_transform(producer);
        crate::supply::to_world(position, angle, v)
    }
    /// `Object::getCarrierDeckHeight`: the producer's LandingDeckHeightOffset.
    pub(super) fn carrier_deck_height(&self, id: u32) -> f32 {
        self.object(id).map_or(0.0, |o| {
            self.deck_spec(o.producer).map_or(0.0, |d| d.deck_offset)
        })
    }
    /// The ground under an object for physics and locomotion: OBJECT_STATUS_DECK_HEIGHT_OFFSET
    /// raises it by the carrier's deck height.
    pub(super) fn deck_ground_offset(&self, id: u32) -> f32 {
        if self.object(id).is_some_and(|o| o.on_deck) {
            self.carrier_deck_height(id)
        } else {
            0.0
        }
    }
    /// buildInfo's payload: one PayloadTemplate aircraft on each space, on the deck.
    pub(super) fn deck_build_payload(&mut self, producer: u32) {
        let Some(deck) = self.deck_spec(producer).cloned() else {
            return;
        };
        let Some(template) = self.templates.iter().position(|t| t.name == deck.payload) else {
            return;
        };
        let (_, carrier_angle) = self.deck_transform(producer);
        let player = self.object(producer).unwrap().actor.player;
        for (i, space) in deck.spaces.iter().enumerate() {
            let at = self.deck_world(producer, space.prep);
            let setup = Setup {
                id: None,
                player,
                unit: self.templates[template].name.clone(),
                position: at,
                angle: crate::locomotor::normalize(carrier_angle + space.angle),
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            };
            let Ok(id) = self.new_object(&setup) else {
                continue;
            };
            let index = self.index(id).unwrap();
            let o = self.objects[index].as_mut().unwrap();
            o.producer = producer;
            o.on_deck = true;
            self.register_spawned(id)
                .expect("validated payload registration");
            if let Some(p) = self
                .production
                .as_mut()
                .and_then(|s| s.parking.get_mut(&producer))
            {
                p.spaces[i] = (id, false);
            }
        }
    }
    /// FlightDeckBehavior::calcPPInfo in world space.
    pub(super) fn deck_pp_info(&self, producer: u32, id: u32) -> Option<prod::PpInfo> {
        let deck = self.deck_spec(producer)?;
        let p = self.production.as_ref()?.parking.get(&producer)?;
        let i = p.spaces.iter().position(|s| s.0 == id)?;
        let space = &deck.spaces[i];
        let rr = &deck.runways[space.runway];
        let (_, angle) = self.deck_transform(producer);
        let world = |v| self.deck_world(producer, v);
        let (prep, start, end) = (world(space.prep), world(rr.start), world(rr.end));
        let (landing_start, landing_end) = (world(rr.landing_start), world(rr.landing_end));
        const APPROACH_DIST: f32 = 0.75;
        let height = self.parking_spec(producer)?.approach_height + deck.deck_offset;
        let mut exit = end;
        exit[0] += (end[0] - start[0]) * APPROACH_DIST;
        exit[1] += (end[1] - start[1]) * APPROACH_DIST;
        exit[2] = end[2] + height;
        let mut approach = landing_start;
        approach[0] += (landing_start[0] - landing_end[0]) * APPROACH_DIST;
        approach[1] += (landing_start[1] - landing_end[1]) * APPROACH_DIST;
        approach[2] = landing_start[2] + height;
        let d = [start[0] - end[0], start[1] - end[1], start[2] - end[2]];
        let mut info = prod::PpInfo {
            parking_space: prep,
            parking_orientation: angle + space.angle,
            runway_prep: prep,
            runway_start: start,
            runway_end: end,
            runway_approach: approach,
            runway_exit: exit,
            runway_landing_start: landing_start,
            runway_landing_end: landing_end,
            hangar_internal: prep,
            hangar_internal_orient: angle + space.angle,
            runway_takeoff_dist: (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
        };
        if p.runways.iter().any(|r| r.0 == id) {
            info.runway_start = info.runway_prep;
        }
        Some(info)
    }
    /// The runway `reserveRunway` looks at: a front space's for takeoff, any space's for
    /// landing.
    fn deck_runway_of(&self, producer: u32, id: u32, landing: bool) -> Option<usize> {
        let deck = self.deck_spec(producer)?;
        let p = self.production.as_ref()?.parking.get(&producer)?;
        let count = if landing {
            p.spaces.len()
        } else {
            deck.runways.len()
        };
        let i = p.spaces[..count.min(p.spaces.len())]
            .iter()
            .position(|s| s.0 == id)?;
        Some(deck.spaces[i].runway)
    }
    /// What FlightDeckBehavior::reserveRunway would answer.
    pub(super) fn deck_runway_available(&self, producer: u32, id: u32, landing: bool) -> bool {
        let Some(runway) = self.deck_runway_of(producer, id, landing) else {
            return false;
        };
        let p = &self.production.as_ref().unwrap().parking[&producer];
        let r = p.runways[runway];
        let holder = if landing { r.1 } else { r.0 };
        holder == id || holder == 0
    }
    /// FlightDeckBehavior::reserveRunway.
    pub(super) fn deck_reserve_runway(&mut self, producer: u32, id: u32, landing: bool) -> bool {
        self.parking_state(producer);
        let Some(runway) = self.deck_runway_of(producer, id, landing) else {
            return false;
        };
        let p = self
            .production
            .as_mut()
            .unwrap()
            .parking
            .get_mut(&producer)
            .unwrap();
        let r = &mut p.runways[runway];
        let holder = if landing { &mut r.1 } else { &mut r.0 };
        if *holder == id {
            true
        } else if *holder == 0 {
            *holder = id;
            true
        } else {
            false
        }
    }
    /// The taxi bones of the jet's runway (world space).
    pub(super) fn deck_taxi(&self, producer: u32, id: u32) -> Option<Vec<[f32; 3]>> {
        let runway = self.deck_runway_of(producer, id, true)?;
        let rr = &self.deck_spec(producer)?.runways[runway];
        Some(
            rr.taxi
                .iter()
                .map(|&v| self.deck_world(producer, v))
                .collect(),
        )
    }
    /// The creation bones of the jet's runway (world space).
    pub(super) fn deck_creation(&self, producer: u32, id: u32) -> Option<Vec<[f32; 3]>> {
        let runway = self.deck_runway_of(producer, id, true)?;
        let rr = &self.deck_spec(producer)?.runways[runway];
        Some(
            rr.creation
                .iter()
                .map(|&v| self.deck_world(producer, v))
                .collect(),
        )
    }
    /// isAbleToGiveUpParkingSpace: whether someone else may have the jet's space, and
    /// whether the check purges the jet's pending landing command.
    fn deck_give_up(&self, producer: u32, jet: u32) -> (bool, bool) {
        let Some(o) = self.object(jet) else {
            return (true, false);
        };
        if o.airborne_target {
            return (true, false);
        }
        let Some(ai) = o.ai.as_ref().filter(|_| o.jet.is_some()) else {
            return (false, false);
        };
        if !ai.is_idle() && !jet_taxiing_to_parking(ai.state()) {
            let pending_enter = o
                .jet
                .and_then(|j| j.pending)
                .is_some_and(|(cmd, _)| matches!(cmd, JetCommand::Enter(_)));
            let order = self
                .production
                .as_ref()
                .and_then(|s| s.parking.get(&producer))
                .and_then(|p| p.deck.as_ref())
                .map_or(DeckOrder::None, |d| d.order);
            if pending_enter || order == DeckOrder::Idle {
                return (false, true);
            }
            let p = &self.production.as_ref().unwrap().parking[&producer];
            if p.runways.iter().any(|r| r.0 == jet) {
                return (false, false);
            }
            return (true, false);
        }
        (false, false)
    }
    /// isAbleToGiveUpParkingSpace with its pending-command purge.
    fn deck_give_up_mut(&mut self, producer: u32, jet: u32) -> bool {
        let (give_up, purge) = self.deck_give_up(producer, jet);
        if purge
            && let Some(index) = self.index(jet)
            && let Some(j) = self.objects[index].as_mut().unwrap().jet.as_mut()
        {
            j.pending = None;
        }
        give_up
    }
    /// isAbleToMoveForward: on the deck, and idle or reloading.
    fn deck_able_to_move_forward(&self, jet: u32) -> bool {
        let Some(o) = self.object(jet) else {
            return false;
        };
        let Some(ai) = o.ai.as_ref() else {
            return false;
        };
        !o.airborne_target && (ai.is_idle() || ai.state() == Some(ai::jet::RELOAD_AMMO))
    }
    /// isInPositionToTakeoff: on a front space and within sqrt(10) of it (2D).
    fn deck_in_position(&self, producer: u32, jet: u32) -> bool {
        let (Some(deck), Some(o)) = (self.deck_spec(producer), self.object(jet)) else {
            return false;
        };
        if o.ai.is_none() {
            return false;
        }
        let p = &self.production.as_ref().unwrap().parking[&producer];
        for i in 0..deck.runways.len().min(p.spaces.len()) {
            if p.spaces[i].0 == jet {
                let prep = self.deck_world(producer, deck.spaces[i].prep);
                let (dx, dy) = (o.position[0] - prep[0], o.position[1] - prep[1]);
                return dx * dx + dy * dy < 10.0;
            }
        }
        false
    }
    /// calcBestParkingAssignment without its effects: the position to park at and,
    /// when the jet is promoted, (its space, the better space).
    pub(super) fn deck_best(&self, producer: u32, id: u32) -> Option<BestParking> {
        let deck = self.deck_spec(producer)?;
        let p = self.production.as_ref()?.parking.get(&producer)?;
        let mine = p.spaces.iter().position(|s| s.0 == id);
        let runway = mine.map(|i| deck.spaces[i].runway);
        let mut pos = mine.map(|i| self.deck_world(producer, deck.spaces[i].prep));
        let mut check_in_way = false;
        let mut best = None;
        for (index, space) in p.spaces.iter().enumerate() {
            if Some(index) == mine {
                return Some((pos.unwrap_or_default(), best.map(|b| (index, b))));
            }
            if Some(deck.spaces[index].runway) != runway {
                continue;
            }
            let occupant = space.0;
            let free = self.object(occupant).is_none() || self.deck_give_up(producer, occupant).0;
            if free {
                if !check_in_way {
                    best = Some(index);
                    check_in_way = true;
                    pos = Some(self.deck_world(producer, deck.spaces[index].prep));
                }
            } else if check_in_way {
                // A plane is parked between us and the best spot.
                check_in_way = false;
                pos = mine.map(|i| self.deck_world(producer, deck.spaces[i].prep));
                best = None;
            }
        }
        pos.map(|p| (p, None))
    }
    /// calcBestParkingAssignment: the promoted jet swaps spaces with the better
    /// space's occupant. Returns the position to park at.
    pub(super) fn deck_promote(&mut self, producer: u32, id: u32) -> Option<[f32; 3]> {
        // The give-up checks purge pending landings of the same runway's jets ahead.
        let deck = self.deck_spec(producer)?.clone();
        let occupants: Vec<u32> = self
            .production
            .as_ref()?
            .parking
            .get(&producer)?
            .spaces
            .iter()
            .map(|s| s.0)
            .collect();
        let mine = occupants.iter().position(|&o| o == id);
        let runway = mine.map(|i| deck.spaces[i].runway);
        for (index, &occupant) in occupants.iter().enumerate() {
            if Some(index) == mine {
                break;
            }
            if Some(deck.spaces[index].runway) == runway && self.object(occupant).is_some() {
                self.deck_give_up_mut(producer, occupant);
            }
        }
        let (pos, swap) = self.deck_best(producer, id)?;
        if let Some((mine, best)) = swap {
            let other = self.deck_occupant(producer, best);
            let other = if self.object(other).is_some() {
                other
            } else {
                0
            };
            let p = self
                .production
                .as_mut()
                .unwrap()
                .parking
                .get_mut(&producer)
                .unwrap();
            p.spaces[mine].0 = other;
            p.spaces[best].0 = id;
        }
        Some(pos)
    }
    /// FlightDeckBehavior::update after its healing.
    pub(super) fn update_deck(&mut self, producer: u32) {
        let Some(deck) = self.deck_spec(producer).cloned() else {
            return;
        };
        let now = self.tick;
        self.update_parking(producer);
        if self.parking_state(producer).is_none() {
            return;
        }
        let cols = deck.runways.len();
        // Keep the aircraft near the front: an idle plane moves up into a space whose
        // plane is out, one plane per runway per cleanup.
        let next_cleanup = self.deck_state(producer).next_cleanup;
        if now >= next_cleanup {
            self.deck_state(producer).next_cleanup = now + deck.cleanup_frames;
            let mut complete = vec![false; cols];
            let count = deck.spaces.len();
            for i in 0..count {
                let occupant = self.deck_occupant(producer, i);
                let non_idle = self.object(occupant).map(|_| occupant);
                let free = match non_idle {
                    None => true,
                    Some(jet) => self.deck_give_up_mut(producer, jet),
                };
                if !free {
                    continue;
                }
                let runway = deck.spaces[i].runway;
                // The candidate is the same runway's next space back; a runway that
                // already moved a plane this cleanup is skipped.
                if i + cols >= count || complete[runway] {
                    continue;
                }
                let behind = i + cols;
                let parked = self.deck_occupant(producer, behind);
                if self.object(parked).is_some() && self.deck_able_to_move_forward(parked) {
                    let p = self.deck_parking(producer);
                    p.spaces[i].0 = parked;
                    p.spaces[behind].0 = non_idle.unwrap_or(0);
                    let index = self.index(parked).unwrap();
                    self.objects[index].as_mut().unwrap().reassign_parking = true;
                    let prep = self.deck_world(producer, deck.spaces[i].prep);
                    self.command(
                        parked,
                        CommandSource::Ai,
                        |ai, view, rng, effects, _, ctx| {
                            ai.jet_taxi_from_hangar(view, parked, rng, effects, ctx, producer, prep)
                        },
                    );
                    complete[runway] = true;
                    self.deck_state(producer).next_cleanup = now + deck.human_follow_frames;
                }
            }
        }
        // Replace lost aircraft, one at a time.
        let d = self.deck_state(producer);
        if d.next_allowed_production <= now {
            d.started_production = FOREVER;
        }
        let empty = (0..deck.spaces.len()).any(|i| self.deck_occupant(producer, i) == 0);
        if empty {
            let template = self.templates.iter().position(|t| t.name == deck.payload);
            let busy = self
                .production
                .as_ref()
                .and_then(|s| s.queues.get(&producer))
                .is_some_and(|q| !q.entries.is_empty());
            let next = self.deck_state(producer).next_allowed_production;
            if let Some(template) = template
                && !busy
                && now >= next
                && self.queue_unit_for_free(producer, template)
            {
                let d = self.deck_state(producer);
                d.started_production = now;
                d.next_allowed_production =
                    now + deck.replacement_frames + deck.dock_animation_frames;
            }
        }
        // NO_ATTACK while the deck holds no aircraft.
        let has_aircraft = (0..deck.spaces.len()).any(|i| self.deck_occupant(producer, i) != 0);
        if let Some(index) = self.index(producer) {
            self.objects[index].as_mut().unwrap().no_attack = !has_aircraft;
        }
        // Launch waves: raise the ramp, launch when it is up, fire the catapult and
        // lower the ramp.
        for i in 0..cols {
            let jet = self.deck_occupant(producer, i);
            if self.object(jet).is_some()
                && !self.deck_give_up_mut(producer, jet)
                && self.deck_in_position(producer, jet)
                && self.deck_has_takeoff_orders(producer)
                && self.deck_state(producer).next_launch_wave[i] <= now
            {
                let d = self.deck_state(producer);
                if !d.ramp_up[i] {
                    d.ramp_up[i] = true;
                    d.ramp_up_frame[i] = now + deck.launch_ramp_frames;
                    d.lower_ramp_frame[i] = FOREVER;
                    d.ramp_door[i] = Some(true);
                }
                if d.ramp_up[i]
                    && d.ramp_up_frame[i] <= now
                    && self.object(jet).unwrap().ai.is_some()
                {
                    self.deck_order_plane(producer, jet);
                    let d = self.deck_state(producer);
                    d.next_launch_wave[i] = now + deck.launch_wave_frames;
                    d.catapult_frame[i] = now + deck.catapult_fire_frames;
                    d.lower_ramp_frame[i] = now + deck.lower_ramp_frames;
                }
            }
            if self.deck_state(producer).catapult_frame[i] <= now {
                self.deck_state(producer).catapult_frame[i] = FOREVER;
                let runway = &deck.runways[i];
                let position = self.deck_world(producer, runway.start);
                let angle = self.deck_transform_angle(producer) + runway.start_angle;
                self.notices.push(Notice::DeckCatapult {
                    object: producer,
                    runway: i,
                    position,
                    angle,
                });
            }
            let d = self.deck_state(producer);
            if d.ramp_up[i] && d.lower_ramp_frame[i] <= now {
                d.ramp_up[i] = false;
                d.ramp_door[i] = Some(false);
            }
        }
    }
    fn deck_parking(&mut self, producer: u32) -> &mut prod::Parking {
        self.production
            .as_mut()
            .unwrap()
            .parking
            .get_mut(&producer)
            .unwrap()
    }
    fn deck_state(&mut self, producer: u32) -> &mut prod::Deck {
        self.deck_parking(producer).deck.as_mut().unwrap()
    }
    fn deck_occupant(&self, producer: u32, space: usize) -> u32 {
        self.production
            .as_ref()
            .and_then(|s| s.parking.get(&producer))
            .and_then(|p| p.spaces.get(space))
            .map_or(0, |s| s.0)
    }
    /// hasTakeoffOrders: an attack order whose target is gone is forgotten.
    fn deck_has_takeoff_orders(&mut self, producer: u32) -> bool {
        match self.deck_state(producer).order {
            DeckOrder::Guard(_) | DeckOrder::AttackPosition(_) | DeckOrder::AttackMove(_) => true,
            DeckOrder::Attack(target) => {
                if self.object(target).is_some() {
                    return true;
                }
                self.deck_state(producer).order = DeckOrder::None;
                false
            }
            DeckOrder::Idle | DeckOrder::None => false,
        }
    }
    /// FlightDeckBehavior::aiDoCommand: a player's or script's attack, guard,
    /// attack-move or stop becomes the deck's order and goes to every aircraft that
    /// is out; anything else clears it. The carrier itself never acts.
    pub(super) fn deck_command(&mut self, carrier: u32, order: DeckOrder) {
        if self.parking_state(carrier).is_none() || self.deck_spec(carrier).is_none() {
            return;
        }
        self.deck_state(carrier).order = order;
        if order == DeckOrder::None {
            return;
        }
        // propagateOrdersToPlanes.
        let count = self.deck_parking(carrier).spaces.len();
        for i in 0..count {
            let jet = self.deck_occupant(carrier, i);
            if self.object(jet).is_some() && self.deck_give_up_mut(carrier, jet) {
                self.deck_order_plane(carrier, jet);
            }
        }
    }
    /// propagateOrderToSpecificPlane.
    fn deck_order_plane(&mut self, carrier: u32, jet: u32) {
        let order = self.deck_state(carrier).order;
        let source = CommandSource::Ai;
        match order {
            DeckOrder::Guard(position) => {
                let cmd = JetCommand::GuardPosition(position, 0);
                if !self.jet_gate(jet, source, cmd) {
                    self.guard_position_order(jet, position, 0, source);
                }
            }
            DeckOrder::AttackPosition(position) => {
                if !self.jet_gate(jet, source, JetCommand::AttackPosition(position)) {
                    self.attack_position_order(jet, position, source, ai::NO_MAX_SHOTS_LIMIT);
                }
            }
            // aiForceAttackObject(CMD_FROM_PLAYER); a parked jet replays it after
            // takeoff as a plain attack.
            DeckOrder::Attack(target) => {
                if self.object(target).is_some()
                    && !self.jet_gate(jet, CommandSource::Player, JetCommand::Attack(target))
                {
                    self.attack_object_order(jet, target, true);
                }
            }
            DeckOrder::AttackMove(position) => {
                let cmd = JetCommand::AttackMove(position);
                if !self.jet_gate(jet, source, cmd) {
                    self.attack_move_order(jet, position, source);
                }
            }
            DeckOrder::Idle => {
                if !self.jet_gate(jet, source, JetCommand::Enter(carrier)) {
                    self.jet_land_order(jet, carrier, false, source);
                }
            }
            DeckOrder::None => {}
        }
    }
    /// FlightDeckBehavior::exitObjectViaDoor: the new aircraft takes the first empty
    /// space, appears at its runway's first creation bone and taxis to the space.
    pub(super) fn exit_deck(&mut self, producer: u32, template: usize) {
        let player = self.object(producer).unwrap().actor.player;
        let setup = Setup {
            id: None,
            player,
            unit: self.templates[template].name.clone(),
            position: self.object(producer).unwrap().position,
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        let index = self.index(id).unwrap();
        self.objects[index].as_mut().unwrap().producer = producer;
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        let Some(space) = p.spaces.iter().position(|s| s.0 == 0) else {
            return;
        };
        p.spaces[space].0 = id;
        let offset = self.jet_data(index).map_or(0.0, |j| j.parking_offset);
        let info = self.reserve_space(producer, id, offset).unwrap_or_default();
        let deck = self.deck_spec(producer).unwrap();
        let rr = &deck.runways[deck.spaces[space].runway];
        let (creation, start_angle) = (rr.creation.first().copied(), rr.start_angle);
        let (_, angle) = self.deck_transform(producer);
        if let Some(c) = creation {
            let at = self.deck_world(producer, c);
            self.set_position(id, at).ok();
        }
        self.set_orientation(id, crate::locomotor::normalize(angle + start_angle))
            .ok();
        self.register_spawned(id)
            .expect("validated production registration");
        let goal = info.runway_prep;
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.jet_taxi_from_hangar(view, id, rng, effects, ctx, producer, goal)
        });
        self.ai_unit_produced(producer, id);
        self.score_built(id, true);
        self.academy_unit_produced(producer, id);
    }
    /// The DOOR_2.. ramp animation flags of a carrier.
    pub(super) fn deck_flags(&self, id: u32) -> Vec<&'static str> {
        const FLAGS: [[&str; 2]; 3] = [
            ["DOOR_2_OPENING", "DOOR_2_CLOSING"],
            ["DOOR_3_OPENING", "DOOR_3_CLOSING"],
            ["DOOR_4_OPENING", "DOOR_4_CLOSING"],
        ];
        let Some(d) = self
            .production
            .as_ref()
            .and_then(|s| s.parking.get(&id))
            .and_then(|p| p.deck.as_ref())
        else {
            return vec![];
        };
        d.ramp_door
            .iter()
            .enumerate()
            .filter_map(|(i, door)| {
                let f = FLAGS.get(i)?;
                door.map(|open| if open { f[0] } else { f[1] })
            })
            .collect()
    }
}

/// JetAIUpdate::isTaxiingToParking.
pub(super) fn jet_taxiing_to_parking(state: Option<u32>) -> bool {
    use ai::jet::*;
    matches!(
        state,
        Some(
            TAXI_FROM_HANGAR
                | TAXI_FROM_LANDING
                | ORIENT_FOR_PARKING_PLACE
                | RELOAD_AMMO
                | TAKING_OFF_AWAIT_CLEARANCE
                | TAXI_TO_TAKEOFF
                | PAUSE_BEFORE_TAKEOFF
                | TAKING_OFF
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::{DeckRunway, DeckSpace, Exit, ParkingSpec, Spec};

    const DECK: f32 = 45.0;

    /// A carrier at (100, 100) facing +x with two runways of two spaces each, and a
    /// payload aircraft with a plain (non-jet) AI.
    fn world() -> World {
        let spec = |data| ModuleSpec {
            data,
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let carrier_ai = spec(ModuleData::AiUpdate {
            tag: "deck".into(),
            dozer_bored_frames: None,
            dozer: None,
            forbid_player_commands: false,
            locomotor_sleep: crate::scheduler::SLEEP_FOREVER,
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
            flight_deck: true,
            transport: false,
        });
        let mut aircraft_ai = carrier_ai.clone();
        let ModuleData::AiUpdate { flight_deck, .. } = &mut aircraft_ai.data else {
            unreachable!()
        };
        *flight_deck = false;
        let templates = vec![
            ThingTemplate {
                name: "Carrier".into(),
                kind_of: vec![
                    "IMMOBILE".into(),
                    "FS_AIRFIELD".into(),
                    "AIRCRAFT_CARRIER".into(),
                ],
                modules: vec![carrier_ai],
                ..Default::default()
            },
            ThingTemplate {
                name: "Raptor".into(),
                kind_of: vec!["AIRCRAFT".into()],
                modules: vec![aircraft_ai],
                ..Default::default()
            },
        ];
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![Setup {
                id: Some(1),
                player: 2,
                unit: "Carrier".into(),
                position: [100.0, 100.0, 0.0],
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            }],
            ..Default::default()
        };
        let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.retained.move_specs = vec![None; 2].into();
        let geometry = |major| crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major,
            minor: major,
        };
        w.enable_partition(40.0, &[geometry(20.0), geometry(2.0)])
            .unwrap();
        let space = |x, y, runway| DeckSpace {
            prep: [x, y, DECK],
            angle: 0.0,
            runway,
        };
        let runway = |y| DeckRunway {
            start: [20.0, y, DECK],
            end: [40.0, y, DECK],
            landing_start: [-40.0, y, DECK],
            landing_end: [-10.0, y, DECK],
            taxi: vec![[-5.0, y, DECK]],
            creation: vec![[-20.0, 5.0, DECK], [-10.0, 5.0, DECK]],
            start_angle: 0.0,
        };
        let deck = DeckSpec {
            spaces: vec![
                space(10.0, 0.0, 0),
                space(10.0, 10.0, 1),
                space(0.0, 0.0, 0),
                space(0.0, 10.0, 1),
            ],
            runways: vec![runway(0.0), runway(10.0)],
            payload: "Raptor".into(),
            deck_offset: DECK,
            cleanup_frames: 16,
            human_follow_frames: 10,
            replacement_frames: 120,
            dock_animation_frames: 90,
            launch_wave_frames: 90,
            launch_ramp_frames: 20,
            lower_ramp_frames: 18,
            catapult_fire_frames: 22,
        };
        let production = Spec {
            exit: Exit::Parking(Box::new(ParkingSpec {
                heli_park: None,
                spaces: vec![],
                runways: vec![],
                approach_height: 50.0,
                park_in_hangars: false,
                heal_amount: 20.0,
                deck: Some(Box::new(deck)),
            })),
            doors: None,
            max_queue: 9,
            quantity: vec![],
            complete_frames: 0,
            create_point: [0.0; 3],
            natural_rally: [0.0; 3],
            upgrades: vec![],
            grant_stealth: 0,
        };
        w.production = Some(prod::System {
            parking: Default::default(),
            specs: vec![Some(production), None].into(),
            queues: [(1, Default::default())].into(),
            rally_surfaces: 0,
        });
        w
    }

    /// Source-derived defectAllParkedUnits: a captured airfield's occupant on the
    /// ground defects with it, while one above the terrain keeps its owner but loses
    /// its space and producer. A carrier's deck is above the terrain, so its parked
    /// aircraft are freed rather than captured (isAboveTerrain ignores the deck).
    #[test]
    fn capture_defects_grounded_aircraft_and_frees_the_others() {
        let mut w = world();
        w.parking_state(1).unwrap();
        let jets = occupants(&w);
        let grounded = jets[0];
        let index = w.index(grounded).unwrap();
        w.objects[index].as_mut().unwrap().position[2] = 0.0;
        w.capture_object(1, 1, 0);
        assert_eq!(w.object(1).unwrap().actor.player, 1);
        assert_eq!(w.object(grounded).unwrap().actor.player, 1);
        assert_eq!(occupants(&w), vec![grounded, 0, 0, 0]);
        for &jet in &jets[1..] {
            let o = w.object(jet).unwrap();
            assert_eq!((o.actor.player, o.producer), (2, 0), "{jet}");
        }
    }

    /// Source-derived FlightDeckBehavior::update: CatapultFireDelay after a front jet
    /// is launched (LaunchRampDelay after the ramp rises), each runway fires its
    /// catapult steam once, at the runway start. The frames start at 0, so the first
    /// update fires both catapults too.
    #[test]
    fn launch_fires_each_runway_catapult_once() {
        let mut w = world();
        w.parking_state(1).unwrap();
        w.guard_position_order(1, [70.0, 40.0, 0.0], 0, CommandSource::Player);
        let start = w.tick;
        let mut fired = vec![];
        for t in start..start + 60 {
            w.tick = t;
            w.notices.clear();
            w.update_deck(1);
            for n in &w.notices {
                if let Notice::DeckCatapult {
                    object,
                    runway,
                    position,
                    angle,
                } = n
                {
                    fired.push((t - start, *object, *runway, *position, *angle));
                }
            }
        }
        assert_eq!(
            fired,
            vec![
                (0, 1, 0, [120.0, 100.0, DECK], 0.0),
                (0, 1, 1, [120.0, 110.0, DECK], 0.0),
                (42, 1, 0, [120.0, 100.0, DECK], 0.0),
                (42, 1, 1, [120.0, 110.0, DECK], 0.0),
            ]
        );
    }

    fn occupants(w: &World) -> Vec<u32> {
        w.production.as_ref().unwrap().parking[&1]
            .spaces
            .iter()
            .map(|s| s.0)
            .collect()
    }

    /// Source-derived FlightDeckBehavior::buildInfo and calcPPInfo: the deck makes a
    /// PayloadTemplate aircraft on every space (runway 1 space 1, runway 2 space 1,
    /// ...), each marked DECK_HEIGHT_OFFSET so its ground is the carrier's
    /// LandingDeckHeightOffset higher. Only a front space may reserve its runway for
    /// takeoff; any space of a runway may reserve it for landing, which uses the
    /// separate landing strip from an approach point ApproachHeight above the deck.
    #[test]
    fn deck_builds_its_payload_and_serves_the_carrier_runways() {
        let mut w = world();
        w.parking_state(1).unwrap();
        let jets = occupants(&w);
        assert_eq!(jets.len(), 4);
        assert!(jets.iter().all(|&j| j != 0));
        let front = w.object(jets[0]).unwrap();
        assert_eq!(front.producer, 1);
        assert!(front.on_deck);
        assert_eq!(&front.position[..2], &[110.0, 100.0]);
        assert_eq!(w.deck_ground_offset(jets[0]), DECK);
        let behind = w.object(jets[3]).unwrap();
        assert_eq!(&behind.position[..2], &[100.0, 110.0]);

        let info = w.deck_pp_info(1, jets[2]).unwrap();
        assert_eq!(info.runway_prep, [100.0, 100.0, DECK]);
        assert_eq!(info.runway_start, [120.0, 100.0, DECK]);
        assert_eq!(info.runway_landing_start, [60.0, 100.0, DECK]);
        assert_eq!(info.runway_landing_end, [90.0, 100.0, DECK]);
        // The approach and exit lie 0.75 of the strips beyond their ends, at
        // ApproachHeight above the deck.
        assert_eq!(info.runway_approach, [37.5, 100.0, DECK + 50.0 + DECK]);
        assert_eq!(info.runway_exit, [155.0, 100.0, DECK + 50.0 + DECK]);

        assert!(w.deck_runway_available(1, jets[0], false));
        assert!(!w.deck_runway_available(1, jets[2], false));
        assert!(w.deck_reserve_runway(1, jets[0], false));
        assert!(!w.deck_reserve_runway(1, jets[0] + 100, false));
        assert!(w.deck_reserve_runway(1, jets[2], true));
        assert!(w.deck_runway_available(1, jets[1], false));
        assert_eq!(
            w.production.as_ref().unwrap().parking[&1].runways[0],
            (jets[0], jets[2], false)
        );
    }

    /// Source-derived calcBestParkingAssignment: a jet moves up into the first free
    /// space ahead on its own runway (swapping spaces), but not past a parked jet;
    /// another runway's free space is never taken.
    #[test]
    fn deck_promotes_a_jet_into_a_freed_space_ahead() {
        let mut w = world();
        w.parking_state(1).unwrap();
        let jets = occupants(&w);
        // Runway 2's back jet is blocked by its parked front jet.
        assert_eq!(w.deck_best(1, jets[3]), Some(([100.0, 110.0, DECK], None)));
        // Runway 1's front jet leaves its space.
        w.deck_parking(1).spaces[0].0 = 0;
        assert_eq!(
            w.deck_best(1, jets[2]),
            Some(([110.0, 100.0, DECK], Some((2, 0))))
        );
        assert_eq!(w.deck_promote(1, jets[2]), Some([110.0, 100.0, DECK]));
        assert_eq!(occupants(&w), vec![jets[2], jets[1], 0, jets[3]]);
        assert_eq!(w.deck_best(1, jets[3]), Some(([100.0, 110.0, DECK], None)));
    }

    /// Source-derived FlightDeckBehavior::aiDoCommand: a player's attack, guard,
    /// attack-move or stop becomes the carrier's designated order for its aircraft
    /// and never changes the carrier's own state; its own AI's commands do nothing.
    #[test]
    fn carrier_commands_designate_its_aircraft_order() {
        let mut w = world();
        w.parking_state(1).unwrap();
        let order = |w: &mut World| w.deck_state(1).order;
        w.attack_position_order(
            1,
            [60.0, 30.0, 0.0],
            CommandSource::Player,
            ai::NO_MAX_SHOTS_LIMIT,
        );
        assert_eq!(order(&mut w), DeckOrder::AttackPosition([60.0, 30.0, 0.0]));
        assert!(w.object(1).unwrap().ai.as_ref().unwrap().is_idle());
        w.command(
            1,
            CommandSource::Player,
            |ai, view, rng, effects, _, ctx| {
                ai.idle(
                    view,
                    1,
                    rng,
                    effects,
                    ctx,
                    false,
                    false,
                    CommandSource::Player,
                )
            },
        );
        assert_eq!(order(&mut w), DeckOrder::Idle);
        w.guard_position_order(1, [70.0, 40.0, 0.0], 0, CommandSource::Player);
        assert_eq!(order(&mut w), DeckOrder::Guard([70.0, 40.0, 0.0]));
        // The carrier's own AI commands are ignored.
        w.attack_position_order(
            1,
            [60.0, 30.0, 0.0],
            CommandSource::Ai,
            ai::NO_MAX_SHOTS_LIMIT,
        );
        assert_eq!(order(&mut w), DeckOrder::Guard([70.0, 40.0, 0.0]));
        assert!(w.object(1).unwrap().ai.as_ref().unwrap().is_idle());
    }
}
