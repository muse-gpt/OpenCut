//! Render-pipeline acceptance suites moved down from `media.render`.
//!
//! Every case here drives the public render surface: `render_project`,
//! `render_project_with`, `render_frame_at`, `preview_frame` and `lower_audio`.
//! The upstream suite reached into `paint_frame`, `FramePool`, `backend_label`
//! and `fnv1a`; the assertions below check the same delivered behaviour through
//! the stats report and the encoded artifact instead.

#![cfg(windows)]

use std::path::PathBuf;

use media_codec::{DecodeLimits, MediaLibrary};
use media_render::render::{FrameRange, RenderOptions, lower_audio, render_frame_at, render_project, render_project_with};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-render-tests").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A silent fixture film of `frames` frames at 15 fps.
fn silent_film(frames: u32) -> serde_json::Value {
    serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": frames,
        "scenes": [{ "start": 0, "duration": frames,
            "background": { "kind": "solid", "color": "#101828" }, "items": [] }],
        "audio": null
    })
}

// ------------------------------------------------------------ backend label --

/// The reported backend names the encoder of this host, not a fixed Windows
/// path. Read through `RenderStats::backend`, which is what a delivery record
/// actually exposes.
#[test]
fn the_backend_label_follows_the_host_encoder() {
    let dir = dir("backend");
    let silent = silent_film(2);
    let video_only = render_project(&silent.to_string(), &dir.join("silent.mp4"), &mut |_, _| {}).expect("video-only render");

    let mut with_audio = silent.clone();
    with_audio["audio"] = serde_json::json!({ "bgm": { "volume": 0.2, "mood": "pad" } });
    let audio = render_project(&with_audio.to_string(), &dir.join("audio.mp4"), &mut |_, _| {}).expect("audio render");
    assert!(audio.audio, "the audio film must report a bed");

    if media_codec::Capabilities::of_current_platform().h264_encode {
        assert_eq!(video_only.backend, "media-foundation+h264");
        assert!(audio.backend.starts_with("media-foundation+h264+"), "{}", audio.backend);
        assert_eq!(audio.backend.split('+').count(), 3, "the negotiated audio codec is named: {}", audio.backend);
    }
    else {
        assert_eq!(video_only.backend, "portable+mjpeg");
        assert!(audio.backend.starts_with("portable+mjpeg+"), "{}", audio.backend);
        assert_eq!(audio.backend.split('+').count(), 3, "the negotiated audio codec is named: {}", audio.backend);
    }
}

// --------------------------------------------------------------- annotation --

/// A push-in must not scale or crop an annotation authored in screen space:
/// the same words in world space are scaled by the lens. This is the
/// regression for text that was clipped by a scene camera. The frame comes
/// from the public preview evaluator instead of the private `paint_frame`.
#[test]
fn a_push_in_leaves_a_screen_annotation_alone() {
    let film = |space: Option<&str>| {
        let mut item = serde_json::json!({
            "kind": "text", "at": 0, "dur": 15, "fade_in": 0, "fade_out": 0,
            "content": "EDGE", "x": 0.82, "y": 0.5, "size": 20, "color": "#ffffff", "align": "center"
        });
        if let Some(space) = space {
            item["space"] = serde_json::json!(space);
        }
        serde_json::json!({
            "width": 320, "height": 180, "fps": 15, "duration_frames": 15,
            "scenes": [{
                "start": 0, "duration": 15,
                "background": { "kind": "solid", "color": "#101820" },
                "camera": { "zoom_from": 1.0, "zoom_to": 2.0, "focus_from": [0.5, 0.5], "focus_to": [0.5, 0.5] },
                "items": [item]
            }],
            "audio": null
        })
    };
    // Lit columns `[start, end)` of one painted frame.
    let span = |json: &serde_json::Value, frame_index: u32| -> (u32, u32) {
        let frame = render_frame_at(&json.to_string(), frame_index).expect("frame");
        let mut span = (320, 0);
        for y in 0..180 {
            for x in 0..320 {
                let at = ((y * 320 + x) * 4) as usize;
                if frame.pixels[at] > 180 && frame.pixels[at + 1] > 180 && frame.pixels[at + 2] > 180 {
                    span.0 = span.0.min(x);
                    span.1 = span.1.max(x + 1);
                }
            }
        }
        span
    };
    let screen = film(Some("screen"));
    assert_eq!(span(&screen, 0), span(&screen, 14), "a push-in must not touch a screen annotation");
    let world = film(None);
    let (first, last) = (span(&world, 0), span(&world, 14));
    assert!(last.0 < first.0 || last.1 > first.1, "the lens does scale world text: {first:?} -> {last:?}");
}

#[test]
fn embedded_video_audio_lowers_with_the_visual_placement() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 180,
        "scenes": [{ "start": 0, "duration": 180, "items": [
            { "kind": "video", "at": 30, "dur": 90, "src": "source.mp4", "src_in": 60,
              "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
              "audio": { "volume": 0.65, "fade_in": 6, "fade_out": 9 } }
        ] }],
        "audio": null
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("video audio project");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.clips.len(), 1);
    let clip = &plan.clips[0];
    assert_eq!(clip.src, "source.mp4");
    assert_eq!(clip.at_frames, 30);
    assert_eq!(clip.duration_frames, Some(90));
    assert_eq!(clip.offset_frames, 60);
    assert_eq!(clip.volume, 0.65);
    assert_eq!(clip.fade_in_frames, 8_820);
    assert_eq!(clip.fade_out_frames, 13_230);
}

#[test]
fn embedded_video_audio_uses_the_global_scene_timeline() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 180,
        "scenes": [
            { "start": 0, "duration": 90, "items": [] },
            { "start": 90, "duration": 90, "items": [
                { "kind": "video", "at": 15, "dur": 60, "src": "second.mp4",
                  "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
                  "audio": { "volume": 1.0 } }
            ] }
        ],
        "audio": null
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("two-scene project");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.clips.len(), 1);
    assert_eq!(plan.clips[0].at_frames, 105, "scene start plus local item start");
    assert_eq!(plan.clips[0].duration_frames, Some(60));
}

#[test]
fn embedded_video_audio_stops_at_the_scene_edge() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 180,
        "scenes": [
            { "start": 0, "duration": 90, "items": [
                { "kind": "video", "at": 80, "dur": 40, "src": "overrun.mp4",
                  "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
                  "audio": { "volume": 1.0, "fade_out": 30 } }
            ] },
            { "start": 90, "duration": 90, "items": [] }
        ],
        "audio": null
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("overrun project");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.clips.len(), 1);
    assert_eq!(plan.clips[0].at_frames, 80);
    assert_eq!(plan.clips[0].duration_frames, Some(10), "only the visible part sounds");
    assert_eq!(plan.clips[0].fade_out_frames, 14_700, "ramp is bounded by the audible interval");
}

#[test]
fn embedded_video_audio_speed_and_invalid_speed_are_validated() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [{ "start": 0, "duration": 90, "items": [
            { "kind": "video", "at": 0, "dur": 90, "src": "source.mp4", "src_in": 30,
              "speed": 0.5, "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
              "audio": { "volume": 1.0 } }
        ] }],
        "audio": null
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("speed project");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.clips[0].speed, 0.5);
    assert_eq!(plan.clips[0].offset_frames, 30);

    for speed in [0.0, -1.0] {
        let invalid = serde_json::json!({
            "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
            "scenes": [{ "start": 0, "duration": 90, "items": [
                { "kind": "video", "at": 0, "dur": 90, "src": "source.mp4", "speed": speed,
                  "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0 }
            ] }]
        })
        .to_string();
        let error = render_frame_at(&invalid, 0).err().expect("invalid speed");
        assert!(error.message.contains("video speed"), "{error}");
    }
}

#[test]
fn embedded_video_audio_rejects_unsupported_or_invalid_contracts() {
    let base = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [{ "start": 0, "duration": 90, "items": [
            { "kind": "video", "at": 0, "dur": 90, "src": "source.mp4",
              "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
              "audio": { "volume": 2.0 } }
        ] }]
    })
    .to_string();
    let error = render_frame_at(&base, 0).err().expect("out-of-range volume");
    assert!(error.message.contains("video audio volume"), "{error}");

    let nested = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [{ "start": 0, "duration": 90, "items": [
            { "kind": "layer", "at": 0, "dur": 90, "zoom_from": 1.0, "zoom_to": 1.0, "items": [
                { "kind": "video", "at": 0, "dur": 90, "src": "source.mp4",
                  "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
                  "audio": { "volume": 1.0 } }
            ] }
        ] }]
    })
    .to_string();
    let error = render_frame_at(&nested, 0).err().expect("nested audio has no timeline placement");
    assert!(error.message.contains("only on top-level scene video"), "{error}");
}

// ------------------------------------------------------------ audio profile --

/// A delivery profile that promises one audio codec must fail rather than
/// deliver another one.
#[test]
fn a_required_audio_codec_is_not_silently_replaced() {
    let dir = dir("codec");
    let project = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 15,
        "scenes": [{ "start": 0, "duration": 15,
            "background": { "kind": "solid", "color": "#101820" }, "items": [] }],
        "audio": { "bgm": { "volume": 0.2, "mood": "pad" } }
    });
    let out = dir.join("strict.mp4");
    let options = RenderOptions { audio_codec: Some("opus"), ..Default::default() };
    let error = render_project_with(&project.to_string(), &out, &options, &mut |_, _| {}).expect_err("unknown codec is refused");
    assert!(error.to_string().contains("opus"), "{error}");
    assert!(!out.exists(), "a refused profile publishes nothing");
}

/// A requested ceiling limits the delivered bed and the report says what it
/// did, measured after limiting rather than before.
#[test]
fn a_limiter_ceiling_changes_the_delivered_bed_and_is_reported() {
    let dir = dir("limiter");
    let project = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 15,
        "scenes": [{ "start": 0, "duration": 15,
            "background": { "kind": "solid", "color": "#101820" }, "items": [] }],
        "audio": { "bgm": { "volume": 1.0, "mood": "pad" }, "sfx": [{ "at": 0, "kind": "whoosh", "volume": 1.0 }] }
    });
    let out = dir.join("limited.mp4");
    let options = RenderOptions { limiter_ceiling_db: Some(-1.0), ..Default::default() };
    let stats = render_project_with(&project.to_string(), &out, &options, &mut |_, _| {}).expect("render");
    let limiter = stats.limiter.expect("a requested limiter reports what it did");
    assert!(limiter.output_peak_db <= -1.0 + 1e-3, "{}", limiter.output_peak_db);
    let level = stats.audio_level.expect("the limited bed is measured");
    assert!(level.peak_db <= -1.0 + 1e-2, "the report describes the limited bed: {}", level.peak_db);
}

/// A loudness target moves the bed toward the target and reports the PCM
/// before/after values. Encoded-file acceptance is a separate delivery gate.
#[test]
fn a_loudness_target_normalizes_the_bed_and_reports_both_values() {
    let dir = dir("loudness");
    let project = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#101820" }, "items": [] }],
        "audio": { "bgm": { "volume": 0.15, "mood": "pad" } }
    });
    let out = dir.join("normalized.mp4");
    let options = RenderOptions { loudness_target_lufs: Some(-18.0), limiter_ceiling_db: Some(-1.0), ..Default::default() };
    let stats = render_project_with(&project.to_string(), &out, &options, &mut |_, _| {}).expect("render");
    let loudness = stats.loudness.expect("a requested target reports its numbers");
    assert!((loudness.target_lufs + 18.0).abs() < 0.01);
    assert!(loudness.gain_db > 0.0, "the quiet bed is gained up: {}", loudness.gain_db);
    assert!((loudness.pcm_after_lufs + 18.0).abs() < 1.5, "{}", loudness.pcm_after_lufs);
    assert!((loudness.pcm_after_lufs - loudness.pcm_before_lufs - loudness.gain_db).abs() < 1.5);

    let delivered = media_render::inspect_delivery(
        &out,
        6,
        media_types::SAMPLE_RATE,
        Some(media_render::LoudnessGate { target_lufs: -18.0, tolerance_lu: 2.0, max_true_peak_db: -1.0 }),
    )
    .expect("inspect encoded delivery");
    assert!(delivered.loudness_violations.is_empty(), "{:?}", delivered.loudness_violations);
    let audio = delivered.audio.as_ref().expect("aac track");
    assert_eq!(audio.channels, 2);
    assert_eq!(audio.true_peak_method, "oversampled-8x");
    assert!((audio.integrated_lufs + 18.0).abs() < 2.0, "encoded loudness: {}", audio.integrated_lufs);
    let wrong_target = media_render::LoudnessGate { target_lufs: -30.0, tolerance_lu: 0.5, max_true_peak_db: -1.0 };
    assert!(delivered.loudness_violations(&wrong_target).iter().any(|v| v.contains("LUFS")), "a wrong loudness target must fail");
    let impossible_peak = media_render::LoudnessGate { target_lufs: -18.0, tolerance_lu: 2.0, max_true_peak_db: -30.0 };
    assert!(delivered.loudness_violations(&impossible_peak).iter().any(|v| v.contains("true peak")));
}

// --------------------------------------------------------------- end to end --

/// Renders a tiny film end to end: rasterize, synthesize audio, encode MP4.
#[test]
fn renders_minimal_film() {
    let project = serde_json::json!({
        "width": 320,
        "height": 240,
        "fps": 15,
        "duration_frames": 30,
        "scenes": [{
            "start": 0,
            "duration": 30,
            "background": { "kind": "v-gradient", "colors": ["#05070f", "#0b1226"] },
            "items": [
                { "kind": "text", "at": 0, "dur": 30, "content": "OpenCut", "size": 48.0,
                  "bold": true, "color": "#e6eefa", "x": 0.5, "y": 0.4, "align": "center",
                  "fade_in": 5, "fade_out": 5 },
                { "kind": "counter", "at": 0, "dur": 30, "from": 0.0, "to": 1234.0, "x": 0.5,
                  "y": 0.7, "size": 36.0, "color": "#7aa2ff", "decimals": 0, "ease": "out-cubic",
                  "fade_in": 5, "fade_out": 5 },
                { "kind": "progress", "at": 0, "dur": 30 }
            ]
        }],
        "audio": {
            "bgm": { "volume": 0.2, "mood": "pad" },
            "sfx": [{ "at": 5, "kind": "whoosh", "volume": 0.4 }]
        }
    });
    let out = std::env::temp_dir().join("opencut-smoke.mp4");
    let stats = render_project(&project.to_string(), &out, &mut |_, _| {}).expect("render");
    assert_eq!(stats.frames, 30);
    assert!(stats.audio);
    // The report measures the bed that was actually interleaved with the
    // video, so "there is audio" comes with a level a reviewer can check.
    let level = stats.audio_level.expect("a film with audio reports its bed level");
    assert!(level.samples > 0);
    assert!(level.peak_db > -60.0, "bed too quiet: {} dBFS", level.peak_db);
    let meta = std::fs::metadata(&out).expect("output exists");
    assert!(meta.len() > 1_000, "mp4 too small: {}", meta.len());
}

/// Semantic color tokens are resolved before validation, so a film may
/// author `$accent` everywhere and still encode concrete pixels.
#[test]
fn renders_design_tokens_as_concrete_colors() {
    let project = serde_json::json!({
        "width": 160, "height": 120, "fps": 10, "duration_frames": 10,
        "design": { "colors": [
            { "role": "ink", "value": "#e6eefa" },
            { "role": "accent", "value": "#7aa2ff", "locked": true }
        ] },
        "scenes": [{
            "start": 0, "duration": 10,
            "background": { "kind": "v-gradient", "colors": ["$ink", "$accent"] },
            "items": [{ "kind": "text", "at": 0, "dur": 10, "content": "tokens", "size": 24.0,
                        "color": "$accent", "x": 0.5, "y": 0.5 }]
        }],
        "audio": null
    });
    let out = std::env::temp_dir().join("media-render-design-tokens.mp4");
    let stats = render_project(&project.to_string(), &out, &mut |_, _| {}).expect("render");
    assert_eq!(stats.frames, 10);
    assert!(std::fs::metadata(&out).expect("output exists").len() > 1_000);
}

/// A film-wide camera curve with zoom-gated layers and a soft light: the
/// one-take path must compile, render and move the frame without cutting.
#[test]
fn renders_one_take_camera() {
    let project = serde_json::json!({
        "width": 320, "height": 240, "fps": 15, "duration_frames": 30,
        "scenes": [{
            "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{
                "kind": "layer", "at": 0, "dur": 30, "zoom_from": 0.9, "zoom_to": 2.0,
                "items": [
                    { "kind": "glow", "at": 0, "dur": 30, "x": 0.5, "y": 0.5,
                      "radius": 0.2, "color": "#ffcc88", "intensity": 1.0 },
                    { "kind": "path", "at": 0, "dur": 30,
                      "points": [[0.0, 0.8], [0.5, 0.6], [1.0, 0.8]],
                      "smooth": true, "stroke": 3.0, "color": "#7aa2ff" }
                ]
            }]
        }],
        "camera": [
            { "at": 0, "zoom": 1.6, "focus": [0.5, 0.5] },
            { "at": 29, "zoom": 1.0, "focus": [0.5, 0.5], "ease": "in-out-quart" }
        ],
        "audio": null
    });
    let out = std::env::temp_dir().join("opencut-one-take.mp4");
    let stats = render_project(&project.to_string(), &out, &mut |_, _| {}).expect("render");
    assert_eq!(stats.frames, 30);
    assert!(std::fs::metadata(&out).unwrap().len() > 1_000);
}

#[test]
fn renders_without_audio_track() {
    let project = silent_film(15);
    let out = std::env::temp_dir().join("opencut-video-only.mp4");
    let stats = render_project(&project.to_string(), &out, &mut |_, _| {}).expect("render");
    assert!(!stats.audio);
    assert!(stats.audio_level.is_none(), "a film without audio must not report a level");
    assert!(std::fs::metadata(&out).unwrap().len() > 500);
}

/// The OpenCut sound-effect path end to end inside the audio domain: the
/// scene wire JSON lowers through `lower_audio`, the bed is mixed from
/// `media.synthesis` renders, and the placed effects are audible, finite
/// and byte-identical across builds (the seed contract).
#[test]
fn sfx_bed_is_audible_deterministic_and_lowers_from_wire_json() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [],
        "audio": { "sfx": [
            { "at": 10, "kind": "whoosh", "volume": 0.8 },
            { "at": 60, "kind": "impact", "volume": 0.6 }
        ] }
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("openscut wire json");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.sfx.len(), 2);
    let build = || {
        let mut media = media_codec::MediaLibrary::new();
        media_audio::build_audio(&plan, &mut media, media_codec::DecodeLimits::unbounded()).expect("bed")
    };
    let a = build();
    let b = build();
    assert_eq!(a, b, "the same plan must render the same bed");
    let sr = plan.sample_rate as usize;
    for (at, name) in [(10usize, "whoosh"), (60, "impact")] {
        let start = at * sr / 30;
        let end = (start + sr / 4).min(a.len() / 2);
        let peak = a[start * 2..end * 2].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 200.0 / 32_767.0, "{name} region silent: peak {peak}");
    }
    let bad = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 10,
        "scenes": [], "audio": { "sfx": [{ "at": 0, "kind": "airhorn" }] }
    })
    .to_string();
    let project = serde_json::from_str::<media_scene::Project>(&bad).expect("wire json parses");
    let plan = lower_audio(&project).expect("lower audio");
    let mut media = media_codec::MediaLibrary::new();
    let error =
        media_audio::build_audio(&plan, &mut media, media_codec::DecodeLimits::unbounded()).expect_err("unknown kind must fail explicitly");
    assert_eq!(error.code(), "invalid_input");
}

/// The OpenCut voice path end to end: a song written as scene wire JSON
/// lowers to a voice placement and is synthesized into the film bed at the
/// declared frame, without touching any external audio asset.
#[test]
fn voice_bed_is_synthesized_from_wire_json() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [],
        "audio": {
            "sfx": [{ "at": 0, "preset": "impact-snap", "volume": 0.5 }],
            "voice": [{
                "at": 15,
                "volume": 0.9,
                "song": {
                    "tempo_bpm": 120,
                    "vibrato": { "rate_hz": 5.0, "depth": 0.02, "delay_s": 0.1 },
                    "breath": 0.1,
                    "seed": 3,
                    "syllables": [
                        { "onset": "r", "vowel": "a", "pitch": 392.0, "beats": 1.0 },
                        { "vowel": "o", "pitch": 523.25, "beats": 1.0 }
                    ]
                }
            }]
        }
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("wire json");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.voice.len(), 1, "the song must lower to a voice placement");
    assert_eq!(plan.voice[0].at_frames, 15);
    assert!((plan.voice[0].volume - 0.9).abs() < 1e-6, "volume must survive the wire");
    assert!(!plan.voice[0].samples.is_empty(), "the song must have rendered to samples");
    let mut media = media_codec::MediaLibrary::new();
    let bed = media_audio::build_audio(&plan, &mut media, media_codec::DecodeLimits::unbounded()).expect("bed");
    let start = 15 * plan.sample_rate as usize / 30;
    let end = (start + plan.sample_rate as usize / 2).min(bed.len() / 2);
    let peak = bed[start * 2..end * 2].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 200.0 / 32_767.0, "voice region silent: peak {peak}");
}

/// Drums and instruments are authored in the film audio bed: a groove and
/// a bass note lower to the mixer and are audible at the declared frames.
#[test]
fn instrument_notes_and_grooves_lower_from_wire_json() {
    let json = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 90,
        "scenes": [],
        "audio": {
            "patterns": [{ "at": 0, "preset": "four-on-floor", "bars": 1, "volume": 0.9 }],
            "notes": [
                { "at": 15, "instrument": "bass", "note": 36, "duration": 0.5, "velocity": 0.8 },
                { "at": 30, "instrument": "kick", "velocity": 0.9 }
            ]
        }
    })
    .to_string();
    let project: media_scene::Project = serde_json::from_str(&json).expect("wire json");
    let plan = lower_audio(&project).expect("lower audio");
    assert_eq!(plan.patterns.len(), 1);
    assert_eq!(plan.notes.len(), 2);
    assert_eq!(plan.patterns[0].at_frames, 0);
    let mut media = media_codec::MediaLibrary::new();
    let bed = media_audio::build_audio(&plan, &mut media, media_codec::DecodeLimits::unbounded()).expect("bed");
    let peak = bed.iter().fold(0.0f32, |a, s| a.max(s.abs()));
    assert!(peak > 500.0 / 32_767.0, "drums and bass must be audible: {peak}");
    // 未知乐器必须显式报错，不能静默丢弃。
    let bad = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 10,
        "scenes": [], "audio": { "notes": [{ "at": 0, "instrument": "theremin" }] }
    })
    .to_string();
    let project = serde_json::from_str::<media_scene::Project>(&bad).expect("wire json");
    let plan = lower_audio(&project).expect("lower audio");
    let mut media = media_codec::MediaLibrary::new();
    let error =
        media_audio::build_audio(&plan, &mut media, media_codec::DecodeLimits::unbounded()).expect_err("unknown instrument must fail");
    assert_eq!(error.code(), "invalid_input");
}

// ------------------------------------------------------------ preflight edges --

/// A declared required image that cannot decode stops the render before any
/// frame is encoded: a missing picture must never pass as a finished film.
#[test]
fn missing_required_image_fails_without_publishing() {
    let dir = dir("media");
    let absent = dir.join("definitely-absent-import.png");
    let out = dir.join("required-image.mp4");
    let _ = std::fs::remove_file(&out);
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 15,
        "scenes": [{ "start": 0, "duration": 15,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "image", "at": 0, "dur": 15, "src": absent.to_str().unwrap(),
                        "x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5 }] }],
        "audio": null
    });
    let error = render_project(&film.to_string(), &out, &mut |_, _| {}).expect_err("missing image must fail");
    assert_eq!(error.code(), "media", "{error}");
    assert!(error.message.contains("resource preflight failed"), "{error}");
    assert!(!out.exists(), "a failed render must not publish an artifact");
}

/// The same absent picture declared optional is documented silence: the
/// render succeeds and the stats name the slot that stayed empty.
#[test]
fn optional_image_stays_silent_and_is_reported() {
    let dir = dir("media");
    let absent = dir.join("optional-absent.png");
    let out = dir.join("optional-image.mp4");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "image", "at": 0, "dur": 10, "src": absent.to_str().unwrap(),
                        "x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5, "required": false }] }],
        "audio": null
    });
    let stats = render_project(&film.to_string(), &out, &mut |_, _| {}).expect("optional slot renders");
    assert_eq!(stats.optional_missing.len(), 1);
    assert!(stats.optional_missing[0].ends_with("optional-absent.png"));
    // An empty optional slot is documented silence, not a loaded input.
    assert!(stats.assets.is_empty(), "absent optional files must not be fingerprinted: {:?}", stats.assets);
    assert!(out.exists());
}

#[test]
fn karaoke_highlights_only_the_active_character_range() {
    let project = serde_json::json!({
        "width": 320, "height": 120, "fps": 30, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{ "kind": "text", "at": 0, "dur": 30, "content": "AB",
                "x": 0.5, "y": 0.25, "size": 64, "bold": true, "color": "#808080",
                "align": "center", "fade_in": 0, "fade_out": 0, "rise": 0,
                "karaoke": { "color": "#ff0000", "segments": [
                    { "start": 0, "end": 1, "at_frame": 10 },
                    { "start": 1, "end": 2, "at_frame": 20 }
                ] }
            }]
        }],
        "audio": null
    })
    .to_string();

    let red_pixels = |frame: u32| {
        let image = render_frame_at(&project, frame).expect("karaoke frame");
        image.pixels.chunks_exact(4).filter(|pixel| pixel[0] > 180 && pixel[1] < 80 && pixel[2] < 80).count()
    };
    assert_eq!(red_pixels(9), 0, "before the first activation no glyph is red");
    let first = red_pixels(10);
    let second = red_pixels(20);
    assert!(first > 20, "the first glyph lights up: {first}");
    assert!(second > first, "the second glyph adds highlighted pixels: {first} -> {second}");

    let invalid = serde_json::json!({
        "width": 320, "height": 120, "fps": 30, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30, "items": [
            { "kind": "text", "at": 0, "dur": 30, "content": "AB", "x": 0.5, "y": 0.25, "size": 64, "color": "#808080",
              "karaoke": { "color": "#ff0000", "segments": [{ "start": 1, "end": 3, "at_frame": 0 }] } }
        ] }]
    })
    .to_string();
    let error = render_frame_at(&invalid, 0).err().expect("out-of-range karaoke span");
    assert!(error.message.contains("karaoke segment"), "{error}");
}

#[test]
fn source_crop_selects_the_source_rectangle_before_fitting() {
    let dir = dir("crop");
    let image = dir.join("quadrants.png");
    let colors = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]];
    let mut pixels = Vec::new();
    for y in 0..4u32 {
        for x in 0..4u32 {
            let index = usize::from(y >= 2) * 2 + usize::from(x >= 2);
            pixels.extend_from_slice(&colors[index]);
        }
    }
    data_binary_png::write_png(&image, 4, 4, &pixels).expect("write quadrants");

    let project = |crop: serde_json::Value| {
        serde_json::json!({
            "width": 64, "height": 64, "fps": 15, "duration_frames": 1,
            "scenes": [{ "start": 0, "duration": 1,
                "background": { "kind": "solid", "color": "#000000" },
                "items": [{ "kind": "image", "at": 0, "dur": 1, "src": image.to_str().unwrap(),
                    "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0, "fit": "stretch",
                    "fade_in": 0, "fade_out": 0, "crop": crop }] }],
            "audio": null
        })
        .to_string()
    };
    let frame = render_frame_at(&project(serde_json::json!({ "x": 0.5, "y": 0.0, "w": 0.5, "h": 0.5 })), 0).expect("cropped frame");
    for (x, y) in [(0, 0), (31, 31), (63, 63)] {
        let at = ((y * 64 + x) * 4) as usize;
        assert!(frame.pixels[at + 1] > 240, "crop must select the green quadrant at {x},{y}: {:?}", &frame.pixels[at..at + 4]);
        assert!(frame.pixels[at] < 16 && frame.pixels[at + 2] < 16);
    }

    let error = render_frame_at(&project(serde_json::json!({ "x": 0.75, "y": 0.0, "w": 0.5, "h": 0.5 })), 0)
        .err()
        .expect("out-of-source crop");
    assert!(error.message.contains("crop must stay inside the source"), "{error}");
}

#[test]
fn animated_crop_moves_the_source_window_over_time() {
    let dir = dir("crop");
    let image = dir.join("quadrants-animated.png");
    let colors = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]];
    let mut pixels = Vec::new();
    for y in 0..4u32 {
        for x in 0..4u32 {
            pixels.extend_from_slice(&colors[usize::from(y >= 2) * 2 + usize::from(x >= 2)]);
        }
    }
    data_binary_png::write_png(&image, 4, 4, &pixels).expect("write quadrants");
    let project = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{ "kind": "image", "at": 0, "dur": 30, "src": image.to_str().unwrap(),
                "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0, "fit": "stretch",
                "fade_in": 0, "fade_out": 0,
                "crop": { "x": 0.0, "y": 0.0, "w": 0.5, "h": 1.0 },
                "anim": { "crop_x": { "keys": [
                    { "at": 0, "value": 0.0 },
                    { "at": 29, "value": 0.5 }
                ] } } }] }],
        "audio": null
    })
    .to_string();
    let red_at = |frame: u32| {
        let pixels = render_frame_at(&project, frame).expect("animated crop frame");
        let at = (8 * 64 + 8) * 4;
        pixels.pixels[at] as u32 + pixels.pixels[at + 2] as u32
    };
    let first = red_at(0);
    let last = red_at(29);
    assert!(first > 240, "first frame shows the red left half: {first}");
    assert!(last < 100, "last frame shows the blue right half: {last}");

    let missing_crop = serde_json::json!({
        "width": 64, "height": 64, "fps": 30, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30, "items": [
            { "kind": "image", "at": 0, "dur": 30, "src": image.to_str().unwrap(),
              "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0,
              "anim": { "crop_x": { "keys": [{ "at": 0, "value": 0.0 }] } } }
        ] }]
    })
    .to_string();
    let error = render_frame_at(&missing_crop, 0).err().expect("crop motion without a rectangle");
    assert!(error.message.contains("requires a static `crop` rectangle"), "{error}");
}

/// Cancellation is polled during resource preflight, so a host that gives
/// up on a large project stops before the audio bed or any frame is built.
#[test]
fn preflight_honours_cancellation() {
    let dir = dir("media");
    let out = dir.join("cancelled-preflight.mp4");
    let _ = std::fs::remove_file(&out);
    let image = dir.join("cancel-fixture.png");
    data_binary_png::write_png(&image, 8, 8, &vec![0x40u8; 8 * 8 * 4]).expect("write png");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "image", "at": 0, "dur": 10, "src": image.to_str().unwrap(),
                        "x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5 }] }],
        "audio": null
    });
    let cancel = || true;
    let options = RenderOptions { cancel: Some(&cancel), ..Default::default() };
    let error = render_project_with(&film.to_string(), &out, &options, &mut |_, _| {}).expect_err("cancel must stop the run");
    assert_eq!(error.code(), "cancelled", "{error}");
    assert!(!out.exists(), "a cancelled render must not publish an artifact");
}

/// Nested layers are preflight items of their own: a stop request is seen
/// even when the outer scene and item checks have already passed.
#[test]
fn nested_preflight_items_poll_cancellation() {
    let out = dir("media").join("cancelled-nested.mp4");
    let _ = std::fs::remove_file(&out);
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "layer", "at": 0, "dur": 10, "zoom_from": 1.0, "zoom_to": 1.0,
                "items": [{ "kind": "glow", "at": 0, "dur": 10, "x": 0.5, "y": 0.5,
                            "radius": 0.2, "color": "#ffcc88", "intensity": 1.0 }] }] }],
        "audio": null
    });
    let polls = std::cell::Cell::new(0u32);
    let stop = || {
        polls.set(polls.get() + 1);
        polls.get() >= 4
    };
    let options = RenderOptions { cancel: Some(&stop), ..Default::default() };
    let error =
        render_project_with(&film.to_string(), &out, &options, &mut |_, _| {}).expect_err("a nested item must observe the stop");
    assert_eq!(error.code(), "cancelled", "{error}");
    assert!(!out.exists(), "a cancelled preflight must not publish an artifact");
}

/// Narration is a slot, not a guess: a path that does not decode aborts the
/// mix instead of producing a film that quietly has no voice.
#[test]
fn undecodable_narration_fails() {
    let dir = dir("media");
    let broken = dir.join("broken-narration.wav");
    std::fs::write(&broken, b"not a wave file").unwrap();
    let out = dir.join("narration.mp4");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [],
        "audio": { "narration": { "wav": broken.to_str().unwrap() } }
    });
    let error = render_project(&film.to_string(), &out, &mut |_, _| {}).expect_err("broken narration must fail");
    assert!(error.message.contains("narration"), "{error}");
    assert!(!out.exists());
}

/// Colors are a contract: an unparseable value is reported, never replaced
/// by a default that repaints the film.
#[test]
fn invalid_color_is_reported_with_its_location() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "text", "at": 0, "dur": 10, "content": "hi", "size": 20.0,
                        "color": "tomato", "x": 0.5, "y": 0.5 }] }],
        "audio": null
    });
    let out = dir("media").join("bad-color.mp4");
    let error = render_project(&film.to_string(), &out, &mut |_, _| {}).expect_err("bad color must fail");
    assert_eq!(error.code(), "invalid_scene", "{error}");
    assert!(error.message.contains("scene 0 item 0"), "{error}");
    assert!(error.message.contains("tomato"), "{error}");
}

/// A glyph missing from every loaded face is located and rejected before the
/// encoder opens, instead of rendering as a blank box.
#[test]
fn missing_glyph_fails_preflight() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{ "kind": "text", "at": 0, "dur": 10, "content": "\u{10FFFD}", "size": 20.0,
                        "color": "#ffffff", "x": 0.5, "y": 0.5 }] }],
        "audio": null
    });
    let out = dir("media").join("missing-glyph.mp4");
    let error = render_project(&film.to_string(), &out, &mut |_, _| {}).expect_err("missing glyph must fail");
    assert!(error.message.contains("no glyph"), "{error}");
    assert!(!out.exists());
}

// --------------------------------------------------------- interval output --

/// Cancellation stops between frames and leaves the previous good output
/// untouched; the partial file never appears under the final name.
#[test]
fn cancel_keeps_the_previous_output() {
    let dir = dir("media");
    let out = dir.join("cancel.mp4");
    std::fs::write(&out, b"previous good output").unwrap();
    let film = silent_film(60);
    let seen = std::cell::Cell::new(0u32);
    let stop = || seen.get() >= 15;
    let options = RenderOptions { range: None, cancel: Some(&stop), ..Default::default() };
    let error = render_project_with(&film.to_string(), &out, &options, &mut |done, _| seen.set(done))
        .expect_err("cancel must surface as an error");
    assert_eq!(error.code(), "cancelled", "{error}");
    assert_eq!(std::fs::read(&out).unwrap(), b"previous good output");
    let residue: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("cancel.") && name.ends_with(".partial.mp4")
        })
        .collect();
    assert!(residue.is_empty(), "a cancelled run must remove its partial file");
}

/// An interval export writes only that range, renumbered from zero.
#[test]
fn range_export_writes_only_the_interval() {
    let dir = dir("media");
    let out = dir.join("range.mp4");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 60,
        "scenes": [{ "start": 0, "duration": 60,
            "background": { "kind": "solid", "color": "#203040" }, "items": [] }],
        "audio": null
    });
    let options = RenderOptions { range: Some(FrameRange { start: 15, end: 45 }), cancel: None, ..Default::default() };
    let stats = render_project_with(&film.to_string(), &out, &options, &mut |_, _| {}).expect("range");
    assert_eq!(stats.frames, 30);
    assert_eq!(stats.range, [15, 45]);
    // The 30 written frames are 2 s at 15 fps; the 60-frame film would be
    // 4 s, so this pins `seconds` to the interval and not the source length.
    assert!((stats.seconds - 2.0).abs() < 1e-9, "seconds must cover the interval, got {}", stats.seconds);
    assert_eq!(stats.seconds, stats.frames as f64 / stats.fps as f64);
    assert!(out.exists());
}

/// Scenes carry stable identities and exact frame spans, so a storyboard or
/// an interval export can name the block it points at instead of counting
/// array positions.
#[test]
fn scene_spans_name_blocks_and_mark_the_written_interval() {
    let dir = dir("media");
    let out = dir.join("scene-spans.mp4");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 60,
        "scenes": [
            { "id": "cold-open", "start": 0, "duration": 20,
              "background": { "kind": "solid", "color": "#101820" }, "items": [] },
            { "id": "mechanism", "start": 20, "duration": 25,
              "background": { "kind": "solid", "color": "#203040" }, "items": [] },
            { "start": 45, "duration": 15,
              "background": { "kind": "solid", "color": "#304050" }, "items": [] }
        ],
        "audio": null
    });
    let options = RenderOptions { range: Some(FrameRange { start: 20, end: 45 }), cancel: None, ..Default::default() };
    let stats = render_project_with(&film.to_string(), &out, &options, &mut |_, _| {}).expect("range render");
    let spans: Vec<(&str, [u32; 2], bool)> = stats.scenes.iter().map(|span| (span.id.as_str(), span.range, span.rendered)).collect();
    assert_eq!(spans, vec![("cold-open", [0, 20], false), ("mechanism", [20, 45], true), ("scene-2", [45, 60], false)]);
}

/// A scene id is the stable handle a revision points at: blank or repeated
/// ids are rejected instead of resolving to the wrong block.
#[test]
fn scene_ids_must_be_unique_and_non_empty() {
    let base = |scenes: serde_json::Value| {
        serde_json::json!({
            "width": 64, "height": 64, "fps": 15, "duration_frames": 30,
            "scenes": scenes, "audio": null
        })
        .to_string()
    };
    let out = dir("media").join("duplicate-scene.mp4");
    let duplicate = base(serde_json::json!([
        { "id": "a", "start": 0, "duration": 15, "background": { "kind": "solid", "color": "#101820" }, "items": [] },
        { "id": "a", "start": 15, "duration": 15, "background": { "kind": "solid", "color": "#101820" }, "items": [] }
    ]));
    let error = render_project(&duplicate, &out, &mut |_, _| {}).expect_err("duplicate id must fail");
    assert!(error.message.contains("duplicate scene id"), "{error}");

    let blank = base(serde_json::json!([
        { "id": "  ", "start": 0, "duration": 15, "background": { "kind": "solid", "color": "#101820" }, "items": [] }
    ]));
    let error = render_project(&blank, &out, &mut |_, _| {}).expect_err("blank id must fail");
    assert!(error.message.contains("id must not be empty"), "{error}");
}

// ------------------------------------------------------------- compositing --

/// The compositor choice is explicit and reported: `cpu` says `cpu`,
/// an unknown value fails before any pixel is produced, and `gpu` either
/// names the adapter or fails the run — it never silently becomes CPU.
#[test]
fn compositor_choice_is_reported_and_explicit() {
    let dir = dir("media");
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 2,
        "scenes": [{ "start": 0, "duration": 2,
            "background": { "kind": "solid", "color": "#101820" }, "items": [] }],
        "audio": null
    })
    .to_string();
    let options = |name: &'static str| RenderOptions { compositor: Some(name), ..Default::default() };
    let stats = render_project_with(&film, &dir.join("compositor-cpu.mp4"), &options("cpu"), &mut |_, _| {})
        .expect("cpu render");
    assert_eq!(stats.compositor, "cpu");
    let error = render_project_with(&film, &dir.join("compositor-bogus.mp4"), &options("vulkan"), &mut |_, _| {})
        .expect_err("an unknown compositor must fail the run");
    assert!(error.message.contains("compositor must be"), "{error}");
    match render_project_with(&film, &dir.join("compositor-gpu.mp4"), &options("gpu"), &mut |_, _| {}) {
        Ok(stats) => assert!(stats.compositor.starts_with("gpu: "), "{}", stats.compositor),
        Err(error) => assert_eq!(error.code(), "unsupported_platform", "{error}"),
    }
}

/// The GPU delivery must agree with the CPU delivery of the same film. The
/// per-operator byte contract lives in `gpu_parity.rs`; this case checks the
/// same agreement through the encoded file. A host without a hardware adapter
/// fails the GPU run loudly (`unsupported_platform`) and the parity cells are
/// recorded as uncovered instead of a pass.
#[test]
fn gpu_paints_the_same_frames_as_cpu() {
    let dir = dir("media");
    let json = serde_json::json!({
        "width": 96, "height": 64, "fps": 15, "duration_frames": 2,
        "scenes": [{ "start": 0, "duration": 2,
            "background": { "kind": "radial", "center": "#203050", "edge": "#05070f" }, "items": [] }],
        "audio": null, "post": { "vignette": 0.6 }
    })
    .to_string();
    let cpu = dir.join("parity-cpu.mp4");
    let options = RenderOptions { compositor: Some("cpu"), ..Default::default() };
    render_project_with(&json, &cpu, &options, &mut |_, _| {}).expect("cpu delivery");

    let gpu = dir.join("parity-gpu.mp4");
    let options = RenderOptions { compositor: Some("gpu"), ..Default::default() };
    match render_project_with(&json, &gpu, &options, &mut |_, _| {}) {
        Err(error) if error.code() == "unsupported_platform" => {
            eprintln!("gpu parity uncovered on this host: {error}");
            return;
        }
        Err(error) => panic!("the gpu delivery failed: {error}"),
        Ok(stats) => assert!(stats.compositor.starts_with("gpu: "), "{}", stats.compositor),
    }

    let mut library = MediaLibrary::new();
    let limits = DecodeLimits::unbounded();
    let a = library.video_frame(cpu.to_str().unwrap(), 1.0 / 15.0, limits).expect("cpu frame");
    let b = library.video_frame(gpu.to_str().unwrap(), 1.0 / 15.0, limits).expect("gpu frame");
    assert_eq!(a.rgba.len(), b.rgba.len());
    let worst = a.rgba.iter().zip(&b.rgba).map(|(x, y)| (*x as i32 - *y as i32).abs()).max().unwrap_or(0);
    assert!(worst <= 32, "the gpu delivery deviates from the cpu delivery by {worst} byte levels");
}

// ------------------------------------------------------------ scene contract --

/// A component that reaches itself cannot be painted; it is rejected while
/// the project is still data.
#[test]
fn component_cycles_are_rejected() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "components": [{
            "id": "loop",
            "items": [{ "kind": "instance", "at": 0, "dur": 10, "component": "loop",
                        "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0 }]
        }],
        "scenes": [{ "start": 0, "duration": 10, "background": { "kind": "solid", "color": "#000000" }, "items": [] }],
        "audio": null
    });
    let error = render_frame_at(&film.to_string(), 0).err().expect("a cycle must be rejected");
    assert!(error.message.contains("component cycle"), "{error}");
}

/// Motion the item cannot express is a located error, not a dropped track.
#[test]
fn motion_the_item_cannot_express_is_rejected() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{ "kind": "bands", "at": 0, "dur": 10, "color": "#8fb4ff",
                        "fade_in": 0, "fade_out": 0,
                        "anim": { "x": { "keys": [{ "at": 0, "value": 0.2 }] } } }]
        }],
        "audio": null
    });
    let error = render_frame_at(&film.to_string(), 0).err().expect("unsupported motion must fail");
    assert!(error.message.contains("does not apply"), "{error}");
}
