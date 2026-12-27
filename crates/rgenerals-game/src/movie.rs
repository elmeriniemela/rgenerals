//! TheVideoPlayer (BinkVideoPlayer) for the shell (presentation only): Video.ini's
//! labels, `BinkVideoPlayer::open`'s localized then shared `Movies` folder, and a
//! stream that decompresses each frame once its time has come (`isFrameReady`,
//! `frameDecompress`, `frameRender`, `frameNext`). The decoder is
//! `rgenerals_assets::bink`; the sound track goes to the mixer whole.
use crate::mixer::Pcm;
use rgenerals_assets::{bink, ini, vfs::VirtualFileSystem};
use std::collections::HashMap;
use std::sync::Arc;

/// `VideoPlayer::m_videosAvailableForPlay`: Video.ini's `Filename` by label.
#[derive(Default)]
pub struct Library(HashMap<String, String>);

impl Library {
    /// `INI::parseVideoDefinition` over Data/INI/Default/Video.ini then Video.ini; a
    /// later definition of a label replaces it.
    pub fn load(vfs: &VirtualFileSystem) -> Library {
        let mut videos = HashMap::new();
        for path in ["Data/INI/Default/Video.ini", "Data/INI/Video.ini"] {
            let Ok(data) = vfs.read(path) else { continue };
            let Ok(lines) = ini::lines(&data, path) else {
                continue;
            };
            let mut label = None;
            for line in &lines {
                let mut tokens = ini::Tokens::new(&line.text);
                match tokens.next() {
                    Some(t) if t.eq_ignore_ascii_case("Video") => {
                        label = tokens.next().map(str::to_ascii_lowercase);
                    }
                    Some(t) if t.eq_ignore_ascii_case("Filename") => {
                        if let (Some(l), Some(file)) = (&label, tokens.find(|t| *t != "=")) {
                            videos.insert(l.clone(), file.to_owned());
                        }
                    }
                    Some(t) if t.eq_ignore_ascii_case("End") => label = None,
                    _ => {}
                }
            }
        }
        Library(videos)
    }
    /// `BinkVideoPlayer::open`: the label's file under Data/English/Movies, else
    /// Data/Movies; `None` when the label or file is missing or will not decode.
    pub fn open(&self, vfs: &VirtualFileSystem, label: &str) -> Option<Stream> {
        let file = self.0.get(&label.to_ascii_lowercase())?;
        let data = [
            format!("Data/English/Movies/{file}.bik"),
            format!("Data/Movies/{file}.bik"),
        ]
        .iter()
        .find_map(|p| vfs.read(p).ok())?;
        match Stream::new(data.into()) {
            Ok(stream) => Some(stream),
            Err(error) => {
                crate::report!("Movie {label}: {error}");
                None
            }
        }
    }
}

/// A rendered frame as RGBA; `serial` changes with each new picture.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub serial: u64,
}

/// An open movie (`BinkVideoStream`).
pub struct Stream {
    movie: bink::Movie,
    video: bink::Video,
    /// `frameIndex`: the next frame to decompress.
    index: usize,
    /// Seconds since the stream opened.
    clock: f32,
    pub frame: Arc<Frame>,
    /// The first sound track, for the host to play once.
    audio: Option<Pcm>,
    failed: bool,
}

static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Stream {
    fn new(data: Arc<[u8]>) -> Result<Stream, String> {
        let movie = bink::Movie::parse(data)?;
        let audio = movie.tracks.first().and_then(|track| {
            let mut decoder = bink::Audio::new(track).ok()?;
            let mut samples = Vec::new();
            for f in 0..movie.frames() {
                let packet = movie.packet(f).ok()?.0[0];
                if !packet.is_empty() {
                    decoder.decode(packet, &mut samples).ok()?;
                }
            }
            Some(Pcm {
                rate: decoder.rate,
                channels: decoder.channels as u16,
                samples,
            })
        });
        let video = bink::Video::new(&movie);
        let mut stream = Stream {
            frame: Arc::new(Frame {
                width: movie.width,
                height: movie.height,
                rgba: vec![0; (movie.width * movie.height * 4) as usize],
                serial: 0,
            }),
            movie,
            video,
            index: 0,
            clock: 0.0,
            audio,
            failed: false,
        };
        stream.advance(0.0);
        Ok(stream)
    }
    pub fn frame_count(&self) -> usize {
        self.movie.frames()
    }
    /// Seconds per frame.
    pub fn frame_period(&self) -> f32 {
        let (num, den) = self.movie.fps;
        den as f32 / num as f32
    }
    pub fn frame_index(&self) -> usize {
        self.index
    }
    /// The sound track, taken once when playback starts.
    pub fn take_audio(&mut self) -> Option<Pcm> {
        self.audio.take()
    }
    /// Runs the movie clock: each frame whose time has come is decompressed, and the
    /// last of them rendered.
    pub fn advance(&mut self, elapsed: f32) {
        self.clock += elapsed;
        let (num, den) = self.movie.fps;
        let mut rendered = false;
        while !self.failed
            && self.index < self.movie.frames()
            && self.clock * num as f32 >= (self.index as u64 * den as u64) as f32
        {
            match self
                .movie
                .packet(self.index)
                .and_then(|(_, video)| self.video.decode(video))
            {
                Ok(()) => rendered = true,
                Err(error) => {
                    crate::report!("Movie frame {}: {error}", self.index);
                    self.failed = true;
                }
            }
            self.index += 1;
        }
        if rendered {
            let mut rgba = Vec::new();
            self.video.rgba(&mut rgba);
            self.frame = Arc::new(Frame {
                width: self.movie.width,
                height: self.movie.height,
                rgba,
                serial: SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            });
        }
    }
    /// The last frame has been shown for its time (or the stream failed).
    pub fn finished(&self) -> bool {
        let (num, den) = self.movie.fps;
        self.failed
            || (self.index >= self.movie.frames()
                && self.clock * num as f32 >= (self.index as u64 * den as u64) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Local integration: the briefing labels resolve through Video.ini to their
    /// localized files, and a stream shows its frames on its own clock.
    #[test]
    fn briefing_labels_open_and_play_on_their_clock() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let library = Library::load(vfs);
        assert!(library.open(vfs, "NoSuchMovie").is_none());
        // Zero Hour's Video.ini drops Generals' campaign videos.
        assert!(library.open(vfs, "USACampaignVictory").is_none());
        let mut vs = library.open(vfs, "VSSmall").unwrap();
        assert_eq!(
            (vs.frame.width, vs.frame.height, vs.frame_count()),
            (96, 120, 71)
        );
        assert_eq!(vs.frame_index(), 1);
        assert!(vs.take_audio().is_none());
        vs.advance(0.5);
        // Frames 0..=15 are due at 30 fps after half a second.
        assert_eq!(vs.frame_index(), 16);
        assert!(!vs.finished());
        vs.advance(2.0);
        assert!(vs.finished());
        let mut briefing = library.open(vfs, "MD_USA01").unwrap();
        let audio = briefing.take_audio().unwrap();
        assert_eq!((audio.rate, audio.channels), (44100, 2));
        assert_eq!(
            (briefing.frame.width, briefing.frame.rgba.len()),
            (800, 800 * 600 * 4)
        );
    }
}
