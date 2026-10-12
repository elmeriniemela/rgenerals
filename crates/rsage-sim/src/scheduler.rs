//! Zero Hour's resident sleepy-update heap, translated from GameLogic.cpp and
//! UpdateModule.h/.cpp. Equal priorities deliberately have no stable tie breaker.
//! See docs/LICENSE.md, docs/NOTICE.md and docs/SCHEDULER.md.
use serde::{Deserialize, Serialize};

pub const SLEEP_NONE: u32 = 1;
pub const SLEEP_FOREVER: u32 = 0x3fff_ffff;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum Phase {
    Initial = 0,
    Physics = 1,
    Normal = 2,
    Final = 3,
}

/// Stable slot identity; unlike a heap index it survives rebalancing/removal.
pub type Handle = usize;

#[derive(Debug, Clone, Serialize)]
pub struct Module {
    priority: u32,
    phase: Phase,
    index: Option<usize>,
}
impl Module {
    pub fn priority(&self) -> u32 {
        self.priority
    }
    pub fn next_frame(&self) -> u32 {
        self.priority >> 2
    }
    pub fn index(&self) -> Option<usize> {
        self.index
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    fn set_frame(&mut self, frame: u32) {
        self.priority = (frame.min(SLEEP_FOREVER) << 2) | self.phase as u32;
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Scheduler {
    modules: Vec<Module>,
    heap: Vec<Handle>,
    current: Option<Handle>,
}
impl Scheduler {
    /// Mirrors the module constructor: packed priority is zero, even for Normal.
    pub fn create(&mut self, phase: Phase) -> Handle {
        let id = self.modules.len();
        self.modules.push(Module {
            priority: 0,
            phase,
            index: None,
        });
        id
    }
    pub fn modules(&self) -> &[Module] {
        &self.modules
    }
    pub fn heap(&self) -> &[Handle] {
        &self.heap
    }
    pub fn current(&self) -> Option<Handle> {
        self.current
    }
    /// Registration order is supplied by object creation, not sorted by handle.
    /// This implements the original build without ALLOW_NONSLEEPY_UPDATES.
    pub fn register(&mut self, id: Handle, now: u32) {
        // GameLogic::registerObject may run inside an update (a factory producing a
        // unit): the module is pushed and sifted up like any other, and the running
        // update's finish still rebalances the root.
        assert!(self.modules[id].index.is_none());
        let now = now.max(1);
        if self.modules[id].next_frame() == 0 {
            self.modules[id].set_frame(now);
        }
        assert!(self.modules[id].next_frame() >= now);
        let index = self.heap.len();
        self.heap.push(id);
        self.modules[id].index = Some(index);
        self.parent(index);
    }
    pub fn remove(&mut self, id: Handle) {
        assert!(self.current.is_none(), "removal inside update unsupported");
        let index = self.modules[id].index.expect("module is not registered");
        self.modules[id].index = None;
        let last = self.heap.pop().unwrap();
        if index < self.heap.len() {
            self.heap[index] = last;
            self.modules[last].index = Some(index);
            self.rebalance(index);
        }
    }
    pub fn pop(&mut self) -> Option<Handle> {
        let id = *self.heap.first()?;
        self.remove(id);
        Some(id)
    }
    /// Wake delay getter returns one for both already-due and overdue modules.
    pub fn wake_delay(&self, id: Handle, now: u32) -> u32 {
        self.modules[id].next_frame().saturating_sub(now).max(1)
    }
    pub fn set_wake_delay(&mut self, id: Handle, now: u32, delay: u32) {
        self.awaken(id, now, now.wrapping_add(delay));
    }
    pub fn wake_ai(&mut self, id: Handle, now: u32) {
        if self.wake_delay(id, now) > SLEEP_NONE && self.current != Some(id) {
            self.set_wake_delay(id, now, SLEEP_NONE);
        }
    }
    /// friend_awakenUpdateModule; an unregistered module models object setup.
    /// Invalid handles/past requests violate the source's debug preconditions.
    pub fn awaken(&mut self, id: Handle, now: u32, when: u32) {
        assert!(when >= now, "wake frame is in the past");
        if self.current == Some(id)
            || when == self.modules[id].next_frame()
            || (now > 0 && self.modules[id].next_frame() == now && when == now.wrapping_add(1))
        {
            return;
        }
        self.modules[id].set_frame(when);
        if let Some(index) = self.modules[id].index {
            self.rebalance(index);
        }
    }
    /// setWakeFrame from a module constructor (friend_awakenUpdateModule while the
    /// object is not yet listed). `phase` is the getUpdatePhase() override that is
    /// virtual-dispatched inside that constructor, which can differ from the final
    /// class's phase; the packed value keeps it until the next wake/update.
    pub fn construct_wake(&mut self, id: Handle, now: u32, delay: u32, phase: Phase) {
        assert!(
            self.modules[id].index.is_none(),
            "constructor wake after registration"
        );
        let when = now.wrapping_add(delay);
        let current = self.modules[id].next_frame();
        if when == current || (now > 0 && current == now && when == now.wrapping_add(1)) {
            return;
        }
        self.modules[id].priority = (when.min(SLEEP_FOREVER) << 2) | phase as u32;
    }
    /// The due module stays in the heap while its caller performs the update.
    pub fn begin_due(&mut self, now: u32) -> Option<Handle> {
        assert!(self.current.is_none());
        let id = *self.heap.first()?;
        if self.modules[id].next_frame() > now {
            return None;
        }
        self.current = Some(id);
        Some(id)
    }
    /// Mirrors GameLogic::UPDATE's release fallback for nonpositive sleep lengths and
    /// its root rebalance. Callers must not remove modules in an update.
    pub fn finish_update(&mut self, now: u32, sleep: i32) {
        let id = self.current.take().expect("no update in progress");
        self.modules[id].set_frame(now.wrapping_add(sleep.max(SLEEP_NONE as i32) as u32));
        self.rebalance(0);
    }
    pub fn remake(&mut self) {
        assert!(self.current.is_none());
        // The original assumes a nonempty heap here; empty is a safe no-op.
        if self.heap.is_empty() {
            return;
        }
        for index in (0..=self.heap.len() / 2).rev() {
            self.child(index);
        }
    }
    fn lower(&self, a: usize, b: usize) -> bool {
        self.modules[self.heap[a]].priority > self.modules[self.heap[b]].priority
    }
    fn swap(&mut self, a: usize, b: usize) {
        self.heap.swap(a, b);
        self.modules[self.heap[a]].index = Some(a);
        self.modules[self.heap[b]].index = Some(b);
    }
    fn parent(&mut self, mut index: usize) -> usize {
        while index > 0 {
            let parent = (index - 1) / 2;
            if !self.lower(parent, index) {
                break;
            }
            self.swap(parent, index);
            index = parent;
        }
        index
    }
    fn child(&mut self, mut index: usize) {
        let mut child = index * 2 + 1;
        while child < self.heap.len() {
            if child + 1 < self.heap.len() && self.lower(child, child + 1) {
                child += 1;
            }
            if !self.lower(index, child) {
                break;
            }
            self.swap(index, child);
            index = child;
            child = index * 2 + 1;
        }
    }
    fn rebalance(&mut self, index: usize) {
        let index = self.parent(index);
        self.child(index);
    }
}
