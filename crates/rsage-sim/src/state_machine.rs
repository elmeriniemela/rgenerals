//! StateMachine.cpp transition/update subset with externally bound state callbacks.
//! EA copyright; see docs/LICENSE.md and docs/NOTICE.md. No goals, locks or reentrant callbacks yet.
use serde::Serialize;
use std::sync::Arc;

pub const CONTINUE: i32 = 0;
pub const SUCCESS: i32 = -1;
pub const FAILURE: i32 = -2;
pub const DONE: u32 = 999998;
pub const INVALID: u32 = 999999;
pub const EXIT_SUCCESS: u32 = 9998;
pub const EXIT_FAILURE: u32 = 9999;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Transition {
    pub condition: u32,
    pub destination: u32,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Definition {
    pub id: u32,
    pub success: u32,
    pub failure: u32,
    pub transitions: Vec<Transition>,
}
/// Callbacks may mutate their owned bindings, but cannot reenter this machine.
/// Positive return codes mean sleep frames, matching StateReturnType.
pub trait Bindings {
    fn enter(&mut self, state: u32) -> i32;
    fn update(&mut self, state: u32) -> i32;
    fn exit(&mut self, state: u32);
    fn condition(&mut self, state: u32, condition: u32) -> bool;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub current: Option<u32>,
    pub sleep_till: u32,
    pub initialized: bool,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Machine {
    definitions: Arc<[Definition]>,
    state: Snapshot,
}
impl Machine {
    /// The state definitions (to extend a machine before it starts).
    pub fn definitions(&self) -> &[Definition] {
        &self.definitions
    }
    pub fn new(definitions: Vec<Definition>) -> Result<Self, String> {
        if definitions.is_empty() {
            return Err("state machine requires a default state".into());
        }
        for (i, d) in definitions.iter().enumerate() {
            if matches!(d.id, DONE | INVALID | EXIT_SUCCESS | EXIT_FAILURE)
                || definitions[..i].iter().any(|p| p.id == d.id)
            {
                return Err("duplicate/reserved state ID".into());
            }
            for id in [d.success, d.failure]
                .into_iter()
                .chain(d.transitions.iter().map(|t| t.destination))
            {
                if !matches!(id, INVALID | EXIT_SUCCESS | EXIT_FAILURE)
                    && !definitions.iter().any(|d| d.id == id)
                {
                    return Err("undefined transition destination".into());
                }
            }
        }
        Ok(Self {
            definitions: definitions.into(),
            state: Snapshot {
                current: None,
                sleep_till: 0,
                initialized: false,
            },
        })
    }
    /// Reset runtime state while retaining the validated immutable graph.
    pub fn reset(&mut self) {
        self.state = Snapshot {
            current: None,
            sleep_till: 0,
            initialized: false,
        };
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state
    }
    pub fn initialize(&mut self, now: u32, bindings: &mut impl Bindings) -> i32 {
        if self.state.initialized {
            return FAILURE;
        }
        self.state.initialized = true;
        self.set_inner(self.definitions[0].id, now, bindings, 0, 0)
    }
    pub fn set(&mut self, id: u32, now: u32, bindings: &mut impl Bindings) -> Result<i32, String> {
        if !matches!(id, INVALID | DONE) && !self.definitions.iter().any(|d| d.id == id) {
            return Err("undefined state".into());
        }
        Ok(self.set_inner(id, now, bindings, 0, 0))
    }
    /// StateMachine::clear: exit the current state (EXIT_RESET) and leave no state.
    /// Locks are not modeled. Goal storage belongs to the owner (internalClear).
    pub fn clear(&mut self, bindings: &mut impl Bindings) {
        if let Some(old) = self.state.current.take() {
            bindings.exit(old);
        }
    }
    /// StateMachine::halt: drop the current state without running its onExit.
    pub fn halt(&mut self) {
        self.state.current = None;
    }
    pub fn update(&mut self, now: u32, bindings: &mut impl Bindings) -> i32 {
        let Some(id) = self.state.current else {
            return FAILURE;
        };
        if self.state.sleep_till != 0 && now < self.state.sleep_till {
            return self.check((self.state.sleep_till - now) as i32, now, bindings, 0, 0);
        }
        self.state.sleep_till = 0;
        let status = bindings.update(id);
        self.finish_callback(status, now, bindings, 0, 0)
    }
    fn set_inner(
        &mut self,
        id: u32,
        now: u32,
        b: &mut impl Bindings,
        regular: u32,
        sleeping: u32,
    ) -> i32 {
        self.state.sleep_till = 0;
        if let Some(old) = self.state.current {
            b.exit(old);
        }
        self.state.current = if id == DONE {
            None
        } else if id == INVALID {
            Some(self.definitions[0].id)
        } else {
            Some(id)
        };
        if let Some(id) = self.state.current {
            let result = b.enter(id);
            self.finish_callback(result, now, b, regular, sleeping)
        } else {
            CONTINUE
        }
    }
    fn finish_callback(
        &mut self,
        result: i32,
        now: u32,
        b: &mut impl Bindings,
        regular: u32,
        sleeping: u32,
    ) -> i32 {
        if result > 0 {
            self.state.sleep_till = now.wrapping_add(result as u32);
        }
        self.check(result, now, b, regular, sleeping)
    }
    fn check(
        &mut self,
        status: i32,
        now: u32,
        b: &mut impl Bindings,
        regular: u32,
        sleeping: u32,
    ) -> i32 {
        // The original has independent static recursion guards for ordinary and
        // sleeping transition checks. Bindings here cannot reenter another check.
        let (regular, sleeping) = if status > 0 {
            (regular, sleeping + 1)
        } else {
            (regular + 1, sleeping)
        };
        if regular >= 20 || sleeping >= 20 {
            return FAILURE;
        }
        let Some(id) = self.state.current else {
            return FAILURE;
        };
        let d = self.definitions.iter().find(|d| d.id == id).unwrap();
        if status == SUCCESS || status == FAILURE {
            let to = if status == SUCCESS {
                d.success
            } else {
                d.failure
            };
            if to == EXIT_SUCCESS || to == EXIT_FAILURE {
                self.set_inner(DONE, now, b, regular, sleeping);
                return if to == EXIT_SUCCESS { SUCCESS } else { FAILURE };
            }
            return self.set_inner(to, now, b, regular, sleeping);
        }
        if status == CONTINUE || status > 0 {
            // Index iteration permits callbacks to update their external bindings
            // without allocating/copying the transition list on each tick.
            for i in 0..d.transitions.len() {
                let condition = d.transitions[i].condition;
                let to = d.transitions[i].destination;
                if !b.condition(id, condition) {
                    continue;
                }
                // Preserve original conditional-exit quirk: do not set DONE or
                // invoke onExit for an EXIT_MACHINE_* condition.
                if to == EXIT_SUCCESS {
                    return SUCCESS;
                }
                if to == EXIT_FAILURE {
                    return FAILURE;
                }
                return self.set_inner(to, now, b, regular, sleeping);
            }
        }
        if status > 0 { status } else { CONTINUE }
    }
}
