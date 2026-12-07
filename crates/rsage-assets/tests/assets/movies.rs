//! Local integration: stock Bink movies decode to the same pictures as FFmpeg's Bink
//! decoder. The digests are of FFmpeg 9.1's `-f rawvideo -pix_fmt yuv420p` output
//! (each frame's Y, U and V planes, uncropped widths), which `rsage_assets::bink`
//! reproduces byte for byte; the audio energy is FFmpeg's to float rounding.
use rsage_assets::{bink, profile::Profile, vfs::VirtualFileSystem};
use sha2::{Digest, Sha256};
use std::sync::Arc;

fn vfs() -> Option<VirtualFileSystem> {
    let profile = Profile::load(&rsage_assets::profile::local()?).unwrap();
    Some(VirtualFileSystem::mount(&profile).unwrap())
}

fn movie(vfs: &VirtualFileSystem, path: &str) -> bink::Movie {
    let data: Arc<[u8]> = vfs.read(path).unwrap().into();
    bink::Movie::parse(data).unwrap()
}

/// The digest of the first `frames` decoded frames in rawvideo layout.
fn digest(movie: &bink::Movie, frames: usize) -> String {
    let mut video = bink::Video::new(movie);
    let mut hash = Sha256::new();
    for f in 0..frames {
        video.decode(movie.packet(f).unwrap().1).unwrap();
        for plane in 0..3 {
            let (data, stride, width, height) = video.plane(plane);
            for row in 0..height {
                hash.update(&data[row * stride..row * stride + width]);
            }
        }
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn stock_movies_decode_like_ffmpeg() {
    let Some(vfs) = vfs() else { return };
    let vs = movie(&vfs, "Data/Movies/VS_small.bik");
    assert_eq!(
        (vs.width, vs.height, vs.frames(), vs.tracks.len()),
        (96, 120, 71, 0)
    );
    assert_eq!(
        digest(&vs, 71),
        "3bea00ee10d7b67a5918b3cd7dc6200067c1dee6aa8f4a060d06e1f83c6c360b"
    );
    let portrait = movie(&vfs, "Data/English/Movies/Comp_AirGen_000.bik");
    assert_eq!(
        digest(&portrait, portrait.frames()),
        "bd4f7a01ce6f8072e52dbd4f5d7e7f9ebd7c293d2db4f168085be74eacdff783"
    );
    let briefing = movie(&vfs, "Data/English/Movies/MD_USA01_0.bik");
    assert_eq!(
        (briefing.width, briefing.height, briefing.fps),
        (800, 600, (30, 1))
    );
    assert_eq!(
        digest(&briefing, 30),
        "d3ded9659e0ad38503eab9bfc9a08b0719e4d91e64a6b3c09e249363ea193539"
    );
    // Five seconds of the briefing's 44.1 kHz stereo DCT audio.
    let track = briefing.tracks[0];
    assert_eq!(
        track,
        bink::Track {
            rate: 44100,
            stereo: true,
            dct: true
        }
    );
    let mut audio = bink::Audio::new(&track).unwrap();
    let mut samples = Vec::new();
    let mut frame = 0;
    while samples.len() < 441_000 * 2 {
        let packet = briefing.packet(frame).unwrap().0[0];
        if !packet.is_empty() {
            audio.decode(packet, &mut samples).unwrap();
        }
        frame += 1;
    }
    let energy: f64 = samples[..441_000 * 2]
        .iter()
        .map(|&s| (s as f64).powi(2))
        .sum();
    assert!((energy - 4913.7184).abs() < 0.01, "{energy}");
}
