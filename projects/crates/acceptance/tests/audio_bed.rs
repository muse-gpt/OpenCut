//! Audio-bed acceptance suites moved down from `media.audio`.
//!
//! The cases drive `build_audio` / `build_audio_with` with explicit plans and
//! check the mixed bed. The upstream case reached into the private `clip_gain`
//! helper; the case below checks the same linear ramp through a constant WAV
//! placed with fade frames.

#![cfg(windows)]

use media_audio::{
    AudioPlan, BgmPlan, ClipPlacement, NotePlacement, PatternPlacement, PatternRequest, PatternTrackRequest, SfxPlacement, SfxRequest,
    build_audio, build_audio_with,
};
use media_codec::{DecodeLimits, MediaLibrary};
use media_types::TimeBase;

fn plan(sfx: Vec<SfxPlacement>) -> AudioPlan {
    AudioPlan {
        sample_rate: 44_100,
        channels: 2,
        time_base: TimeBase::from_fps(30),
        duration_frames: 120,
        bgm: None,
        narration: None,
        sfx,
        voice: Vec::new(),
        notes: Vec::new(),
        phrases: Vec::new(),
        patterns: Vec::new(),
        clips: Vec::new(),
    }
}

fn effect(family: &str, at_frames: u32, volume: f32) -> SfxPlacement {
    SfxPlacement { request: SfxRequest::family(family), at_frames, onset: None, volume }
}

#[test]
fn placed_effects_are_audible() {
    let bed = build_audio(&plan(vec![effect("whoosh", 10, 0.5)]), &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed");
    let start = 10 * 44_100 / 30;
    let region = &bed[start * 2..(start + 44_100 / 2) * 2];
    let peak = region.iter().fold(0.0f32, |a, s| a.max(s.abs()));
    assert!(peak > 100.0 / 32_767.0, "whoosh region too quiet: {peak}");
}

#[test]
fn same_kind_sounds_identical_at_any_position() {
    let a = build_audio(&plan(vec![effect("impact", 0, 0.5)]), &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed a");
    let b = build_audio(&plan(vec![effect("impact", 37, 0.5)]), &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed b");
    let start_b = 37 * 44_100 / 30;
    let len = 44_100 - 100;
    let region_a = &a[..len * 2];
    let region_b = &b[start_b * 2..(start_b + len) * 2];
    assert_eq!(region_a, region_b, "placement position must not change the sound");
}

fn clip(src: &str, required: bool) -> ClipPlacement {
    ClipPlacement {
        src: src.into(),
        at_frames: 0,
        duration_frames: None,
        offset_frames: 0,
        speed: 1.0,
        volume: 1.0,
        fade_in_frames: 0,
        fade_out_frames: 0,
        required,
    }
}

#[test]
fn required_clip_missing_file_fails_optional_stays_silent() {
    let absent = std::env::temp_dir().join("media-audio-absent-clip.wav");
    let path = absent.to_string_lossy().to_string();
    let mut media = MediaLibrary::new();
    let error = build_audio(
        &{
            let mut p = plan(Vec::new());
            p.clips = vec![clip(&path, true)];
            p
        },
        &mut media,
        DecodeLimits::unbounded(),
    )
    .expect_err("a declared contract slot must fail explicitly");
    assert_eq!(error.code(), "invalid_input");
    assert!(error.message.contains("required audio clip"), "{error}");
    let bed = build_audio(
        &{
            let mut p = plan(Vec::new());
            p.clips = vec![clip(&path, false)];
            p
        },
        &mut media,
        DecodeLimits::unbounded(),
    )
    .expect("reserved slot stays silent");
    assert!(bed.iter().all(|s| *s == 0.0), "optional missing clip must be silence");
}

/// A host stop is observed while the bed is still being synthesized, not
/// only after the whole film's audio has been built.
#[test]
fn cancelled_bed_stops_during_synthesis() {
    let mut p = plan(Vec::new());
    p.bgm = Some(BgmPlan { volume: 0.1, mood: "pad".into() });
    let polls = std::cell::Cell::new(0u32);
    let cancel = || {
        polls.set(polls.get() + 1);
        polls.get() > 1
    };
    let error = build_audio_with(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded(), &cancel).expect_err("cancel must stop the bed");
    assert_eq!(error.code(), "cancelled", "{error}");
}

#[test]
fn unknown_kind_is_an_explicit_error() {
    let error = build_audio(&plan(vec![effect("airhorn", 0, 0.5)]), &mut MediaLibrary::new(), DecodeLimits::unbounded())
        .expect_err("unknown kind must fail");
    assert_eq!(error.code(), "invalid_input");
    assert!(error.message.contains("airhorn"));
}

#[test]
fn preset_and_family_are_mutually_exclusive_and_presets_resolve() {
    let mut preset = effect("", 0, 0.5);
    preset.request = SfxRequest {
        path: Vec::new(),
        room: None,
        layers: None,
        material: None,
        family: None,
        preset: Some("impact-deep".into()),
        duration: None,
        pitch: None,
        brightness: None,
        intensity: None,
        pan: None,
        seed: None,
    };
    let spec = preset.request.resolve().expect("preset resolves");
    assert_eq!(spec.duration, 1.4, "preset owns its duration");
    assert_eq!(spec.seed, 31, "preset owns its seed");

    let mut both = preset.request.clone();
    both.family = Some("impact".into());
    let error = both.resolve().expect_err("both names is a contract violation");
    assert!(error.message.contains("not both"), "{error}");

    let unknown = SfxRequest { preset: Some("no-such-preset".into()), ..SfxRequest::family("impact") };
    let unknown = SfxRequest { family: None, ..unknown };
    let error = unknown.resolve().expect_err("unknown preset");
    assert!(error.message.contains("no-such-preset"), "{error}");
}

#[test]
fn overrides_apply_on_top_of_a_family_base() {
    let mut request = SfxRequest::family("tick");
    request.duration = Some(0.25);
    request.pitch = Some(2.0);
    request.pan = Some(-0.5);
    let spec = request.resolve().expect("override resolves");
    assert_eq!(spec.duration, 0.25);
    assert_eq!(spec.pitch, 2.0);
    assert_eq!(spec.pan, -0.5);
    // 越界覆盖必须在渲染前显式报错。
    request.duration = Some(0.001);
    assert_eq!(request.resolve().expect_err("out of range").code(), "invalid_input");
}

#[test]
fn placed_voice_is_audible_and_positioned() {
    let song = media_voice::VoiceSpec::new(vec![media_voice::Syllable {
        onset: None,
        vowel: media_voice::Vowel::A,
        coda: None,
        pitch: 330.0,
        beats: 1.0,
    }]);
    let samples = media_voice::render(&song, 44_100.0).expect("render voice");
    let mut p = plan(Vec::new());
    p.voice = vec![media_audio::VoicePlacement { samples, at_frames: 15, volume: 0.9 }];
    let bed = build_audio(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed");
    let start = 15 * 44_100 / 30;
    let region = &bed[start * 2..(start + 44_100 / 2) * 2];
    let peak = region.iter().fold(0.0f32, |a, s| a.max(s.abs()));
    assert!(peak > 200.0 / 32_767.0, "voice region too quiet: {peak}");
    assert!(bed[..start * 2].iter().all(|s| *s == 0.0), "nothing may sound before the placement");
}

#[test]
fn placed_instrument_notes_and_grooves_are_audible() {
    let mut p = plan(Vec::new());
    p.notes = vec![NotePlacement { request: media_audio::InstrumentRequest::named("kick"), at_frames: 0, onset: None, volume: 0.9 }];
    let bed = build_audio(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("note bed");
    let peak = bed[..44_100].iter().fold(0.0f32, |a, s| a.max(s.abs()));
    assert!(peak > 500.0 / 32_767.0, "kick too quiet: {peak}");

    let mut p = plan(Vec::new());
    p.patterns = vec![PatternPlacement {
        request: PatternRequest { preset: Some("four-on-floor".into()), bpm: None, bars: None, tracks: Vec::new() },
        at_frames: 0,
        volume: 0.9,
    }];
    let bed = build_audio(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("groove bed");
    let peak = bed.iter().fold(0.0f32, |a, s| a.max(s.abs()));
    assert!(peak > 500.0 / 32_767.0, "groove too quiet: {peak}");
}

#[test]
fn instrument_and_pattern_requests_reject_bad_input() {
    let mut request = media_audio::InstrumentRequest::named("theremin");
    assert_eq!(request.resolve().expect_err("unknown").code(), "invalid_input");
    request = media_audio::InstrumentRequest::named("bass");
    request.note = Some(10);
    assert_eq!(request.resolve().expect_err("note").code(), "invalid_input");
    request = media_audio::InstrumentRequest::named("kick");
    request.velocity = 2.0;
    assert_eq!(request.resolve().expect_err("velocity").code(), "invalid_input");

    let both = PatternRequest {
        preset: Some("rock".into()),
        bpm: None,
        bars: None,
        tracks: vec![PatternTrackRequest {
            instrument: "kick".into(),
            note: None,
            steps: vec![1.0; 16],
            tone: None,
            decay: None,
            pan: None,
        }],
    };
    assert!(both.resolve().expect_err("both").message.contains("not both"));

    let unknown = PatternRequest { preset: Some("polka".into()), bpm: None, bars: None, tracks: Vec::new() };
    assert!(unknown.resolve().expect_err("unknown preset").message.contains("polka"));

    let short = PatternRequest {
        preset: None,
        bpm: Some(120.0),
        bars: Some(2),
        tracks: vec![PatternTrackRequest {
            instrument: "kick".into(),
            note: None,
            steps: vec![1.0; 8],
            tone: None,
            decay: None,
            pan: None,
        }],
    };
    assert!(short.resolve().expect_err("step grid").message.contains("steps"));
}

#[test]
fn custom_groove_repeats_one_bar_step_lists() {
    let request = PatternRequest {
        preset: None,
        bpm: Some(120.0),
        bars: Some(2),
        tracks: vec![PatternTrackRequest {
            instrument: "kick".into(),
            note: None,
            steps: {
                let mut steps = vec![0.0; 16];
                steps[0] = 1.0;
                steps[8] = 0.8;
                steps
            },
            tone: None,
            decay: None,
            pan: None,
        }],
    };
    let pattern = request.resolve().expect("resolves");
    assert_eq!(pattern.total_steps(), 32);
    assert_eq!(pattern.tracks[0].steps.len(), 32);
    assert_eq!(pattern.tracks[0].steps[16], 1.0, "the bar repeats");
}

/// Speed is a source-clock operation: a rising ramp must be traversed twice as
/// fast at 2x and half as fast at 0.5x, including linear interpolation.
#[test]
fn clip_speed_resamples_the_source_clock() {
    let dir = std::env::temp_dir().join("opencut-clip-speed-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("ramp.wav");
    let samples: Vec<i16> = (0..4_000).flat_map(|i| [i * 8, 0]).collect();
    data_binary_wav::write_wav(wav.to_str().unwrap(), &samples, 44_100).expect("wav");
    let src = wav.to_string_lossy().to_string();

    let first_sample = |speed: f32| {
        let mut p = plan(Vec::new());
        p.clips = vec![ClipPlacement {
            src: src.clone(),
            at_frames: 0,
            duration_frames: Some(120),
            offset_frames: 0,
            speed,
            volume: 1.0,
            fade_in_frames: 0,
            fade_out_frames: 0,
            required: true,
        }];
        let bed = build_audio(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed");
        bed[2] * 32_767.0
    };

    let original = first_sample(1.0);
    let double = first_sample(2.0);
    let half = first_sample(0.5);
    assert!((original - 8.0).abs() <= 0.1, "source sample one: {original}");
    assert!((double - 16.0).abs() <= 0.1, "2x reads source sample two: {double}");
    assert!((half - 4.0).abs() <= 0.1, "0.5x interpolates samples zero and one: {half}");
}

/// A clip fades in and out linearly over the frames declared on the placement.
///
/// The upstream helper `clip_gain` is private; this case places a constant
/// PCM WAV and reads the mixed samples back, which is the delivered behaviour
/// the helper existed to describe.
#[test]
fn clip_fades_ramp_linearly() {
    let dir = std::env::temp_dir().join("opencut-clip-fade-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("constant.wav");
    let samples = vec![10_000i16; 44_100 * 2];
    data_binary_wav::write_wav(wav.to_str().unwrap(), &samples, 44_100).expect("wav");
    let src = wav.to_string_lossy().to_string();

    let bed = |fade_in: u32, fade_out: u32| {
        let mut p = plan(Vec::new());
        p.clips = vec![ClipPlacement {
            src: src.clone(),
            at_frames: 0,
            duration_frames: None,
            offset_frames: 0,
            speed: 1.0,
            volume: 1.0,
            fade_in_frames: fade_in,
            fade_out_frames: fade_out,
            required: true,
        }];
        build_audio(&p, &mut MediaLibrary::new(), DecodeLimits::unbounded()).expect("bed")
    };

    let flat = bed(0, 0);
    assert!((flat[0] - 10_000.0 / 32_767.0).abs() <= 2.0 / 32_767.0, "no fade keeps the source level: {}", flat[0]);

    let ramp_in = bed(100, 0);
    assert_eq!(ramp_in[0], 0.0, "the fade starts at silence");
    assert!((ramp_in[50 * 2] - 5_000.0 / 32_767.0).abs() <= 3.0 / 32_767.0, "halfway through the fade: {}", ramp_in[50 * 2]);
    assert!(
        (ramp_in[200 * 2] - 10_000.0 / 32_767.0).abs() <= 2.0 / 32_767.0,
        "past the fade the source is unscaled: {}",
        ramp_in[200 * 2]
    );

    let ramp_out = bed(0, 100);
    let last = 44_100 - 1;
    assert_eq!(ramp_out[last * 2], 0.0, "the last placed sample is silent");
    assert!(
        (ramp_out[(last - 50) * 2] - 5_000.0 / 32_767.0).abs() <= 3.0 / 32_767.0,
        "halfway out: {}",
        ramp_out[(last - 50) * 2]
    );
    assert!((ramp_out[0] - 10_000.0 / 32_767.0).abs() <= 2.0 / 32_767.0, "before the fade out the source is unscaled: {}", ramp_out[0]);

    // A fade longer than the region never reaches unity on that side.
    let long = bed(200_000, 0);
    assert!(
        (0.0..=3.0 / 32_767.0).contains(&long[50 * 2]),
        "a 200k fade leaves sample 50 near silence: {}",
        long[50 * 2]
    );
}
