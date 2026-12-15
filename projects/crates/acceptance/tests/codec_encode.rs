//! Portable encoder acceptance suites moved down from `media.codec::encode`.
//!
//! Both cases exercise the portable MJPEG/PCM backend, which is the encoder a
//! host without a system codec gets. `Encoder` is the public entry point: off
//! Windows it delegates to that backend, so the cases run where the backend
//! exists and compile everywhere.

#![cfg(not(windows))]

fn frame(width: u32, height: u32, shift: u8) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut nv12 = vec![0u8; w * h + w * h / 2];
    for (i, byte) in nv12[..w * h].iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(3).wrapping_add(shift);
    }
    for byte in &mut nv12[w * h..] {
        *byte = 128;
    }
    nv12
}

#[test]
fn writes_a_parseable_mjpeg_pcm_file() {
    let dir = std::env::temp_dir().join("media-codec-portable-tests");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("portable-round-trip.mp4");

    let time_base = media_types::TimeBase::from_fps(30);
    let mut encoder = media_codec::Encoder::open(&path, 32, 32, time_base, 0, 48_000, true).expect("open");
    assert_eq!(encoder.audio_codec(), "pcm");
    encoder.write_video(&frame(32, 32, 0), 0).expect("frame 0");
    encoder.write_video(&frame(32, 32, 40), 1).expect("frame 1");
    encoder.write_audio(&[0i16; 960], 0).expect("audio");
    encoder.finish().expect("finish");

    let bytes = std::fs::read(&path).expect("read back");
    assert_eq!(&bytes[4..8], b"ftyp");
    // The mdat carries the two JPEG frames: each starts with SOI.
    let soi = u32::from_be_bytes(bytes[0..4].try_into().unwrap()) as usize;
    assert_eq!(&bytes[soi + 16..soi + 18], &[0xFF, 0xD8], "first sample is a JPEG");
    assert!(bytes.windows(4).any(|w| w == b"moov"), "moov written after mdat");
    assert!(bytes.windows(4).any(|w| w == b"jpeg"), "video sample entry");
    assert!(bytes.windows(4).any(|w| w == b"sowt"), "audio sample entry");
    std::fs::remove_file(&path).ok();
}

#[test]
fn a_promised_system_codec_is_not_silently_dropped() {
    let path = std::env::temp_dir().join("rejected.mp4");
    match media_codec::Encoder::open_with_audio_codec(&path, 16, 16, media_types::TimeBase::from_fps(30), 0, 48_000, true, Some("aac")) {
        Err(error) => assert_eq!(error.code(), "unsupported_platform"),
        Ok(_) => panic!("a promised AAC encoder must be refused, not silently downgraded"),
    }
}
