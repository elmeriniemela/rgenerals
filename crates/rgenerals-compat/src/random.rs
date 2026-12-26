//! Literal translation of Common/RandomValue.cpp, including the ADC macro's
//! aliased SUM/A comparison. Do not replace it with a conventional carry chain.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::checksum::Crc;
use serde::{Deserialize, Serialize};

const INITIAL: [u32; 6] = [
    0xf22d0e56, 0x883126e9, 0xc624dd2f, 0x0702c49c, 0x9e353f7d, 0x6fdf3b64,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Random {
    pub base_seed: u32,
    state: [u32; 6],
}
impl Random {
    pub fn new(seed: u32) -> Self {
        Self {
            base_seed: seed,
            state: INITIAL.map(|v| v.wrapping_add(seed)),
        }
    }
    pub fn from_state(base_seed: u32, state: [u32; 6]) -> Self {
        Self { base_seed, state }
    }
    pub fn state(&self) -> [u32; 6] {
        self.state
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut ax = self.state[5].wrapping_add(self.state[4]);
        let mut carry = u32::from(ax < self.state[5] || ax < self.state[4]);
        self.state[4] = ax;
        for i in (0..4).rev() {
            ax = ax.wrapping_add(self.state[i]).wrapping_add(carry);
            // ADC(ax, ax, seed[i], c) expands to (ax < ax || ax < seed[i]).
            carry = u32::from(ax < self.state[i]);
            self.state[i] = ax;
        }
        for i in (0..6).rev() {
            self.state[i] = self.state[i].wrapping_add(1);
            if self.state[i] != 0 {
                break;
            }
            if i == 0 {
                ax = ax.wrapping_add(1);
            }
        }
        ax
    }
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        let delta = hi.wrapping_sub(lo).wrapping_add(1) as u32;
        if delta == 0 {
            return hi;
        }
        (self.next_u32() % delta).wrapping_add(lo as u32) as i32
    }
    /// Verified against a source-derived x87/24-bit oracle for finite game ranges;
    /// not a claim that all x87 extended-exponent arithmetic matches native f32.
    pub fn real(&mut self, lo: f32, hi: f32) -> f32 {
        let delta = hi - lo;
        if delta <= 0.0 {
            return hi;
        }
        let scaled = self.next_u32() as f32 * (1.0 / 4294967296.0);
        (scaled * delta) + lo
    }
    pub fn state_crc(&self) -> u32 {
        let mut crc = Crc::default();
        for word in self.state {
            crc.update(&word.to_le_bytes());
        }
        crc.value()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RandomStreams {
    pub logic: Random,
    pub client: Random,
    pub audio: Random,
}
impl RandomStreams {
    pub fn new(seed: u32) -> Self {
        Self {
            logic: Random::new(seed),
            client: Random::new(seed),
            audio: Random::new(seed),
        }
    }
}
