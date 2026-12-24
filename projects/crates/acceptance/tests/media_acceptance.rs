//! Codec-dependent media acceptance suites.
//!
//! These suites reopen delivered artifacts through the platform decoder and
//! encoder, so they only run on Windows (Media Foundation). They pin the same
//! upstream revision as the facade and call the media crates directly: the
//! facade does not re-export the delivery, storyboard and traced-render
//! surfaces.

#![cfg(windows)]

use std::path::PathBuf;

use media_codec::{DecodeLimits, MediaLibrary};
use media_render::render::{BurnInCue, RenderOptions, preview_frame, render_project, render_project_with};
use media_render::storyboard::{StoryboardOptions, write_comparison, write_storyboard};
use media_scene::{Panel, PanelId, Production, Project, Shot, ShotId};

// ---------------------------------------------------------------- helpers --

/// Reads back a preview PNG through the same decoder used for imports.
fn preview_pixels(json: &str, frame: u32, name: &str) -> (u32, u32, Vec<u8>) {
    let dir = std::env::temp_dir().join("opencut-media-tests").join("preview");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join(name);
    let stats = preview_frame(json, frame, &out).expect("preview frame");
    let mut library = MediaLibrary::new();
    let bitmap = library.image(out.to_str().unwrap(), DecodeLimits::unbounded()).expect("decode png");
    assert_eq!((bitmap.width, bitmap.height), (stats.width, stats.height));
    (bitmap.width, bitmap.height, bitmap.rgba.clone())
}

/// Brightest column of a frame: the horizontal position of a white shape.
fn brightest_column(width: u32, height: u32, rgba: &[u8]) -> u32 {
    let mut best = (0u32, 0u32);
    for x in 0..width {
        let mut sum = 0u32;
        for y in 0..height {
            let i = ((y * width + x) as usize) * 4;
            sum += u32::from(rgba[i]) + u32::from(rgba[i + 1]) + u32::from(rgba[i + 2]);
        }
        if sum > best.1 {
            best = (x, sum);
        }
    }
    best.0
}

/// Renders a silent fixture film and returns the delivered path.
fn render_fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-delivery-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join(name);
    let film = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#203040" }, "items": [] }],
        "audio": null
    });
    render_project_with(&film.to_string(), &out, &RenderOptions::default(), &mut |_, _| {}).expect("render");
    out
}

/// A two-shot book over two scenes, shared by the storyboard suites.
fn storyboard_fixture() -> (String, Production) {
    let json = serde_json::json!({
        "width": 320, "height": 180, "fps": 30, "duration_frames": 120,
        "scenes": [
            { "id": "mechanism", "start": 0, "duration": 60,
              "background": { "kind": "solid", "color": "#101820" }, "items": [] },
            { "id": "spatial", "start": 60, "duration": 60,
              "background": { "kind": "solid", "color": "#203040" }, "items": [] }
        ],
        "audio": null
    })
    .to_string();
    let project: Project = serde_json::from_str(&json).expect("project");
    let mut production = Production::new(project);
    production.shots.push(Shot {
        id: ShotId::new("shot-mechanism").unwrap(),
        scene: "mechanism".to_owned(),
        locked: false,
        panels: vec![Panel {
            id: PanelId::new("panel-open").unwrap(),
            range: [0, 60],
            purpose: "show the request entering".to_owned(),
            composition: "node graph, left to right".to_owned(),
            dialogue: Some("先看请求怎么进来".to_owned()),
            camera: Some("push in 1.0 -> 1.2".to_owned()),
            sound: Some("typing starts".to_owned()),
            safe_area: Some([0.1, 0.1, 0.9, 0.85]),
            witness: Vec::new(),
            notes: Vec::new(),
        }],
    });
    production.shots.push(Shot {
        id: ShotId::new("shot-spatial").unwrap(),
        scene: "spatial".to_owned(),
        locked: false,
        panels: vec![Panel {
            id: PanelId::new("panel-room").unwrap(),
            range: [0, 30],
            purpose: "establish the room".to_owned(),
            composition: "wide, foreground props".to_owned(),
            dialogue: None,
            camera: None,
            sound: None,
            safe_area: None,
            witness: Vec::new(),
            notes: Vec::new(),
        }],
    });
    (json, production)
}

fn out_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-storyboard-tests");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ----------------------------------------------------------------- render --

/// A cue burned into the picture changes the delivered frames, and the
/// words come from the same resolved lines the subtitle exporter writes.
#[test]
fn a_burned_cue_is_part_of_the_delivered_frames() {
    let project = serde_json::json!({
        "width": 320, "height": 180, "fps": 15, "duration_frames": 15,
        "scenes": [{ "start": 0, "duration": 15,
            "background": { "kind": "solid", "color": "#101820" }, "items": [] }],
        "audio": null
    });
    let dir = std::env::temp_dir().join("opencut-burnin-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("plain.mp4");
    let burned = dir.join("burned.mp4");
    render_project(&project.to_string(), &plain, &mut |_, _| {}).expect("plain render");
    let cues = [BurnInCue { range: [0, 15], lines: vec!["先看请求".into(), "再看结果".into()], anchor: media_scene::CueAnchor::Bottom }];
    let options = RenderOptions { subtitles: Some(&cues), ..Default::default() };
    render_project_with(&project.to_string(), &burned, &options, &mut |_, _| {}).expect("burned render");

    let mut library = MediaLibrary::new();
    let plain_frame = library.video_frame(plain.to_str().unwrap(), 0.1, DecodeLimits::unbounded()).expect("plain frame");
    let burned_frame = library.video_frame(burned.to_str().unwrap(), 0.1, DecodeLimits::unbounded()).expect("burned frame");
    let band = |frame: &media_image::Bitmap| -> u64 {
        let start = frame.rgba.len() / 5 * 4;
        frame.rgba[start..].chunks_exact(4).map(|px| px[0] as u64 + px[1] as u64 + px[2] as u64).sum()
    };
    assert!(band(&burned_frame) > band(&plain_frame), "the burned cue raises the bottom band");
}

/// A declared lower third owns the bottom band, so the burned cue moves above
/// it and leaves the card untouched.
#[test]
fn a_lower_third_pushes_the_burned_cue_above_it() {
    let project = serde_json::json!({
        "width": 320, "height": 180, "fps": 15, "duration_frames": 15,
        "scenes": [{"id": "a", "start": 0, "duration": 15,
            "background": {"kind": "solid", "color": "#101820"},
            "items": [{"kind": "card", "at": 0, "dur": 15, "x": 0.5, "y": 0.86, "w": 0.8, "h": 0.2,
                       "title": "下三分之一"}]}],
        "audio": null
    });
    let parsed: Project = serde_json::from_value(project.clone()).unwrap();
    let production: Production = serde_json::from_value(serde_json::json!({
        "project": project,
        "shots": [{"id": "s1", "scene": "a"}],
        "cues": [{"id": "c1", "shot": "s1", "range": [0, 15], "text": "先看请求再看结果",
                  "timing": {"kind": "estimated"}}]
    })).unwrap();
    let style = media_scene::SubtitleStyle::default();
    let cues = media_scene::absolute_cues(&parsed, &production, &style).expect("cues");
    assert_eq!(cues[0].anchor, media_scene::CueAnchor::Top, "the lower third owns the bottom band");

    let dir = std::env::temp_dir().join("opencut-burnin-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("lower-third-plain.mp4");
    let burned = dir.join("lower-third-burned.mp4");
    render_project(&project.to_string(), &plain, &mut |_, _| {}).expect("plain render");
    let burned_cues =
        [BurnInCue { range: [0, 15], lines: cues[0].lines.clone(), anchor: cues[0].anchor }];
    let options = RenderOptions { subtitles: Some(&burned_cues), ..Default::default() };
    render_project_with(&project.to_string(), &burned, &options, &mut |_, _| {}).expect("burned render");

    let mut library = MediaLibrary::new();
    let plain_frame = library.video_frame(plain.to_str().unwrap(), 0.1, DecodeLimits::unbounded()).expect("plain frame");
    let burned_frame = library.video_frame(burned.to_str().unwrap(), 0.1, DecodeLimits::unbounded()).expect("burned frame");
    let rows = |frame: &media_image::Bitmap, from: usize, to: usize| -> u64 {
        let stride = frame.width as usize * 4;
        frame.rgba[stride * from..stride * to].chunks_exact(4).map(|px| px[0] as u64 + px[1] as u64 + px[2] as u64).sum()
    };
    assert_eq!(plain_frame.height, burned_frame.height);
    let top = (0, plain_frame.height as usize / 4);
    let bottom = (plain_frame.height as usize / 2, plain_frame.height as usize);
    let top_plain = rows(&plain_frame, top.0, top.1);
    let top_burned = rows(&burned_frame, top.0, top.1);
    let bottom_plain = rows(&plain_frame, bottom.0, bottom.1);
    let bottom_burned = rows(&burned_frame, bottom.0, bottom.1);
    assert!(top_burned > top_plain, "the cue paints the upper band");
    let drift = bottom_burned.abs_diff(bottom_plain);
    assert!(drift * 100 <= bottom_plain.max(1) * 5, "the lower third stays untouched: {drift} of {bottom_plain}");
}

/// A traced run records project shape, fonts, encoder facts and publishing,
/// and a rejected project becomes an explainable validation finding.
#[test]
fn traced_render_records_stages_and_classifies_failures() {
    use media_harness::{EventKind, FindingCode, analyze};

    let project = serde_json::json!({
        "width": 160, "height": 120, "fps": 10, "duration_frames": 10,
        "scenes": [{
            "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [{ "kind": "text", "at": 0, "dur": 10, "content": "MV", "size": 24.0,
                        "color": "#ffffff", "x": 0.5, "y": 0.5 }]
        }],
        "audio": null
    });
    let out = std::env::temp_dir().join("media-render-traced.mp4");
    let run = media_render::render::render_project_traced(&project.to_string(), &out, &Default::default(), &mut |_, _| {});
    let stats = run.result.expect("render succeeds");
    assert_eq!(stats.frames, 10);

    let has = |predicate: fn(&EventKind) -> bool| run.trace.events.iter().any(|event| predicate(&event.kind));
    assert!(has(|kind| matches!(kind, EventKind::ProjectLoaded { frames: 10, scenes: 1, .. })));
    assert!(has(|kind| matches!(kind, EventKind::FontResolved { .. })));
    assert!(has(|kind| matches!(kind, EventKind::EncodeOpened { frames: 10, .. })));
    assert!(has(|kind| matches!(kind, EventKind::Encoded { frames: 10, .. })));
    assert!(has(|kind| matches!(kind, EventKind::Published { .. })));
    let clean = analyze(&run.trace, &Default::default());
    // A host without a hardware adapter reports an explicit `gpu -> cpu`
    // degradation (ADR 0005). That is a documented, surfaced fallback and not
    // a silent pass; every other finding still fails this assertion.
    assert!(
        clean.iter().all(|finding| finding.code == FindingCode::Degradation),
        "a clean run only reports the surfaced GPU degradation: {clean:?}"
    );

    let rejected = media_render::render::render_project_traced("{}", &out, &Default::default(), &mut |_, _| {});
    assert!(rejected.result.is_err());
    let findings = analyze(&rejected.trace, &Default::default());
    assert!(
        findings.iter().any(|finding| finding.code == FindingCode::ValidationFailure),
        "rejected project must be explained: {findings:?}"
    );
}

/// Writes a PNG with our own encoder, imports it back through WIC and
/// checks that the pixels survive the round trip.
#[test]
fn imports_image_roundtrip() {
    let dir = std::env::temp_dir().join("opencut-media-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fixture.png");
    let (width, height) = (64u32, 48u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&[(x * 4) as u8, (y * 5) as u8, 0x40, 0xFF]);
        }
    }
    data_binary_png::write_png(&path, width, height, &pixels).expect("write png");

    let mut media = MediaLibrary::new();
    let bitmap = media.image(path.to_str().unwrap(), DecodeLimits::unbounded()).expect("decode png");
    assert_eq!((bitmap.width, bitmap.height), (width, height));
    // Row 1, column 3 should come back as encoded (allow 1 bit of slack).
    let i = (width + 3) as usize * 4;
    assert!((i32::from(bitmap.rgba[i]) - 12).abs() <= 2, "red {}", bitmap.rgba[i]);
    assert!((i32::from(bitmap.rgba[i + 1]) - 5).abs() <= 2, "green {}", bitmap.rgba[i + 1]);
    assert!((i32::from(bitmap.rgba[i + 2]) - 0x40).abs() <= 2, "blue {}", bitmap.rgba[i + 2]);
}

/// Renders a clip with this pipeline, imports it as media, and mixes an
/// audio file generated by our own WAV writer.
#[test]
fn imports_video_and_audio() {
    let dir = std::env::temp_dir().join("opencut-media-tests");
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Produce a source clip with OpenCut itself.
    let source = dir.join("source.mp4");
    let clip = serde_json::json!({
        "width": 160, "height": 120, "fps": 15, "duration_frames": 15,
        "scenes": [{ "start": 0, "duration": 15,
            "background": { "kind": "solid", "color": "#c02030" }, "items": [] }],
        "audio": null
    });
    render_project(&clip.to_string(), &source, &mut |_, _| {}).expect("source clip");

    // 1b. Decode the clip back and check the pixels, so a silent import
    // failure cannot pass as a green test.
    let mut library = MediaLibrary::new();
    let frame = library.video_frame(source.to_str().unwrap(), 0.1, DecodeLimits::unbounded()).expect("decode video frame");
    assert_eq!((frame.width, frame.height), (160, 120));
    // 取中心像素：暗角（post::Vignette）只压边缘角，中心保留源色，
    // 断言验证的是视频回环而不是暗角强度。
    let center = (80 * 160 + 60) * 4;
    assert!(frame.rgba[center] > 120 && frame.rgba[center + 1] < 100, "expected the red source, got {:?}", &frame.rgba[center..center + 4]);

    // 2. Write a short PCM16 WAV with our own writer.
    let wav = dir.join("tone.wav");
    let mut samples = Vec::new();
    for i in 0..media_types::SAMPLE_RATE as usize / 2 {
        let t = i as f64 / media_types::SAMPLE_RATE as f64;
        let value = ((t * 440.0 * std::f64::consts::TAU).sin() * 0.4 * i16::MAX as f64) as i16;
        samples.push(value);
        samples.push(value);
    }
    data_binary_wav::write_wav(wav.to_str().unwrap(), &samples, media_types::SAMPLE_RATE).expect("wav");

    // 3. Import both in a film.
    let film = serde_json::json!({
        "width": 320, "height": 240, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#05070f" },
            "items": [
                { "kind": "video", "at": 0, "dur": 30, "src": source.to_str().unwrap(),
                  "x": 0.5, "y": 0.5, "w": 0.6, "h": 0.6, "fit": "contain" },
                { "kind": "image", "at": 0, "dur": 30, "src": dir.join("fixture.png").to_str().unwrap(),
                  "x": 0.82, "y": 0.18, "w": 0.14, "h": 0.14, "fit": "cover", "radius": 12.0 }
            ]
        }],
        "audio": { "clips": [{ "src": wav.to_str().unwrap(), "at": 0, "volume": 0.8 }] }
    });
    let out = dir.join("imported.mp4");
    let stats = render_project(&film.to_string(), &out, &mut |_, _| {}).expect("render imports");
    assert_eq!(stats.frames, 30);
    assert!(stats.audio);
    // Every external file is fingerprinted from its bytes, so the artifact
    // stays traceable after the sources change on disk.
    let kinds: Vec<&str> = stats.assets.iter().map(|asset| asset.kind.as_str()).collect();
    assert!(kinds.contains(&"image") && kinds.contains(&"video") && kinds.contains(&"audio"), "kinds: {kinds:?}");
    for asset in &stats.assets {
        let bytes = std::fs::read(&asset.path).expect("fingerprinted file exists");
        assert_eq!(asset.bytes, bytes.len() as u64, "{}", asset.path);
        assert_eq!(asset.hash, media_types::digest(&bytes), "hash must match the bytes on disk: {}", asset.path);
    }
    assert!(std::fs::metadata(&out).unwrap().len() > 2_000);
}

/// Zero fades mean "no fade": the first frame already shows the text at full
/// opacity instead of the old forced one-frame ramp.
#[test]
fn zero_fade_in_is_not_forced_to_one_frame() {
    let render = |fade_in: u32| {
        let film = serde_json::json!({
            "width": 64, "height": 64, "fps": 15, "duration_frames": 6,
            "scenes": [{ "start": 0, "duration": 6,
                "background": { "kind": "solid", "color": "#000000" },
                "items": [{ "kind": "text", "at": 0, "dur": 6, "content": "OO", "size": 40.0,
                            "bold": true, "color": "#ffffff", "x": 0.5, "y": 0.4,
                            "fade_in": fade_in, "fade_out": 0 }] }],
            "audio": null
        });
        let out = std::env::temp_dir().join(format!("opencut-fade-{fade_in}.mp4"));
        render_project(&film.to_string(), &out, &mut |_, _| {}).expect("render");
        let mut library = MediaLibrary::new();
        let frame = library.video_frame(out.to_str().unwrap(), 0.0, DecodeLimits::unbounded()).expect("frame");
        frame.rgba.chunks(4).map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])).max().unwrap_or(0)
    };
    let sharp = render(0);
    let ramped = render(15);
    assert!(sharp > 300, "zero fade must paint the text on frame 0, got {sharp}");
    assert!(ramped < sharp / 3, "a long fade must still start dark: {ramped} vs {sharp}");
}

/// Vignette is opt-in: the same film keeps bright corners unless `post`
/// declares a strength.
#[test]
fn vignette_is_opt_in() {
    let dir = std::env::temp_dir().join("opencut-media-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let corner = |post: serde_json::Value, name: &str| {
        let film = serde_json::json!({
            "width": 64, "height": 64, "fps": 15, "duration_frames": 4,
            "scenes": [{ "start": 0, "duration": 4,
                "background": { "kind": "solid", "color": "#ffffff" }, "items": [] }],
            "audio": null,
            "post": post
        });
        let out = dir.join(name);
        render_project(&film.to_string(), &out, &mut |_, _| {}).expect("render");
        let mut library = MediaLibrary::new();
        let frame = library.video_frame(out.to_str().unwrap(), 0.0, DecodeLimits::unbounded()).expect("frame");
        u32::from(frame.rgba[0])
    };
    let plain = corner(serde_json::json!({}), "vignette-off.mp4");
    let dark = corner(serde_json::json!({ "vignette": 0.9 }), "vignette-on.mp4");
    assert!(plain > 200, "an undeclared vignette must leave the corner bright: {plain}");
    assert!(dark < plain, "a declared vignette must darken the corner: {dark} vs {plain}");
}

/// A position track moves a node across frames through the preview path.
#[test]
fn keyframed_position_moves_a_node() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{
                "kind": "shape", "shape": "rect", "at": 0, "dur": 30,
                "x": 0.1, "y": 0.5, "w": 0.06, "h": 0.06, "color": "#ffffff",
                "fade_in": 0, "fade_out": 0,
                "id": "mover",
                "anim": { "x": { "keys": [
                    { "at": 0, "value": 0.1 },
                    { "at": 29, "value": 0.9, "ease": "linear" }
                ] } }
            }]
        }],
        "audio": null
    });
    let json = film.to_string();
    let (w, h, early) = preview_pixels(&json, 2, "mover-early.png");
    let (_, _, late) = preview_pixels(&json, 27, "mover-late.png");
    let start = brightest_column(w, h, &early);
    let end = brightest_column(w, h, &late);
    assert!(start < 20, "the shape starts left, got column {start}");
    assert!(end > 44, "the shape ends right, got column {end}");
}

/// Following a path places the node along the path's length, not at its
/// declared `x`.
#[test]
fn follow_path_drives_position() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{
                "kind": "shape", "shape": "line", "at": 0, "dur": 30,
                "x": 0.5, "y": 0.5, "w": 0.08, "h": 0.0, "color": "#ffffff", "stroke": 6.0,
                "fade_in": 0, "fade_out": 0,
                "anim": {
                    "travel": { "keys": [
                        { "at": 0, "value": 0.0 },
                        { "at": 29, "value": 1.0, "ease": "linear" }
                    ] },
                    "follow": { "points": [[0.1, 0.5], [0.9, 0.5]] }
                }
            }]
        }],
        "audio": null
    });
    let json = film.to_string();
    let (w, h, early) = preview_pixels(&json, 1, "follow-early.png");
    let (_, _, late) = preview_pixels(&json, 28, "follow-late.png");
    assert!(brightest_column(w, h, &early) < 20, "follow starts at the path head");
    assert!(brightest_column(w, h, &late) > 44, "follow ends at the path tail");
}

/// A radial shape fills its `w` × `h` box: a wide, short `circle` paints out
/// to `w` horizontally and stops at `h` vertically, so the height is no
/// longer a silently discarded field.
#[test]
fn radial_shape_fills_both_axes() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 4,
        "scenes": [{ "start": 0, "duration": 4,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [{
                "kind": "shape", "shape": "circle", "at": 0, "dur": 4,
                "x": 0.5, "y": 0.5, "w": 0.8, "h": 0.2, "color": "#ffffff",
                "fade_in": 0, "fade_out": 0
            }]
        }],
        "audio": null
    });
    let (w, h, rgba) = preview_pixels(&film.to_string(), 1, "shape-ellipse.png");
    let lit = |x: u32, y: u32| u32::from(rgba[((y * w + x) * 4) as usize]);
    assert!(lit(w / 2 + 12, h / 2) > 200, "the horizontal radius reaches `w`");
    assert_eq!(lit(w / 2, h / 2 + 12), 0, "nothing is painted past `h / 2`");
}

/// One component definition, two instances: the definition is painted at
/// each placement instead of being copied into the film data.
#[test]
fn component_instances_reuse_one_definition() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 10,
        "components": [{
            "id": "dot",
            "items": [{ "kind": "shape", "shape": "rect", "at": 0, "dur": 10,
                        "x": 0.5, "y": 0.5, "w": 1.0, "h": 1.0, "color": "#ffffff",
                        "fade_in": 0, "fade_out": 0 }]
        }],
        "scenes": [{ "start": 0, "duration": 10,
            "background": { "kind": "solid", "color": "#000000" },
            "items": [
                { "kind": "instance", "at": 0, "dur": 10, "component": "dot",
                  "x": 0.25, "y": 0.5, "w": 0.2, "h": 0.2, "fade_in": 0, "fade_out": 0 },
                { "kind": "instance", "at": 0, "dur": 10, "component": "dot",
                  "x": 0.75, "y": 0.5, "w": 0.2, "h": 0.2, "fade_in": 0, "fade_out": 0 }
            ]
        }],
        "audio": null
    });
    let (w, h, rgba) = preview_pixels(&film.to_string(), 0, "instances.png");
    let bright = |x: f32| {
        let column = (x * w as f32) as u32;
        let middle = h / 2;
        let i = ((middle * w + column) as usize) * 4;
        u32::from(rgba[i]) + u32::from(rgba[i + 1]) + u32::from(rgba[i + 2])
    };
    assert!(bright(0.25) > 200, "left instance must paint its component");
    assert!(bright(0.75) > 200, "right instance must paint the same definition");
    assert!(bright(0.5) < 40, "the gap between placements stays empty");
}

/// A previewed frame and the exported frame come from the same painter: a
/// flat frame must agree within codec tolerance.
#[test]
fn preview_matches_the_exported_frame() {
    let film = serde_json::json!({
        "width": 64, "height": 64, "fps": 15, "duration_frames": 6,
        "scenes": [{ "start": 0, "duration": 6,
            "background": { "kind": "solid", "color": "#3060a0" }, "items": [] }],
        "audio": null
    });
    let json = film.to_string();
    let (_, _, preview) = preview_pixels(&json, 2, "identity.png");
    let out = std::env::temp_dir().join("opencut-media-tests").join("identity.mp4");
    render_project(&json, &out, &mut |_, _| {}).expect("render");
    let mut library = MediaLibrary::new();
    let exported = library.video_frame(out.to_str().unwrap(), 2.0 / 15.0, DecodeLimits::unbounded()).expect("frame");
    let middle = ((32 * 64 + 32) as usize) * 4;
    for channel in 0..3 {
        let a = i32::from(preview[middle + channel]);
        let b = i32::from(exported.rgba[middle + channel]);
        assert!((a - b).abs() <= 24, "channel {channel}: preview {a} vs export {b}");
    }
}

/// A chart reveals its series left to right: progress 0 paints no bars,
/// progress 1 paints them in the declared series color.
#[test]
fn chart_progress_reveals_the_series() {
    let film = |progress: f32| {
        serde_json::json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 30,
            "scenes": [{ "start": 0, "duration": 30,
                "background": { "kind": "solid", "color": "#05070f" },
                "items": [{
                    "kind": "chart", "at": 0, "dur": 30,
                    "x": 0.5, "y": 0.5, "w": 0.7, "h": 0.6,
                    "fade_in": 5, "fade_out": 5,
                    "domain": [0.0, 1.0],
                    "bars": [{ "values": [0.2, 0.5, 0.9], "color": "#7aa2ff" }],
                    "lines": [{ "points": [0.3, 0.4, 0.7], "color": "#e8b86d" }],
                    "axis": "#5d6f8c", "grid": "#22304c",
                    "y_ticks": [{ "value": 0.5, "label": "50" }],
                    "x_labels": ["a", "b", "c"],
                    "progress": progress
                }]
            }],
            "audio": null
        })
    };
    let count_blue = |pixels: &[u8]| pixels.chunks(4).filter(|p| p[0] == 0x7a && p[1] == 0xa2 && p[2] == 0xff).count();
    let (_, _, hidden) = preview_pixels(&film(0.0).to_string(), 15, "chart-progress-0.png");
    let (_, _, shown) = preview_pixels(&film(1.0).to_string(), 15, "chart-progress-1.png");
    assert_eq!(count_blue(&hidden), 0, "progress 0 must not paint the bars");
    assert!(count_blue(&shown) > 100, "progress 1 must paint the bars");
}

/// A callout draws its leader and anchor dot before fading the label in:
/// progress 0 paints nothing, progress 1 paints the declared leader color.
#[test]
fn callout_progress_reveals_leader_then_label() {
    let film = |progress: f32| {
        serde_json::json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 30,
            "scenes": [{ "start": 0, "duration": 30,
                "background": { "kind": "solid", "color": "#05070f" },
                "items": [{
                    "kind": "callout", "at": 0, "dur": 30,
                    "ax": 0.2, "ay": 0.7, "x": 0.65, "y": 0.3,
                    "text": "3.4x", "note": "vs baseline",
                    "size": 26.0, "color": "#e8b86d", "panel": "#132038",
                    "elbow": true, "progress": progress,
                    "fade_in": 0, "fade_out": 0
                }]
            }],
            "audio": null
        })
    };
    let count_leader = |pixels: &[u8]| pixels.chunks(4).filter(|p| p[0] == 0xe8 && p[1] == 0xb8 && p[2] == 0x6d).count();
    let (_, _, hidden) = preview_pixels(&film(0.0).to_string(), 15, "callout-progress-0.png");
    let (_, _, shown) = preview_pixels(&film(1.0).to_string(), 15, "callout-progress-1.png");
    assert_eq!(count_leader(&hidden), 0, "progress 0 must not paint the leader");
    assert!(count_leader(&shown) > 20, "progress 1 must paint the leader and anchor dot");
    assert_ne!(hidden, shown, "the two frames must differ");
}

/// An explicit supersample renders the world larger and downsamples it, so
/// an edge that lands between pixels gains intermediate values even when the
/// film has no camera asking for that buffer.
#[test]
fn supersample_softens_edges_without_a_camera() {
    let film = |ss: Option<f32>| {
        serde_json::json!({
            "width": 200, "height": 120, "fps": 30, "duration_frames": 1,
            "supersample": ss,
            "scenes": [{ "start": 0, "duration": 1,
                "background": { "kind": "solid", "color": "#000000" },
                "items": [{
                    "kind": "shape", "at": 0, "dur": 1, "shape": "line",
                    "x": 0.5, "y": 0.5, "w": 0.9, "h": 0.6,
                    "color": "#ffffff", "stroke": 2.0, "progress": 1.0,
                    "fade_in": 0, "fade_out": 0
                }]
            }],
            "audio": null
        })
    };
    let partial = |pixels: &[u8]| pixels.chunks(4).filter(|p| p[0] > 8 && p[0] < 247).count();
    let (_, _, plain) = preview_pixels(&film(None).to_string(), 0, "ss-1.png");
    let (_, _, richer) = preview_pixels(&film(Some(2.0)).to_string(), 0, "ss-2.png");
    assert!(partial(&plain) > 0, "a sloped stroke already feathers at 1x");
    assert!(partial(&richer) > partial(&plain), "supersampling must widen the feathered edge: {} vs {}", partial(&richer), partial(&plain));
}

// --------------------------------------------------- motion and transitions --

#[test]
fn a_transformed_item_moves_to_the_authored_position() {
    let base = serde_json::json!({
        "width": 320, "height": 180, "fps": 30, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30, "items": [
            { "kind": "shape", "at": 0, "dur": 30, "shape": "rect", "x": 0.2, "y": 0.5,
              "w": 0.1, "h": 0.1, "color": "#ffffff", "fade_in": 0, "fade_out": 0 }
        ] }], "audio": null
    });
    let mut transformed = base.clone();
    transformed["scenes"][0]["items"][0]["anim"] = serde_json::json!({
        "x": { "keys": [{ "at": 0, "value": 0.8 }] },
        "scale": { "keys": [{ "at": 0, "value": 1.0 }] }
    });
    let plain = preview_pixels(&base.to_string(), 10, "anchor-plain.png");
    let moved = preview_pixels(&transformed.to_string(), 10, "anchor-transform.png");
    let column_plain = brightest_column(plain.0, plain.1, &plain.2);
    let column_moved = brightest_column(moved.0, moved.1, &moved.2);
    assert!(column_plain < 90, "plain starts at x=0.2, got {column_plain}");
    assert!(column_moved > 230, "transformed item must move to x=0.8, got {column_moved}");
}

#[test]
fn a_counter_holds_its_final_value_after_the_count_window() {
    let project = serde_json::json!({
        "width": 320, "height": 180, "fps": 30, "duration_frames": 60,
        "scenes": [{ "start": 0, "duration": 60, "items": [
            { "kind": "counter", "at": 0, "dur": 60, "from": 0, "to": 1000,
              "count_dur": 15, "x": 0.5, "y": 0.4, "size": 48, "color": "#ffffff",
              "fade_in": 0, "fade_out": 0 }
        ] }], "audio": null
    });
    let early = preview_pixels(&project.to_string(), 20, "counter-hold-a.png");
    let late = preview_pixels(&project.to_string(), 55, "counter-hold-b.png");
    assert_eq!(early.2, late.2, "after count_dur the number must remain still");
}

#[test]
fn a_crossfade_carries_both_scenes_content_through_the_overlap() {
    let project = serde_json::json!({
        "width": 320, "height": 180, "fps": 30, "duration_frames": 90, "supersample": 1.5,
        "scenes": [
            { "id": "left", "start": 0, "duration": 60, "background": { "kind": "solid", "color": "#000000" },
              "items": [{ "kind": "shape", "at": 0, "dur": 60, "shape": "rect", "x": 0.2, "y": 0.5,
                "w": 0.18, "h": 0.5, "color": "#ff4040", "fade_in": 0, "fade_out": 0 }] },
            { "id": "right", "start": 30, "duration": 60, "background": { "kind": "solid", "color": "#000000" },
              "transition": { "kind": "crossfade", "frames": 30, "ease": "linear" },
              "items": [{ "kind": "shape", "at": 0, "dur": 60, "shape": "rect", "x": 0.8, "y": 0.5,
                "w": 0.18, "h": 0.5, "color": "#4080ff", "fade_in": 0, "fade_out": 0 }] }
        ], "audio": null
    });
    let (w, h, rgba) = preview_pixels(&project.to_string(), 45, "transition-mid.png");
    let sample = |x: u32, y: u32| {
        let i = ((y * w + x) as usize) * 4;
        (rgba[i], rgba[i + 1], rgba[i + 2])
    };
    let left = sample((0.2 * w as f32) as u32, h / 2);
    let right = sample((0.8 * w as f32) as u32, h / 2);
    assert!(left.0 > 60 && left.0 > left.2 * 2, "outgoing left content disappeared: {left:?}");
    assert!(right.2 > 60 && right.2 > right.0 * 2, "incoming right content disappeared: {right:?}");
}

// --------------------------------------------------------------- delivery --

/// A delivered file reopens with its real frame size, and a video-only file
/// reports the video track's own head-to-tail span instead of only the opening.
#[test]
fn a_delivered_file_reopens_with_its_real_frame_size() {
    let out = render_fixture("inspect-clean.mp4");
    let report = media_render::delivery::inspect_delivery(&out, 4, 44_100, None).expect("inspect");
    assert_eq!((report.width, report.height), (160, 90));
    assert_eq!(report.samples.len(), 4);
    assert!(report.audio.is_none(), "a film without audio has no track");
    let video = report.video.as_ref().expect("the video track was read back");
    assert!(video.span_seconds.is_some(), "the video track supplies its own span without relying on audio");
    assert!(report.span_seconds.is_some(), "the visual span is reported");
    let last = report.samples.last().expect("samples");
    assert!(last.seconds >= 1.9, "the tail is sampled, not only the opening: {:?}", report.samples);
    assert!(report.samples.iter().all(|sample| sample.mean_luma > 0.0), "the frames are decoded, not blank");
}

/// A held shot is named as a suspect instead of passing silently.
#[test]
fn a_static_scene_is_reported_as_frozen_instead_of_silently_passing() {
    let out = render_fixture("inspect-static.mp4");
    let report = media_render::delivery::inspect_delivery(&out, 4, 44_100, None).expect("inspect");
    assert!(!report.is_clean(), "a still scene is reported, not hidden");
    assert!(report.suspects.iter().any(|suspect| suspect.contains("byte-identical")), "{:?}", report.suspects);
}

/// A hard cut between samples is flagged with the stated threshold.
#[test]
fn a_large_luminance_step_between_samples_is_named_with_its_threshold() {
    let dir = std::env::temp_dir().join("opencut-delivery-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("inspect-jump.mp4");
    let film = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 30,
        "scenes": [
            { "start": 0, "duration": 15, "background": { "kind": "solid", "color": "#ffffff" }, "items": [] },
            { "start": 15, "duration": 15, "background": { "kind": "solid", "color": "#000000" }, "items": [] }
        ],
        "audio": null
    });
    render_project_with(&film.to_string(), &out, &RenderOptions::default(), &mut |_, _| {}).expect("render");

    let report = media_render::delivery::inspect_delivery(&out, 6, 44_100, None).expect("inspect");
    assert!(report.samples.iter().any(|sample| sample.jump > media_render::delivery::threshold::JUMP_LUMA), "{:?}", report.samples);
    assert!(report.suspects.iter().any(|suspect| suspect.contains("jumps") && suspect.contains("threshold")), "{:?}", report.suspects);
}

/// A silent track is reported against the stated threshold, and the declared
/// length is checked separately from decoding.
#[test]
fn a_silent_track_is_reported_against_the_stated_threshold() {
    let dir = std::env::temp_dir().join("opencut-delivery-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("silence.wav");
    let zeros = vec![0i16; media_types::SAMPLE_RATE as usize * 2];
    data_binary_wav::write_wav(wav.to_str().unwrap(), &zeros, media_types::SAMPLE_RATE).expect("wav");
    let out = dir.join("inspect-silent.mp4");
    let film = serde_json::json!({
        "width": 160, "height": 90, "fps": 15, "duration_frames": 30,
        "scenes": [{ "start": 0, "duration": 30,
            "background": { "kind": "solid", "color": "#203040" }, "items": [] }],
        "audio": { "clips": [{ "src": wav.to_str().unwrap(), "at": 0, "volume": 1.0 }] }
    });
    render_project_with(&film.to_string(), &out, &RenderOptions::default(), &mut |_, _| {}).expect("render");

    let report = media_render::delivery::inspect_delivery(&out, 4, media_types::SAMPLE_RATE, None).expect("inspect");
    assert!(report.audio.is_some(), "the silent track is still a track");
    assert!(report.span_seconds.is_some(), "the video track gives the samples a real span");
    assert!(report.suspects.iter().any(|suspect| suspect.contains("silence threshold")), "{:?}", report.suspects);

    // The declared length is a separate check from decoding: a short or
    // truncated delivery is named with both numbers, not guessed at.
    let measured = report.span_seconds.expect("measured span");
    let short = report.duration_suspect(measured + 1.0, 0.25).expect("a one-second mismatch is flagged");
    assert!(short.contains("delivered") && short.contains("tolerance"), "{short}");
    assert!(report.duration_suspect(measured, 0.25).is_none(), "a matching length is not flagged");
}

// -------------------------------------------------------------- storyboard --

/// Storyboard pages carry every panel with three key frames, and the page is
/// a real decodable image at the declared size.
#[test]
fn storyboard_pages_carry_every_panel_with_three_key_frames() {
    let (json, production) = storyboard_fixture();
    let dir = out_dir();
    let pages = write_storyboard(&json, &production, &dir, &StoryboardOptions::default()).expect("storyboard");

    assert_eq!(pages.len(), 1, "two panels fit on one page");
    assert_eq!(pages[0].cells.len(), 2);
    let cell = &pages[0].cells[0];
    assert_eq!(cell.shot, "shot-mechanism");
    assert_eq!(cell.panel, "panel-open");
    assert_eq!(cell.frames, vec![0, 30, 59], "first, middle and last frame of the panel");
    assert_eq!(cell.dialogue.as_deref(), Some("先看请求怎么进来"));

    // The second shot starts at frame 60, so its panel maps to 60..90.
    assert_eq!(pages[0].cells[1].frames, vec![60, 75, 89]);

    let mut library = MediaLibrary::new();
    let bitmap = library.image(&pages[0].path, DecodeLimits::unbounded()).expect("decode page");
    assert_eq!((bitmap.width, bitmap.height), (1600, 1200));
}

/// A comparison page renders both revisions with the same painter and the
/// same key frames.
#[test]
fn a_comparison_pair_renders_both_revisions() {
    let (json, production) = storyboard_fixture();
    let before = json.replacen("#101820", "#203040", 1);
    let out = out_dir().join("comparison.png");
    let page = write_comparison(&before, &json, &production, &out, &[], &StoryboardOptions::default()).expect("comparison");
    assert_eq!(page.panels, vec!["panel-open".to_owned(), "panel-room".to_owned()]);
    assert_eq!(page.frames, vec![0, 30, 59, 60, 75, 89], "every panel shows its first, middle and last frame");
    let mut library = MediaLibrary::new();
    let bitmap = library.image(&page.path, DecodeLimits::unbounded()).expect("decode comparison");
    assert_eq!((bitmap.width, bitmap.height), (1600, 1200));
}
