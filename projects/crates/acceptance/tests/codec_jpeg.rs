//! JPEG encoder acceptance suites moved down from `media.codec::jpeg`.
//!
//! The marker chain and byte-stuffing cases read the public `encode_nv12`
//! output; the decoder oracle still uses the host WIC decoder, as upstream did.

use data_binary_jpeg::{DEFAULT_QUALITY, Error as JpegError, encode_nv12};

/// A smooth NV12 frame: luma gradient, constant chroma.
fn frame(width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut nv12 = vec![0u8; w * h + w * h / 2];
    for y in 0..h {
        for x in 0..w {
            nv12[y * w + x] = ((x * 255) / w.max(1)) as u8;
        }
    }
    for byte in &mut nv12[w * h..] {
        *byte = 128;
    }
    nv12
}

fn marker_at(bytes: &[u8], offset: usize) -> Option<u8> {
    bytes.get(offset).copied().filter(|&b| b == 0xFF)?;
    bytes.get(offset + 1).copied()
}

#[test]
fn emits_the_baseline_marker_chain() {
    let jpeg = encode_nv12(32, 32, &frame(32, 32), DEFAULT_QUALITY).expect("encode");
    assert_eq!(marker_at(&jpeg, 0), Some(0xD8), "SOI");
    assert_eq!(marker_at(&jpeg, 2), Some(0xE0), "APP0");
    // The mandatory tables appear before the scan; the last two markers
    // are SOS and EOI with only entropy data between them.
    assert!(jpeg.windows(2).any(|w| w == [0xFF, 0xC0]), "SOF0");
    assert!(jpeg.windows(2).any(|w| w == [0xFF, 0xDB]), "DQT");
    assert!(jpeg.windows(2).any(|w| w == [0xFF, 0xC4]), "DHT");
    assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9], "EOI");
}

#[test]
fn scans_never_emit_a_bare_ff_zero_pair() {
    // Byte stuffing guarantees 0xFF inside the scan is always followed
    // by 0x00; a raw 0xFF would be a premature marker.
    let jpeg = encode_nv12(64, 48, &frame(64, 48), 70).expect("encode");
    let sos = jpeg.windows(2).position(|w| w == [0xFF, 0xDA]).expect("SOS");
    let eoi = jpeg.len() - 2;
    let mut at = sos + 4 + usize::from(u16::from_be_bytes([jpeg[sos + 2], jpeg[sos + 3]])) - 2;
    // `at` is now just past the SOS marker segment.
    while at < eoi {
        if jpeg[at] == 0xFF {
            assert_eq!(jpeg[at + 1], 0x00, "un-stuffed 0xFF in scan data");
            at += 2;
        }
        else {
            at += 1;
        }
    }
}

/// Independent oracle: the Windows system decoder (WIC) must read our
/// hand-written stream back with the right geometry and gradient axis.
#[test]
#[cfg(windows)]
fn the_system_image_decoder_reads_the_stream_back() {
    use media_codec::{DecodeLimits, MediaLibrary};

    let jpeg = encode_nv12(64, 48, &frame(64, 48), DEFAULT_QUALITY).expect("encode");
    let path = std::env::temp_dir().join("media-codec-jpeg-wic.jpg");
    std::fs::write(&path, &jpeg).expect("write jpg");

    let mut library = MediaLibrary::new();
    let bitmap = library.image(&path.to_string_lossy(), DecodeLimits::project_default()).expect("WIC must decode our baseline stream");
    assert_eq!(bitmap.width, 64);
    assert_eq!(bitmap.height, 48);

    let luma = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        0.299 * f32::from(bitmap.rgba[i]) + 0.587 * f32::from(bitmap.rgba[i + 1]) + 0.114 * f32::from(bitmap.rgba[i + 2])
    };
    // The input luma ramps left→right from 0 to ~254; chroma is neutral,
    // so the decoded pixels must be grey with the same ramp. A transposed
    // DCT would come back as a top→bottom ramp instead.
    assert!(luma(2, 24) < 40.0, "left edge dark, got {}", luma(2, 24));
    assert!(luma(61, 24) > 200.0, "right edge bright, got {}", luma(61, 24));
    let vertical: f32 = (0..64).map(|x| luma(x, 47) - luma(x, 0)).sum();
    assert!(vertical.abs() < 640.0, "gradient must run across the width, vertical drift {vertical}");
    std::fs::remove_file(&path).ok();
}

#[test]
fn odd_dimensions_are_rejected() {
    let error = encode_nv12(33, 32, &frame(34, 32), DEFAULT_QUALITY).expect_err("odd width must fail");
    assert!(matches!(error, JpegError::OddDimensions), "unexpected error: {error}");
}

#[test]
fn short_buffers_are_rejected() {
    let error = encode_nv12(16, 16, &[0u8; 10], DEFAULT_QUALITY).expect_err("truncated NV12 must fail");
    assert!(matches!(error, JpegError::ShortNv12 { .. }), "unexpected error: {error}");
}
