//! `MissileLauncherBuildingUpdate`: a superweapon's door opens DoorOpenTime before its
//! power is ready, stays open, and after a launch waits DoorWaitOpenTime and closes
//! (China's Nuke Silo). See docs/AIRCRAFT.md#missile-launcher-doors.
use super::*;

/// `MissileLauncherBuildingUpdateModuleData`'s timing (frames) and power.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherData {
    pub power: String,
    pub open: u32,
    pub wait_open: u32,
    pub closing: u32,
    /// DoorClosedFX, DoorOpeningFX, DoorOpenFX, DoorWaitingToCloseFX and
    /// DoorClosingFX, in `Door` order.
    #[serde(default)]
    pub fx: [Option<String>; 5],
    /// DoorOpenIdleAudio, played while the door is open.
    #[serde(default)]
    pub idle_audio: Option<String>,
}

/// `DoorStateType`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Door {
    #[default]
    Closed,
    Opening,
    Open,
    WaitingToClose,
    Closing,
}

/// `m_doorState`, `m_timeoutState` and `m_timeoutFrame`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Launcher {
    pub door: Door,
    timeout_state: Door,
    timeout_frame: u32,
    /// The state's `setAnimationLoopDuration` (`m_timeoutFrame - now`), when timed.
    #[serde(default)]
    loop_frames: u32,
}

impl Door {
    /// The DOOR_1 model condition the state sets.
    pub fn flag(self) -> Option<&'static str> {
        match self {
            Door::Closed => None,
            Door::Opening => Some("DOOR_1_OPENING"),
            Door::Open => Some("DOOR_1_WAITING_OPEN"),
            Door::WaitingToClose => Some("DOOR_1_WAITING_TO_CLOSE"),
            Door::Closing => Some("DOOR_1_CLOSING"),
        }
    }
}

impl World {
    fn launcher_data(&self, index: usize) -> Option<LauncherData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::MissileLauncher { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    /// `switchToState`: the state's timeout, its FXList at the silo (`doFXPos`) and
    /// the drawable's loop duration over the time to the timeout. The open idle
    /// sound plays while the door is open (`launcher_idle_audio`).
    fn switch_door(&mut self, index: usize, data: &LauncherData, to: Door) {
        let now = self.tick;
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let launcher = self.objects[index].as_ref().unwrap().launcher;
        if launcher.door == to {
            return;
        }
        let ready = self
            .special_power_ready_frame(id, &data.power)
            .unwrap_or(now);
        let (timeout_frame, timeout_state) = match to {
            Door::Closed => (0, Door::Closed),
            Door::Opening => (ready.wrapping_sub(1), Door::Open),
            Door::Open => (0, Door::Open),
            Door::WaitingToClose => (now + data.wait_open, Door::Closing),
            Door::Closing => {
                let delta = ready as i64 - now as i64;
                let mut frame = (now + data.closing) as i64;
                if frame > now as i64 + delta / 2 {
                    frame = now as i64 + delta / 2;
                }
                (frame.max(0) as u32, Door::Closed)
            }
        };
        self.objects[index].as_mut().unwrap().launcher = Launcher {
            door: to,
            timeout_state,
            timeout_frame,
            loop_frames: if timeout_frame > 0 {
                timeout_frame.wrapping_sub(now)
            } else {
                0
            },
        };
        if let Some(fx) = &data.fx[to as usize] {
            self.death_fx(id, fx, false);
        }
    }
    /// `MissileLauncherBuildingUpdate::update`.
    pub(super) fn update_missile_launcher(&mut self, index: usize, data: &LauncherData) -> u32 {
        let now = self.tick;
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        let (Some(ready_frame), Some((ready, _))) = (
            self.special_power_ready_frame(id, &data.power),
            self.special_power_status(id, &data.power),
        ) else {
            return SLEEP_NONE;
        };
        let start_opening = ready_frame.saturating_sub(data.open);
        let l = self.objects[index].as_ref().unwrap().launcher;
        if l.timeout_frame != 0 && now > l.timeout_frame {
            self.switch_door(index, data, l.timeout_state);
        }
        let door = self.objects[index].as_ref().unwrap().launcher.door;
        if door != Door::Open && ready {
            self.switch_door(index, data, Door::Open);
        } else if door == Door::Closed && now >= start_opening {
            self.switch_door(index, data, Door::Opening);
        }
        SLEEP_NONE
    }
    /// `initiateIntentToDoSpecialPower`: firing its power starts the door closing.
    pub(super) fn missile_launcher_fired(&mut self, id: u32, power: &str) {
        let Some(index) = self.index(id) else { return };
        if let Some(data) = self.launcher_data(index).filter(|d| d.power == power) {
            self.switch_door(index, &data, Door::WaitingToClose);
        }
    }
    /// The door state and its animation loop duration in frames (0: untimed).
    pub fn launcher_animation(&self, id: u32) -> Option<(Door, u32)> {
        let door = self.launcher_door(id)?;
        Some((door, self.object(id)?.launcher.loop_frames))
    }
    /// DoorOpenIdleAudio while the door is open (DOOR_OPEN starts it, every other
    /// state removes it).
    pub fn launcher_idle_audio(&self, id: u32) -> Option<String> {
        let index = self.index(id)?;
        if self.objects[index].as_ref()?.launcher.door != Door::Open {
            return None;
        }
        self.launcher_data(index)?.idle_audio
    }
    /// The launcher's door state, for its drawing and tests.
    pub fn launcher_door(&self, id: u32) -> Option<Door> {
        let o = self.object(id)?;
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::MissileLauncher { .. }))
            .then_some(o.launcher.door)
    }
}
