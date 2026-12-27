//! The output device as MilesAudioManager uses it (presentation only): each 2-D or
//! 3-D sample handle and each stream is a voice playing a queue of clips at a
//! pitch-shifted rate with a left and right volume, mixed into one stereo stream at
//! AudioSettings OutputRate. The manager (`audio`) owns every decision; a voice only
//! reports how many clips it has left, standing in for the end-of-sample callbacks.
use rodio::Source;
use std::collections::VecDeque;
use std::io::Cursor;
use std::num::NonZero;
use std::sync::{Arc, Mutex, MutexGuard};

/// AudioSettings OutputRate (44100) and OutputChannels (2).
pub const RATE: u32 = 44_100;
/// Frames mixed per device request.
const BLOCK: usize = 512;

/// A decoded sound file.
pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}
impl Pcm {
    pub fn decode(bytes: Arc<[u8]>) -> Option<Pcm> {
        let decoder = rodio::Decoder::new(Cursor::new(bytes)).ok()?;
        let (rate, channels) = (decoder.sample_rate().get(), decoder.channels().get());
        Some(Pcm {
            rate,
            channels,
            samples: decoder.collect(),
        })
    }
}

/// What a voice plays: a decoded sample, or a stream decoded as it plays.
pub enum Clip {
    Pcm(Arc<Pcm>),
    Stream(Box<dyn Source + Send>),
}
impl Clip {
    pub fn stream(bytes: Arc<[u8]>) -> Option<Clip> {
        let decoder = rodio::Decoder::new(Cursor::new(bytes)).ok()?;
        Some(Clip::Stream(Box::new(decoder)))
    }
}
struct Reader {
    clip: Clip,
    at: usize,
}
impl Reader {
    fn rate(&self) -> u32 {
        match &self.clip {
            Clip::Pcm(p) => p.rate,
            Clip::Stream(s) => s.sample_rate().get(),
        }
    }
    /// The next frame, as stereo.
    fn frame(&mut self) -> Option<[f32; 2]> {
        match &mut self.clip {
            Clip::Pcm(p) => {
                let n = usize::from(p.channels.max(1));
                let f = p.samples.get(self.at..self.at + n)?;
                self.at += n;
                Some([f[0], f[n.min(2) - 1]])
            }
            Clip::Stream(s) => {
                let n = usize::from(s.channels().get());
                let left = s.next()?;
                let right = if n > 1 { s.next()? } else { left };
                for _ in 2..n {
                    s.next();
                }
                Some([left, right])
            }
        }
    }
}

struct Voice {
    id: u64,
    reader: Option<Reader>,
    queue: VecDeque<Clip>,
    /// The frames around the play position, and the position between them.
    frames: Option<([f32; 2], [f32; 2])>,
    fraction: f64,
    pitch: f32,
    gain: [f32; 2],
    ended: bool,
    low_pass: Option<(f32, [f32; 2])>,
    /// AIL_stop_sample: held at its position until resumed.
    paused: bool,
}
impl Voice {
    /// The next source frame, moving on to the queued clips.
    fn advance(&mut self) -> Option<[f32; 2]> {
        loop {
            if let Some(f) = self.reader.as_mut().and_then(Reader::frame) {
                return Some(f);
            }
            let clip = self.queue.pop_front()?;
            self.reader = Some(Reader { clip, at: 0 });
        }
    }
    fn mix(&mut self, out: &mut [f32]) {
        if self.ended || self.paused {
            return;
        }
        for o in out.as_chunks_mut::<2>().0 {
            let (a, b) = match self.frames {
                Some(f) => f,
                None => {
                    let Some(a) = self.advance() else {
                        self.ended = true;
                        return;
                    };
                    let b = self.advance().unwrap_or([0.0; 2]);
                    self.frames = Some((a, b));
                    (a, b)
                }
            };
            let t = self.fraction as f32;
            let mut frame = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
            if let Some((alpha, state)) = &mut self.low_pass {
                for i in 0..2 {
                    state[i] += *alpha * (frame[i] - state[i]);
                }
                frame = *state;
            }
            for i in 0..2 {
                o[i] += frame[i] * self.gain[i];
            }
            let rate = self.reader.as_ref().map_or(RATE, Reader::rate);
            self.fraction += f64::from(rate) * f64::from(self.pitch) / f64::from(RATE);
            while self.fraction >= 1.0 {
                self.fraction -= 1.0;
                match self.advance() {
                    Some(next) => self.frames = Some((b, next)),
                    None => {
                        self.ended = true;
                        self.reader = None;
                        return;
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct State {
    voices: Vec<Voice>,
    next: u64,
}

/// The device with its voices; without an output device it mixes only on request.
pub struct Mixer {
    state: Arc<Mutex<State>>,
    _sink: Option<rodio::MixerDeviceSink>,
}
impl Mixer {
    /// The default output device (MilesAudioManager::openDevice), else a silent mixer.
    pub fn open() -> Mixer {
        let state = Arc::new(Mutex::new(State::default()));
        let sink = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                sink.mixer().add(Output {
                    state: state.clone(),
                    buffer: vec![],
                    at: 0,
                });
                Some(sink)
            }
            Err(error) => {
                crate::report!("audio disabled: {error}");
                None
            }
        };
        Mixer { state, _sink: sink }
    }
    pub fn headless() -> Mixer {
        Mixer {
            state: Default::default(),
            _sink: None,
        }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Start a voice on its first clip.
    pub fn start(&self, clip: Clip, gain: [f32; 2], pitch: f32) -> u64 {
        let mut s = self.lock();
        s.next += 1;
        let id = s.next;
        s.voices.push(Voice {
            id,
            reader: None,
            queue: VecDeque::from([clip]),
            frames: None,
            fraction: 0.0,
            pitch,
            gain,
            ended: false,
            low_pass: None,
            paused: false,
        });
        id
    }
    fn with<T>(&self, id: u64, f: impl FnOnce(&mut Voice) -> T) -> Option<T> {
        let mut s = self.lock();
        s.voices.iter_mut().find(|v| v.id == id).map(f)
    }
    /// Queue a clip behind the voice's current one.
    pub fn append(&self, id: u64, clip: Clip) {
        self.with(id, |v| v.queue.push_back(clip));
    }
    /// Drop the queued clips; the current one plays out.
    pub fn clear_queue(&self, id: u64) {
        self.with(id, |v| v.queue.clear());
    }
    /// Software stand-in for Miles' occlusion filter: cutoff as a fraction of
    /// Nyquist, with independent stereo history kept across queued loop portions.
    pub fn set_low_pass(&self, id: u64, cutoff: f32) {
        let alpha = 1.0 - (-std::f32::consts::PI * cutoff.clamp(0.0, 1.0)).exp();
        self.with(id, |v| v.low_pass = Some((alpha, [0.0; 2])));
    }
    /// AIL_stop_sample and AIL_resume_sample.
    pub fn set_paused(&self, id: u64, paused: bool) {
        self.with(id, |v| v.paused = paused);
    }
    pub fn set_gain(&self, id: u64, gain: [f32; 2]) {
        self.with(id, |v| v.gain = gain);
    }
    /// Release the voice at once.
    pub fn stop(&self, id: u64) {
        self.lock().voices.retain(|v| v.id != id);
    }
    /// The clips still queued behind the current one; `None` once the voice ended.
    pub fn pending(&self, id: u64) -> Option<usize> {
        self.with(id, |v| (!v.ended).then_some(v.queue.len()))
            .flatten()
    }
    /// Mix interleaved stereo frames (a test's pull).
    #[cfg(test)]
    pub fn render(&self, out: &mut [f32]) {
        out.fill(0.0);
        let mut s = self.lock();
        for v in &mut s.voices {
            v.mix(out);
        }
    }
}

/// The device's stream: blocks of the mixed voices.
struct Output {
    state: Arc<Mutex<State>>,
    buffer: Vec<f32>,
    at: usize,
}
impl Iterator for Output {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at >= self.buffer.len() {
            self.buffer.resize(BLOCK * 2, 0.0);
            self.buffer.fill(0.0);
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            for v in &mut s.voices {
                v.mix(&mut self.buffer);
            }
            drop(s);
            for x in &mut self.buffer {
                *x = x.clamp(-1.0, 1.0);
            }
            self.at = 0;
        }
        self.at += 1;
        Some(self.buffer[self.at - 1])
    }
}
impl Source for Output {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic DSP evidence: muffling reduces high-frequency energy, preserves
    /// stereo separation, and carries its history across queued portions.
    #[test]
    fn low_pass_muffles_queued_stereo_samples() {
        let clip = || {
            Clip::Pcm(Arc::new(Pcm {
                rate: RATE,
                channels: 2,
                samples: (0..200)
                    .flat_map(|i| [if i % 2 == 0 { 0.5 } else { -0.5 }, 0.0])
                    .collect(),
            }))
        };
        let mixer = Mixer::headless();
        let id = mixer.start(clip(), [1.0; 2], 1.0);
        mixer.append(id, clip());
        mixer.set_low_pass(id, 0.1);
        let mut out = vec![0.0; 700];
        mixer.render(&mut out);
        assert!(out.as_chunks::<2>().0.iter().all(|f| f[1] == 0.0));
        let amplitude = out
            .as_chunks::<2>()
            .0
            .iter()
            .skip(100)
            .map(|f| f[0].abs())
            .fold(0.0, f32::max);
        assert!(amplitude > 0.01 && amplitude < 0.1, "{amplitude}");
        assert!(
            (out[398] - out[402]).abs() < 1e-5,
            "no filter reset between clips"
        );
    }

    fn tone(frames: usize, rate: u32) -> Clip {
        Clip::Pcm(Arc::new(Pcm {
            rate,
            channels: 1,
            samples: vec![0.5; frames],
        }))
    }

    /// Synthetic: queued clips play back to back with the voice's gains, a doubled
    /// pitch plays a clip in half the frames, and an ended voice reports `None`.
    #[test]
    fn voices_chain_clips_and_end() {
        let mixer = Mixer::headless();
        let id = mixer.start(tone(100, RATE), [1.0, 0.5], 1.0);
        mixer.append(id, tone(100, RATE));
        let mut out = vec![0.0; 2 * 150];
        mixer.render(&mut out);
        assert_eq!((out[0], out[1]), (0.5, 0.25));
        assert_eq!(out[2 * 149], 0.5, "the second clip follows without a gap");
        assert_eq!(mixer.pending(id), Some(0));
        mixer.render(&mut out);
        assert_eq!(mixer.pending(id), None);
        let fast = mixer.start(tone(100, RATE), [1.0; 2], 2.0);
        let mut out = vec![0.0; 2 * 60];
        mixer.render(&mut out);
        assert_eq!(mixer.pending(fast), None);
        assert_eq!(out[2 * 55], 0.0);
    }
}
