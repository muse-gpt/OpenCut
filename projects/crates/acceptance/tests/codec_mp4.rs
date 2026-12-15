//! MP4 muxer acceptance suites moved down from `media.codec::mp4`.
//!
//! The cases read the public `Muxer` output box by box, exactly as upstream
//! did; only the import path changed.

use media_codec::{MP4_VIDEO_TIMESCALE, Mp4AudioParams, Mp4Muxer, Mp4VideoParams};

/// Splits one box body into its child boxes.
fn children(body: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 8 <= body.len() {
        let size = u32::from_be_bytes(body[at..at + 4].try_into().unwrap()) as u64;
        let fourcc: [u8; 4] = body[at + 4..at + 8].try_into().unwrap();
        let mut payload = at + 8;
        let mut total = size;
        if size == 1 {
            total = u64::from_be_bytes(body[at + 8..at + 16].try_into().unwrap());
            payload = at + 16;
        }
        else if size == 0 {
            total = (body.len() - at) as u64;
        }
        out.push((fourcc, &body[payload..at + total as usize]));
        at += total as usize;
    }
    out
}

/// Walks a chain of container boxes (no version header) into a body.
fn find<'a>(src: &'a [u8], path: &[[u8; 4]]) -> Option<&'a [u8]> {
    let (head, rest) = path.split_first()?;
    for (fourcc, body) in children(src) {
        if &fourcc == head {
            if rest.is_empty() {
                return Some(body);
            }
            return find(body, rest);
        }
    }
    None
}

fn sample_file(path: &std::path::Path) {
    let mut muxer = Mp4Muxer::open(
        path,
        Mp4VideoParams { fourcc: *b"jpeg", width: 32, height: 16, timescale: MP4_VIDEO_TIMESCALE, entry_children: Vec::new() },
        Some(Mp4AudioParams { fourcc: *b"sowt", sample_rate: 48_000, channels: 2, bits: 16, entry_children: Vec::new() }),
    )
    .expect("open muxer");
    let frames: [&[u8]; 3] = [b"frame-one!!", b"frame-two!!", b"frame-three!!!"];
    muxer.write_video_sample(frames[0], MP4_VIDEO_TIMESCALE / 30, true).expect("keyframe");
    muxer.write_video_sample(frames[1], MP4_VIDEO_TIMESCALE / 30, false).expect("delta frame");
    muxer.write_video_sample(frames[2], MP4_VIDEO_TIMESCALE / 30, true).expect("keyframe");
    muxer.write_audio_sample(b"aaaa", 480).expect("audio sample");
    muxer.write_audio_sample(b"bb", 240).expect("audio sample");
    muxer.finish().expect("finish");
}

#[test]
fn lays_out_ftyp_mdat_moov_with_seekable_samples() {
    let path = std::env::temp_dir().join("media-codec-mp4-layout.mp4");
    sample_file(&path);
    let bytes = std::fs::read(&path).expect("read back");

    let tops = children(&bytes);
    let kinds: Vec<_> = tops.iter().map(|(f, _)| *f).collect();
    assert_eq!(kinds, [*b"ftyp", *b"mdat", *b"moov"]);

    let mdat = tops[1].1;
    assert_eq!(mdat, b"frame-one!!frame-two!!frame-three!!!aaaabb");

    let moov = tops[2].1;
    let traks: Vec<_> = children(moov).into_iter().filter(|(f, _)| *f == *b"trak").collect();
    assert_eq!(traks.len(), 2);

    // Video sample table.
    let stsd = find(moov, &[*b"trak", *b"mdia", *b"minf", *b"stbl", *b"stsd"]).expect("stsd");
    let entries = children(&stsd[8..]); // skip full-box header + entry count
    assert_eq!(entries[0].0, *b"jpeg");
    let stsz = find(moov, &[*b"trak", *b"mdia", *b"minf", *b"stbl", *b"stsz"]).expect("stsz");
    // Varying sizes: sample_size 0, count 3, then the table.
    assert_eq!(&stsz[4..8], &[0, 0, 0, 0]);
    assert_eq!(&stsz[8..12], &[0, 0, 0, 3]);
    let stco = find(moov, &[*b"trak", *b"mdia", *b"minf", *b"stbl", *b"stco"]).expect("stco");
    let count = u32::from_be_bytes(stco[4..8].try_into().unwrap());
    assert_eq!(count, 3);
    let first_offset = u32::from_be_bytes(stco[8..12].try_into().unwrap()) as usize;
    assert_eq!(&bytes[first_offset..first_offset + 11], b"frame-one!!");

    // Audio sample entry carries rate and channel layout.
    let audio_stsd = find(traks[1].1, &[*b"mdia", *b"minf", *b"stbl", *b"stsd"]).expect("audio stsd");
    let audio_entries = children(&audio_stsd[8..]);
    assert_eq!(audio_entries[0].0, *b"sowt");
    let entry = audio_entries[0].1;
    assert_eq!(&entry[16..18], &[0, 2]); // channels
    assert_eq!(&entry[18..20], &[0, 16]); // bits
    assert_eq!(u32::from_be_bytes(entry[24..28].try_into().unwrap()), 48_000 << 16);
    std::fs::remove_file(&path).ok();
}

#[test]
fn uniform_sizes_collapse_the_size_table() {
    let path = std::env::temp_dir().join("media-codec-mp4-uniform.mp4");
    let mut muxer =
        Mp4Muxer::open(&path, Mp4VideoParams { fourcc: *b"jpeg", width: 8, height: 8, timescale: MP4_VIDEO_TIMESCALE, entry_children: Vec::new() }, None).expect("open");
    for _ in 0..4 {
        muxer.write_video_sample(b"same", 1, true).expect("sample");
    }
    muxer.finish().expect("finish");
    let bytes = std::fs::read(&path).expect("read");
    let moov = children(&bytes).into_iter().find(|(f, _)| *f == *b"moov").expect("moov").1;
    let stsz = find(moov, &[*b"trak", *b"mdia", *b"minf", *b"stbl", *b"stsz"]).expect("stsz");
    assert_eq!(&stsz[4..8], &[0, 0, 0, 4]); // uniform size
    assert_eq!(&stsz[8..12], &[0, 0, 0, 4]); // count
    std::fs::remove_file(&path).ok();
}

#[test]
fn audio_without_a_track_is_rejected() {
    let path = std::env::temp_dir().join("media-codec-mp4-silent.mp4");
    let mut muxer =
        Mp4Muxer::open(&path, Mp4VideoParams { fourcc: *b"jpeg", width: 8, height: 8, timescale: MP4_VIDEO_TIMESCALE, entry_children: Vec::new() }, None).expect("open");
    let error = muxer.write_audio_sample(b"x", 1).expect_err("must fail");
    assert_eq!(error.code(), "invalid_input");
    muxer.finish().expect("finish");
    std::fs::remove_file(&path).ok();
}
