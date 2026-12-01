//! Capability acceptance suites moved down from `media.codec::capability`.
//!
//! These cases state what the platform declares up front, so a delivery never
//! discovers a missing codec by watching an empty file appear.

use media_codec::Capabilities;

#[test]
fn the_portable_muxer_is_declared_on_every_platform() {
    assert!(Capabilities::of_current_platform().portable_encode);
}

#[test]
#[cfg(windows)]
fn windows_declares_the_media_foundation_paths() {
    let caps = Capabilities::of_current_platform();
    assert!(caps.image_decode && caps.video_decode && caps.audio_decode);
    assert!(caps.h264_encode && caps.aac_encode);
}

#[test]
#[cfg(not(windows))]
fn hosts_without_a_system_codec_do_not_claim_one() {
    let caps = Capabilities::of_current_platform();
    assert!(!caps.h264_encode);
    assert!(!caps.aac_encode);
}
