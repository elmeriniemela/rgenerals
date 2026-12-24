//! `AnimationSteeringUpdate`: the Combat Cycle's turn lean. Each frame, once the
//! last transition's MinTransitionTime has passed, it reads PhysicsBehavior's
//! `getTurning` and moves between straight, CENTER_TO_LEFT/RIGHT and
//! LEFT/RIGHT_TO_CENTER, from AnimationSteeringUpdate.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

/// `m_currentTurnAnim` (the one turn condition set on the drawable) and
/// `m_nextTransitionFrame`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steering {
    pub anim: Option<Turn>,
    next: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turn {
    CenterToLeft,
    CenterToRight,
    LeftToCenter,
    RightToCenter,
}
impl Turn {
    pub fn flag(self) -> &'static str {
        match self {
            Self::CenterToLeft => "CENTER_TO_LEFT",
            Self::CenterToRight => "CENTER_TO_RIGHT",
            Self::LeftToCenter => "LEFT_TO_CENTER",
            Self::RightToCenter => "RIGHT_TO_CENTER",
        }
    }
}
impl Steering {
    pub fn is_straight(&self) -> bool {
        *self == Self::default()
    }
    /// `AnimationSteeringUpdate::update` with this frame's turning (-1 negative,
    /// 0 none, +1 positive).
    pub fn step(&mut self, now: u32, turning: i32, transition: u32) {
        if now < self.next {
            return;
        }
        let next = match (self.anim, turning) {
            (None, -1) => Some(Turn::CenterToRight),
            (None, 1) => Some(Turn::CenterToLeft),
            (Some(Turn::CenterToRight), t) if t != -1 => Some(Turn::RightToCenter),
            (Some(Turn::CenterToLeft), t) if t != 1 => Some(Turn::LeftToCenter),
            (Some(Turn::LeftToCenter | Turn::RightToCenter), 0) => {
                self.anim = None;
                self.next = now;
                return;
            }
            _ => return,
        };
        self.anim = next;
        self.next = now + transition;
    }
}
impl World {
    pub(super) fn update_steering(&mut self, index: usize, transition: u32) -> u32 {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let turning = self.locomotors.get(&id).map_or(0, |l| l.snapshot().turning);
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        o.steering.step(now, turning, transition);
        SLEEP_NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Source-derived AnimationSteeringUpdate: a right turn (TURN_NEGATIVE) sets
    /// CENTER_TO_RIGHT, holds it for MinTransitionTime, recenters through
    /// RIGHT_TO_CENTER once the turn ends and clears it when going straight; turning
    /// again while recentering waits for straight first.
    #[test]
    fn steering_leans_into_turns_and_recenters() {
        let mut s = Steering::default();
        s.step(0, -1, 10);
        assert_eq!(s.anim, Some(Turn::CenterToRight));
        s.step(5, 0, 10);
        assert_eq!(s.anim, Some(Turn::CenterToRight), "held for the transition");
        s.step(10, 0, 10);
        assert_eq!(s.anim, Some(Turn::RightToCenter));
        s.step(20, 1, 10);
        assert_eq!(s.anim, Some(Turn::RightToCenter), "still recentering");
        s.step(21, 0, 10);
        assert_eq!(s.anim, None);
        s.step(21, 1, 10);
        assert_eq!(s.anim.map(Turn::flag), Some("CENTER_TO_LEFT"));
        s.step(31, 1, 10);
        assert_eq!(s.anim, Some(Turn::CenterToLeft), "keeps leaning");
    }
}
