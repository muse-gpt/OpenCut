//! Delivery-inspection acceptance suites moved down from `media.render::delivery`.
//!
//! The upstream case called the private `mean_luma` helper directly. The
//! public surface is `inspect_delivery`, so this case renders a black and a
//! white film and checks the luminance range the report actually exposes.

#![cfg(windows)]

use std::path::PathBuf;

use media_render::inspect_delivery;
use media_render::render::{RenderOptions, render_project_with};

fn render_solid(color: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-delivery-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join(name);
    let film = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 4,
        "scenes": [{ "start": 0, "duration": 4,
            "background": { "kind": "solid", "color": color }, "items": [] }],
        "audio": null
    });
    render_project_with(&film.to_string(), &out, &RenderOptions::default(), &mut |_, _| {}).expect("render");
    out
}

#[test]
fn mean_luma_reads_the_expected_range() {
    let black = inspect_delivery(&render_solid("#000000", "luma-black.mp4"), 2, 44_100, None).expect("inspect black");
    let white = inspect_delivery(&render_solid("#ffffff", "luma-white.mp4"), 2, 44_100, None).expect("inspect white");
    assert!(!black.samples.is_empty() && !white.samples.is_empty());
    assert!(black.samples.iter().all(|sample| sample.mean_luma < 0.05), "black delivery: {:?}", black.samples);
    assert!(white.samples.iter().all(|sample| sample.mean_luma > 0.90), "white delivery: {:?}", white.samples);
}
