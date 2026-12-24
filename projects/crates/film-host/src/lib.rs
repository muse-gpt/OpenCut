//! Shared film host adapters. Each product registers these callbacks in its
//! own addon alongside its local commands. Rendering stays in the media core.
#![deny(missing_docs)]

use media::render::{FrameRange, RenderOptions, RenderStats};
use serde_json::json;
use wae::{CallContext, Env, Error, JsValue, Result};

/// Node-API ABI revision shared by both product bindings.
///
/// Bump when the required entry names, their wire shapes, or the provenance /
/// capabilities contract changes. A loader rejects a binary whose reported
/// revision differs from the revision the host was compiled against, so a stale
/// sidecar can never masquerade as the current binding.
pub const ABI_REVISION: u32 = 1;

/// Shared film entry names registered by [`register_film_module!`].
///
/// Product-specific entries (`version`, `build`, `capabilities`, …) are listed
/// separately by each napi crate; this is the common surface the two bindings
/// share through this crate.
pub const SHARED_ENTRIES: &[&str] = &[
    "projectAccents",
    "projectNarration",
    "alignCues",
    "alignKaraoke",
    "renderProject",
    "monitorTracks",
    "renderAudio",
    "openAudioAudition",
    "prepareAudioAuditionSeekIndex",
    "readAudioAudition",
    "closeAudioAudition",
    "previewFrame",
    "validateProduction",
    "planTasks",
    "assetDigest",
    "writeStoryboard",
    "writeContactSheet",
    "inspectDelivery",
    "checkArchive",
    "lookupFrame",
    "writeSeams",
    "writeSceneOverview",
    "renderWithSubtitles",
    "writeComparison",
    "writeChapters",
    "reviseCue",
    "exportSubtitles",
    "writeTimeline",
    "writeCoverCandidates",
    "writeMotionPreview",
    "previewRange",
];

/// Identity manifest the loader checks before first use: ABI revision, brand
/// and the shared entry names. Product crates merge their own entries on top.
pub fn identity_manifest(brand: &str) -> serde_json::Value {
    json!({
        "brand": brand,
        "abiRevision": ABI_REVISION,
        "entries": SHARED_ENTRIES,
    })
}

/**
 * Shared codec and GPU facts probed once for both product hosts.
 *
 * The probe lives in the neutral media tree, so the two bindings report the
 * same vocabulary: a `false` codec or an unavailable GPU means the matching
 * entry point refuses, not that it writes an empty artifact.
 */
pub fn common_codec_gpu() -> serde_json::Value {
    let codec = media::codec::Capabilities::of_current_platform();
    let gpu = media::gpu_compositor::probe_gpu();
    json!({
        "codec": {
            "imageDecode": codec.image_decode,
            "videoDecode": codec.video_decode,
            "audioDecode": codec.audio_decode,
            "h264Encode": codec.h264_encode,
            "aacEncode": codec.aac_encode,
            "portableEncode": codec.portable_encode,
        },
        "gpu": {
            "status": match gpu.status {
                media::gpu_compositor::GpuStatus::Available => "available",
                media::gpu_compositor::GpuStatus::Unavailable => "unavailable",
                media::gpu_compositor::GpuStatus::Disabled => "disabled",
            },
            "preferred": match gpu.preferred {
                media::gpu_compositor::CompositorKind::Gpu => "gpu",
                media::gpu_compositor::CompositorKind::Cpu => "cpu",
            },
            "adapterName": gpu.adapter_name,
            "backend": gpu.backend,
        },
    })
}

/// Project speech timing and audio splits through the shared narration clock.
///
/// Argument: `{ words, at?, fps, rationalFps?, pauses? }`. The answer carries
/// placed words `{ text, range }`; cues, karaoke and picture actions consume
/// these ranges instead of projecting the measured milliseconds again. The
/// integer `fps` is only a display hint and a fallback when no rational base is
/// declared.
pub fn project_narration(ctx: CallContext) -> Result<JsValue> {
    use media::audio::narration::{Pause, project};
    let input = ctx.args().first().ok_or_else(|| Error::new("missing narration"))?.as_string()?;
    let value: serde_json::Value = serde_json::from_str(&input).map_err(|e| Error::new(format!("invalid narration: {e}")))?;
    let object = value.as_object().ok_or_else(|| Error::new("invalid_input: narration needs an object"))?;
    for key in object.keys() {
        if !["words", "at", "fps", "rational_fps", "pauses"].contains(&key.as_str()) {
            return Err(Error::new(format!("invalid_input: unknown narration member `{key}`")));
        }
    }
    let words: Vec<media::voice::WordTiming> = serde_json::from_value(object.get("words").cloned().unwrap_or_default())
        .map_err(|e| Error::new(format!("invalid narration words: {e}")))?;
    let at = object.get("at").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    let fps = object.get("fps").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    let pauses: Vec<Pause> = serde_json::from_value(object.get("pauses").cloned().unwrap_or_else(|| serde_json::json!([])))
        .map_err(|e| Error::new(format!("invalid narration pauses: {e}")))?;
    let base = alignment_time_base(fps, wire_rational_fps(object)?)?;
    let plan = project(&words, base, at, &pauses).map_err(core_error)?;
    json_to_js(ctx.env(), &json!(plan))
}

/// Project a batch of musical positions using the shared performance clock.
///
/// Argument: `{ tempo, phase?, accents, fps, rationalFps?, rate? }`. Beat
/// projections land on the exact rational picture clock, never on the integer
/// hint, so cue frames agree with subtitle and narration frames.
pub fn project_accents(ctx: CallContext) -> Result<JsValue> {
    use media::audio::clock::{Accent, Tempo, project_accents};
    let input = ctx.args().first().ok_or_else(|| Error::new("missing score"))?.as_string()?;
    let value: serde_json::Value = serde_json::from_str(&input).map_err(|e| Error::new(format!("invalid score: {e}")))?;
    let object = value.as_object().ok_or_else(|| Error::new("invalid_input: score needs an object"))?;
    for key in object.keys() {
        if !["tempo", "phase", "accents", "fps", "rational_fps", "rate"].contains(&key.as_str()) {
            return Err(Error::new(format!("invalid_input: unknown score member `{key}`")));
        }
    }
    let tempo: Vec<Tempo> = serde_json::from_value(object.get("tempo").cloned().unwrap_or_default())
        .map_err(|e| Error::new(format!("invalid tempo: {e}")))?;
    let phase = object.get("phase").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let accents: Vec<Accent> = serde_json::from_value(object.get("accents").cloned().unwrap_or_default())
        .map_err(|e| Error::new(format!("invalid accents: {e}")))?;
    let fps = object.get("fps").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    let rate = object.get("rate").and_then(serde_json::Value::as_u64).unwrap_or(44100) as u32;
    let base = alignment_time_base(fps, wire_rational_fps(object)?)?;
    let timings = project_accents(&tempo, phase, &accents, base, rate).map_err(core_error)?;
    json_to_js(ctx.env(), &json!(timings))
}

/// Time base shared by line breaking and karaoke: whole fps or an exact rational.
fn alignment_time_base(fps: u32, rational: Option<(u32, u32)>) -> Result<media::types::TimeBase> {
    // A project that declares only the exact rate keeps one clock: the integer
    // field is the same rate and a contradiction is rejected upstream.
    match rational {
        Some((numerator, denominator)) => media::types::TimeBase::rational(numerator, denominator)
            .ok_or_else(|| Error::new("invalid_input: rational time base needs non-zero parts")),
        None if fps == 0 => Err(Error::new("invalid_input: alignment needs a positive fps")),
        None => Ok(media::types::TimeBase::from_fps(fps)),
    }
}

/// Read the optional `rational_fps` member of a wire object.
///
/// `toWire` names the parts the way the scene IR does; a raw caller may still
/// pass the compact pair.
fn wire_rational_fps(object: &serde_json::Map<String, serde_json::Value>) -> Result<Option<(u32, u32)>> {
    let Some(value) = object.get("rational_fps").filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let parts = match value {
        serde_json::Value::Array(items) if items.len() == 2 => Some((items[0].clone(), items[1].clone())),
        serde_json::Value::Object(map) => map.get("numerator").cloned().zip(map.get("denominator").cloned()),
        _ => None,
    };
    let Some((numerator, denominator)) = parts
    else {
        return Err(Error::new("invalid_input: `rational_fps` must be `[numerator, denominator]` or `{ numerator, denominator }`"));
    };
    let part = |value: &serde_json::Value| -> Result<u32> {
        value.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| Error::new("invalid_input: `rational_fps` parts must be unsigned integers"))
    };
    Ok(Some((part(&numerator)?, part(&denominator)?)))
}

/// Subtitle layout from the author surface, defaulting to the shared `SubtitleStyle`.
fn alignment_style(request: &AlignRequest) -> media::scene::subtitle::SubtitleStyle {
    let default = media::scene::subtitle::SubtitleStyle::default();
    media::scene::subtitle::SubtitleStyle {
        max_chars: request.max_chars.unwrap_or(default.max_chars),
        max_lines: request.max_lines.unwrap_or(default.max_lines),
        min_frames: request.min_frames.unwrap_or(default.min_frames),
        max_cps: request.max_cps.unwrap_or(default.max_cps),
        avoid: request.avoid.unwrap_or(default.avoid),
    }
}

/// Keys an alignment request may carry, in the wire spelling `toWire` produces.
const ALIGN_KEYS: &[&str] = &[
    "words",
    "fps",
    "rational_fps",
    "max_chars",
    "max_lines",
    "min_frames",
    "max_cps",
    "avoid",
    "gap_ms",
    "content",
    "color",
];

/// One alignment request: already placed words plus the project clock.
///
/// `film-host` keeps `serde_json` only, so the request is read field by field:
/// a misspelt member is an error instead of a silently defaulted limit.
struct AlignRequest {
    words: Vec<media::voice::PlacedWord>,
    fps: u32,
    rational_fps: Option<(u32, u32)>,
    max_chars: Option<usize>,
    max_lines: Option<usize>,
    min_frames: Option<u32>,
    max_cps: Option<f32>,
    avoid: Option<bool>,
    /// A frame gap at or above this many milliseconds starts a new cue.
    gap_ms: Option<u64>,
    content: Option<String>,
    color: Option<String>,
}

impl AlignRequest {
    fn parse(input: &str) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_str(input).map_err(|e| Error::new(format!("invalid alignment: {e}")))?;
        let object = value.as_object().ok_or_else(|| Error::new("invalid_input: alignment needs an object"))?;
        for key in object.keys() {
            if !ALIGN_KEYS.contains(&key.as_str()) {
                return Err(Error::new(format!("invalid_input: unknown alignment member `{key}`")));
            }
        }
        let words = object.get("words").ok_or_else(|| Error::new("invalid_input: alignment needs `words`"))?;
        let words: Vec<media::voice::PlacedWord> =
            serde_json::from_value(words.clone()).map_err(|e| Error::new(format!("invalid alignment words: {e}")))?;
        let count = |key: &str| -> Result<Option<usize>> {
            match object.get(key) {
                None | Some(serde_json::Value::Null) => Ok(None),
                Some(value) => value.as_u64().map(|n| Some(n as usize)).ok_or_else(|| Error::new(format!("invalid_input: `{key}` must be a non-negative integer"))),
            }
        };
        let number = |key: &str| -> Result<Option<u32>> {
            match object.get(key) {
                None | Some(serde_json::Value::Null) => Ok(None),
                Some(value) => value
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .map(Some)
                    .ok_or_else(|| Error::new(format!("invalid_input: `{key}` must fit in an unsigned 32-bit frame count"))),
            }
        };
        let rational = wire_rational_fps(object)?;
        Ok(Self {
            words,
            fps: number("fps")?.unwrap_or(0),
            rational_fps: rational,
            max_chars: count("max_chars")?,
            max_lines: count("max_lines")?,
            min_frames: number("min_frames")?,
            max_cps: match object.get("max_cps") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_f64().ok_or_else(|| Error::new("invalid_input: `max_cps` must be a number"))? as f32),
            },
            avoid: match object.get("avoid") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_bool().ok_or_else(|| Error::new("invalid_input: `avoid` must be a boolean"))?),
            },
            gap_ms: match object.get("gap_ms") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_u64().ok_or_else(|| Error::new("invalid_input: `gap_ms` must be a non-negative integer"))?),
            },
            content: match object.get("content") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_str().ok_or_else(|| Error::new("invalid_input: `content` must be a string"))?.to_owned()),
            },
            color: match object.get("color") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_str().ok_or_else(|| Error::new("invalid_input: `color` must be a string"))?.to_owned()),
            },
        })
    }

    fn time_base(&self) -> Result<media::types::TimeBase> {
        alignment_time_base(self.fps, self.rational_fps)
    }
}

/// Break placed word ranges into subtitle lines in absolute project frames.
///
/// Argument: `{ words, fps, rationalFps?, maxChars?, maxLines?, minFrames?,
/// maxCps?, avoid?, gapMs? }`, where `words` are the `{ text, range }` records
/// answered by `projectNarration`. Returns `{ cues: [{ range, lines, text }] }`.
/// A word is never cut: breaks only follow a placed pause or the character
/// budget, and wrapping plus the reading limits reuse the export rules.
pub fn align_cues(ctx: CallContext) -> Result<JsValue> {
    use media::scene::subtitle::align_cues_placed;
    let input = ctx.args().first().ok_or_else(|| Error::new("missing alignment"))?.as_string()?;
    let request = AlignRequest::parse(&input)?;
    let style = alignment_style(&request);
    let cues = align_cues_placed(&request.words, request.time_base()?, &style, request.gap_ms.unwrap_or(300))
        .map_err(core_error)?;
    json_to_js(ctx.env(), &json!({ "cues": cues }))
}

/// Map placed word ranges onto the highlight ranges `text({ karaoke })` takes.
///
/// Argument: `{ content, words, color }`, where `words` are the `{ text, range }`
/// records answered by `projectNarration`. Returns
/// `{ color, segments: [{ start, end, atFrame }] }`: `start`/`end` are Unicode
/// scalar indices into the content and `atFrame` is the placed frame range start.
pub fn align_karaoke(ctx: CallContext) -> Result<JsValue> {
    use media::scene::subtitle::align_karaoke_placed;
    let input = ctx.args().first().ok_or_else(|| Error::new("missing karaoke request"))?.as_string()?;
    let request = AlignRequest::parse(&input)?;
    let content = request.content.as_deref().ok_or_else(|| Error::new("invalid_input: karaoke needs `content`"))?;
    let color = request.color.as_deref().ok_or_else(|| Error::new("invalid_input: karaoke needs `color`"))?;
    let spec = align_karaoke_placed(content, &request.words, color).map_err(core_error)?;
    let segments: Vec<serde_json::Value> = spec
        .segments
        .iter()
        .map(|segment| json!({ "start": segment.start, "end": segment.end, "atFrame": segment.at_frame }))
        .collect();
    json_to_js(ctx.env(), &json!({ "color": spec.color, "segments": segments }))
}

/// Render a project JSON string into an MP4 file.
///
/// Argument: `{ project, out, startFrame?, endFrame?, cancelFile?, audioCodec? }`.
/// Returns render statistics. `startFrame`/`endFrame` select a half-open frame
/// range that is renumbered from zero. `cancelFile` is a path polled between
/// frames: creating that file stops the run with a `cancelled` error and
/// publishes nothing, leaving any previous output intact. `audioCodec` names a
/// required codec (`aac`, `flac`): when the machine cannot provide it the run
/// fails instead of delivering a different one. Rendering is synchronous on
/// the calling thread, so cancellation is driven from outside this process.
pub fn render_project(ctx: CallContext) -> Result<JsValue> {
    render_output(ctx, false)
}

/// Inspect track identities without synthesizing the bed.
pub fn monitor_tracks(ctx: CallContext) -> Result<JsValue> {
    let project = ctx.args().first().ok_or_else(|| Error::new("missing project"))?.as_string()?;
    let tracks = media::render::monitor_tracks(&project).map_err(core_error)?;
    json_to_js(ctx.env(), &json!(tracks))
}

/// Write a monitored mix as stereo float WAV and return its waveform.
pub fn render_audio(ctx: CallContext) -> Result<JsValue> {
    render_output(ctx, true)
}

#[derive(Default)]
struct Auditions {
    next: u32,
    sessions: std::collections::BTreeMap<u32, media::render::AudioAuditionSession>,
}

thread_local! {
    static AUDITIONS: std::cell::RefCell<Auditions> = std::cell::RefCell::new(Auditions::default());
}

/// Open a pre-mastering audition for a fixed project and track selection.
/// The handle belongs to this addon thread and must be explicitly closed.
pub fn open_audio_audition(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx.args().first().copied().ok_or_else(|| Error::new("missing audition options"))?;
    let project = arg.get_named("project")?.as_string()?;
    let selection = optional_string(arg, "selection")?.unwrap_or_else(|| "{}".to_owned());
    let selection = serde_json::from_str(&selection).map_err(|e| Error::new(format!("invalid audio selection: {e}")))?;
    AUDITIONS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.sessions.len() >= 8 {
            return Err(Error::new("too many audio auditions; close an existing handle"));
        }
        let id = slot.next.checked_add(1).ok_or_else(|| Error::new("audition handles exhausted"))?;
        let session = media::render::open_audio_audition_default(&project, &selection).map_err(core_error)?;
        let result = json_to_js(ctx.env(), &json!({"session": id, "sampleRate": session.sample_rate()}))?;
        slot.next = id;
        slot.sessions.insert(id, session);
        Ok(result)
    })
}

/// Prepare bounded history replay for an existing pre-mastering audition.
pub fn prepare_audio_audition_seek_index(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx.args().first().copied().ok_or_else(|| Error::new("missing audition options"))?;
    let id = optional_u32(arg, "session")?.ok_or_else(|| Error::new("missing audition session"))?;
    let stride = optional_u32(arg, "strideFrames")?.and_then(|n| std::num::NonZeroUsize::new(n as usize))
        .ok_or_else(|| Error::new("strideFrames must be a positive sample frame count"))?;
    let cancel_file = optional_string(arg, "cancelFile")?;
    let cancel = || cancel_file.as_ref().is_some_and(|p| std::path::Path::new(p).exists());
    let report = AUDITIONS.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.sessions.get_mut(&id).ok_or_else(|| Error::new("unknown audio audition session"))?;
        session.prepare_seek_index(stride, &cancel).map_err(core_error)
    })?;
    json_to_js(ctx.env(), &json!({"checkpoints": report.checkpoints,
        "processedFrames": report.processed_frames, "maxHistoryFrames": report.max_history_frames}))
}

/// Write a frame interval from an open audition, with waveform and work report.
pub fn read_audio_audition(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx.args().first().copied().ok_or_else(|| Error::new("missing audition options"))?;
    let id = optional_u32(arg, "session")?.ok_or_else(|| Error::new("missing audition session"))?;
    let start = optional_u32(arg, "startFrame")?.ok_or_else(|| Error::new("missing startFrame"))?;
    let end = optional_u32(arg, "endFrame")?.ok_or_else(|| Error::new("missing endFrame"))?;
    let out = arg.get_named("out")?.as_string()?;
    let cancel_file = optional_string(arg, "cancelFile")?;
    let cancel = || cancel_file.as_ref().is_some_and(|p| std::path::Path::new(p).exists());
    let (preview, processed, max_block_frames) = AUDITIONS.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.sessions.get_mut(&id).ok_or_else(|| Error::new("unknown audio audition session"))?;
        session.write_wav(FrameRange { start, end }, std::path::Path::new(&out), &cancel).map_err(core_error)
    })?;
    json_to_js(ctx.env(), &json!({"preview": preview, "processedStart": processed.start,
        "processedEnd": processed.end, "maxBlockFrames": max_block_frames}))
}

/// Release a previously opened audition and its cached assets.
pub fn close_audio_audition(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx.args().first().copied().ok_or_else(|| Error::new("missing audition options"))?;
    let id = optional_u32(arg, "session")?.ok_or_else(|| Error::new("missing audition session"))?;
    let closed = AUDITIONS.with(|slot| slot.borrow_mut().sessions.remove(&id).is_some());
    json_to_js(ctx.env(), &json!(closed))
}

fn render_output(ctx: CallContext, audio_only: bool) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("renderProject requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let out = arg.get_named("out")?.as_string()?;
    let path = std::path::Path::new(&out);
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::new(format!("cannot create output directory: {e}")))?;
    }
    let range = match (optional_u32(arg, "startFrame")?, optional_u32(arg, "endFrame")?) {
        (None, None) => None,
        (start, end) => {
            let start = start.unwrap_or(0);
            let end = end.ok_or_else(|| Error::new("endFrame is required when startFrame is set"))?;
            Some(FrameRange { start, end })
        }
    };
    let cancel_file = optional_string(arg, "cancelFile")?;
    let cancel = || {
        cancel_file
            .as_ref()
            .is_some_and(|path| std::path::Path::new(path).exists())
    };
    let audio_codec = optional_string(arg, "audioCodec")?;
    if let Some(codec) = audio_codec.as_deref() {
        if codec != "aac" && codec != "flac" {
            return Err(Error::new(format!("invalid_input: audioCodec `{codec}` is not `aac` or `flac`")));
        }
    }
    let limiter_ceiling_db = optional_f32(arg, "limiterCeilingDb")?;
    let loudness_target_lufs = optional_f32(arg, "loudnessTargetLufs")?;
    let compositor = optional_string(arg, "compositor")?;
    let options = RenderOptions {
        range,
        cancel: Some(&cancel),
        audio_codec: audio_codec.as_deref(),
        limiter_ceiling_db,
        loudness_target_lufs,
        compositor: compositor.as_deref(),
        ..Default::default()
    };
    if audio_only {
        let selection = optional_string(arg, "selection")?.unwrap_or_else(|| "{}".to_owned());
        let selection = serde_json::from_str(&selection).map_err(|e| Error::new(format!("invalid audio selection: {e}")))?;
        let report = media::render::audition_audio(&project, path, &options, &selection).map_err(core_error)?;
        return json_to_js(ctx.env(), &json!(report));
    }
    let stats = media::render::render_project_with(&project, path, &options, &mut |done, total| {
        if done == total || done % 30 == 0 {
            eprintln!("film: frame {done}/{total}");
        }
    })
    .map_err(core_error)?;
    json_to_js(ctx.env(), &to_json(&stats))
}

/// Render one project frame into a PNG.
///
/// Argument: `{ project, frame, out }`. This is the preview path: it runs the
/// same contract checks and painter as `renderProject`, so a reviewed frame is
/// the frame an export receives. Audio is not synthesized for a preview.
pub fn preview_frame(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("previewFrame requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let out = arg.get_named("out")?.as_string()?;
    let frame = optional_u32(arg, "frame")?.ok_or_else(|| Error::new("previewFrame requires a frame index"))?;
    let stats = media::render::preview_frame(&project, frame, std::path::Path::new(&out)).map_err(core_error)?;
    json_to_js(
        ctx.env(),
        &json!({
            "frame": stats.frame,
            "width": stats.width,
            "height": stats.height,
            "fonts": stats.fonts,
            "projectHash": stats.project_hash,
        }),
    )
}

/// Validate a production book and report every problem at once.
///
/// Argument: `{ production }`, the JSON of a `media.scene::Production`: the
/// render project plus shots, panels, cues, assets, tasks and delivery
/// targets. Returns `{ ok, problems, counts }`. Problems are referenced by the
/// handle the author wrote, so a review page can point at the broken shot or
/// cue instead of a joined message. Parsing failures are reported as
/// `invalid_input`; a structurally valid book with broken references returns
/// `ok: false` and the list.
pub fn validate_production(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("validateProduction requires an options object"))?;
    let raw = arg.get_named("production")?.as_string()?;
    let production: media::scene::Production =
        serde_json::from_str(&raw).map_err(|error| Error::new(format!("invalid_input: {error}")))?;
    let problems = production.problems();
    let panels: usize = production.shots.iter().map(|shot| shot.panels.len()).sum();
    json_to_js(
        ctx.env(),
        &json!({
            "ok": problems.is_empty(),
            "problems": problems,
            "counts": {
                "shots": production.shots.len(),
                "panels": panels,
                "cues": production.cues.len(),
                "assets": production.assets.len(),
                "tasks": production.tasks.len(),
                "delivery": production.delivery.len(),
            },
        }),
    )
}

/// Plan which tasks still have to run.
///
/// Argument: `{ production }`. Returns `{ run, fresh, problems }`: `run` lists
/// tasks whose latest attempt does not match the declared fingerprints, in
/// declaration order, and `fresh` lists tasks whose latest attempt is a
/// current success. `problems` is the same list `validateProduction` returns,
/// so a host can refuse to start a plan on a broken book.
pub fn plan_tasks(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("planTasks requires an options object"))?;
    let raw = arg.get_named("production")?.as_string()?;
    let production: media::scene::Production =
        serde_json::from_str(&raw).map_err(|error| Error::new(format!("invalid_input: {error}")))?;
    let run: Vec<&str> = production.pending_tasks().iter().map(|task| task.id.as_str()).collect();
    let fresh: Vec<&str> = production.fresh_tasks().iter().map(|task| task.id.as_str()).collect();
    json_to_js(
        ctx.env(),
        &json!({ "run": run, "fresh": fresh, "problems": production.problems() }),
    )
}

/// Digest a file's bytes with the same function render reports quote.
///
/// Argument: `{ path }`. Returns `{ digest, bytes }`. A production asset's
/// `digest` can be filled from this call and later compared against the render
/// report without translating between hashes.
pub fn asset_digest(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("assetDigest requires an options object"))?;
    let path = arg.get_named("path")?.as_string()?;
    let bytes = std::fs::read(&path).map_err(|error| Error::new(format!("io: {path}: {error}")))?;
    json_to_js(ctx.env(), &json!({ "digest": media::types::digest(&bytes), "bytes": bytes.len() }))
}

/// Write storyboard pages from a project and its production book.
///
/// Argument: `{ project, production, out, width?, height?, rows?, margin?,
/// gap?, titleSize?, labelSize? }`. `out` is a directory; one page per
/// `rows` panels is written. Returns `{ pages: [{ index, path, cells }] }`,
/// where each cell names the shot, the panel, the three key frames drawn and
/// the dialogue line. A production that fails validation writes nothing.
pub fn write_storyboard(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeStoryboard requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    // `only` is a comma-separated list of panel handles: a revision re-renders
    // just those pages, and each page keeps the number the full book gives it.
    let only: Vec<String> = optional_string(arg, "only")?
        .map(|list| list.split(',').map(|panel| panel.trim().to_owned()).filter(|panel| !panel.is_empty()).collect())
        .unwrap_or_default();
    let pages = media::render::write_storyboard_selected(&project, &production, std::path::Path::new(&out), &options, &only).map_err(core_error)?;
    let pages: Vec<serde_json::Value> = pages
        .iter()
        .map(|page| {
            json!({
                "index": page.index,
                "path": page.path,
                "cells": page.cells.iter().map(cell_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    json_to_js(ctx.env(), &json!({ "pages": pages }))
}

/// Write one contact sheet: the middle frame of every panel in a grid.
///
/// Argument: `{ project, production, out, width?, height?, columns?, rows?,
/// margin?, gap?, titleSize?, labelSize? }`. `out` is the PNG path.
pub fn write_contact_sheet(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeContactSheet requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let sheet = media::render::write_contact_sheet(&project, &production, std::path::Path::new(&out), &options).map_err(core_error)?;
    json_to_js(
        ctx.env(),
        &json!({
            "index": sheet.index,
            "path": sheet.path,
            "cells": sheet.cells.iter().map(cell_json).collect::<Vec<_>>(),
        }),
    )
}

/// Reopen a delivered file and report what the decoder actually sees.
///
/// Argument: `{ path, probes?, expectedSeconds?, toleranceSeconds?, times? }`.
/// Returns frame size, the video track's own time range, sampled-frame
/// luminance, frozen neighbours, audio peak/RMS/clipping and a suspect list.
/// When `expectedSeconds` is given, the measured visual duration is compared
/// with it and a mismatch becomes a suspect naming both values. `times` appends
/// caller-chosen sample points (seconds) to the default head-and-tail set.
/// Frames are sampled, not counted; a file that does not decode is an error.
pub fn inspect_delivery(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("inspectDelivery requires an options object"))?;
    let path = arg.get_named("path")?.as_string()?;
    let probes = optional_u32(arg, "probes")?.unwrap_or(12).max(2) as usize;
    let extra_times = optional_f64_array(arg, "times")?;
    let gate = match optional_f32(arg, "loudnessTargetLufs")? {
        Some(target_lufs) => Some(media::render::LoudnessGate {
            target_lufs,
            tolerance_lu: optional_f32(arg, "loudnessToleranceLu")?.unwrap_or(1.0),
            max_true_peak_db: optional_f32(arg, "maxTruePeakDb")?.unwrap_or(-1.0),
        }),
        None => None,
    };
    let mut report = media::render::inspect_delivery_with(
        std::path::Path::new(&path),
        probes,
        media::types::SAMPLE_RATE,
        gate,
        &extra_times,
    )
    .map_err(core_error)?;
    if let Some(expected) = optional_f32(arg, "expectedSeconds")? {
        let tolerance = optional_f32(arg, "toleranceSeconds")?.unwrap_or(0.5);
        if let Some(suspect) = report.duration_suspect(expected as f64, tolerance as f64) {
            report.suspects.push(suspect);
        }
    }
    let expected_width = optional_u32(arg, "expectedWidth")?;
    let expected_height = optional_u32(arg, "expectedHeight")?;
    if expected_width.is_some() || expected_height.is_some() {
        let (width, height) = (expected_width.unwrap_or(report.width), expected_height.unwrap_or(report.height));
        if (width, height) != (report.width, report.height) {
            report.suspects.push(format!(
                "delivered {}x{} but the render declared {}x{}",
                report.width, report.height, width, height
            ));
        }
    }
    let value = serde_json::to_value(&report).map_err(|error| Error::new(format!("encode report: {error}")))?;
    json_to_js(ctx.env(), &value)
}

/// Re-read a production's asset closure against a directory tree.
///
/// Argument: `{ root, project, production }`. Every asset is read from disk and
/// compared with its recorded digest. Missing and changed files are reported
/// separately, so an archive is never built over a hole.
pub fn check_archive(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("checkArchive requires an options object"))?;
    let root = arg.get_named("root")?.as_string()?;
    let production = parse_production(arg)?;
    let report = media::render::check_archive(std::path::Path::new(&root), &production).map_err(core_error)?;
    let value = serde_json::to_value(&report).map_err(|error| Error::new(format!("encode report: {error}")))?;
    json_to_js(ctx.env(), &value)
}

/// Look up which shots, panels and cues cover one absolute frame.
///
/// Argument: `{ production, frame }`. Returns `{ frame, shots, panels, cues }`. This is the review-page reverse lookup: point at a frame
/// and get the handles to edit, instead of scanning the whole book.
pub fn lookup_frame(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("lookupFrame requires an options object"))?;
    let production = parse_production(arg)?;
    let frame = optional_u32(arg, "frame")?.ok_or_else(|| Error::new("lookupFrame requires a frame index"))?;
    let value = serde_json::to_value(production.at_frame(frame)).map_err(|error| Error::new(format!("encode lookup: {error}")))?;
    json_to_js(ctx.env(), &value)
}

/// Write a seam page: each cut as the last and first drawn frames side by side.
///
/// Argument: `{ project, production, out, ...layout }`.
pub fn write_seams(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeSeams requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let page = media::render::write_seams(&project, &production, std::path::Path::new(&out), &options).map_err(core_error)?;
    json_to_js(ctx.env(), &json!({ "path": page.path, "cuts": page.cells.len() }))
}

/// Write a scene overview: one establishing frame per scene with its span and
/// the shots that use it.
///
/// Argument: `{ project, production, out, ...layout }`.
pub fn write_scene_overview(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeSceneOverview requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let page = media::render::write_scene_overview(&project, &production, std::path::Path::new(&out), &options).map_err(core_error)?;
    json_to_js(ctx.env(), &json!({ "path": page.path, "scenes": page.cells.len() }))
}

/// Render the film with its subtitle cues burned into the picture.
///
/// Argument: `{ project, production, out, maxChars?, maxLines?, minFrames?,
/// maxCps? }`. Cues are resolved from shot-local to project frames once and
/// wrapped by the same subtitle owner the exporter uses, so the burned words
/// and the exported SRT/VTT cannot drift apart. A cue that is too fast to read
/// fails before any frame is written.
pub fn render_with_subtitles(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("renderWithSubtitles requires an options object"))?;
    let project_json = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let parsed_project: media::scene::Project =
        serde_json::from_str(&project_json).map_err(|error| Error::new(format!("invalid_input: {error}")))?;
    let mut style = media::scene::SubtitleStyle::default();
    if let Some(value) = optional_u32(arg, "maxChars")? {
        style.max_chars = value as usize;
    }
    if let Some(value) = optional_u32(arg, "maxLines")? {
        style.max_lines = value as usize;
    }
    if let Some(value) = optional_u32(arg, "minFrames")? {
        style.min_frames = value;
    }
    if let Some(value) = optional_f32(arg, "maxCps")? {
        style.max_cps = value;
    }
    let cues = media::scene::absolute_cues(&parsed_project, &production, &style).map_err(core_error)?;
    media::scene::check_reading(&cues, &style, parsed_project.time_base()).map_err(core_error)?;
    let audio_codec = optional_string(arg, "audioCodec")?;
    if let Some(codec) = audio_codec.as_deref() {
        if codec != "aac" && codec != "flac" {
            return Err(Error::new(format!("invalid_input: audioCodec `{codec}` is not `aac` or `flac`")));
        }
    }
    let burned: Vec<media::render::BurnInCue> =
        cues.iter().map(|cue| media::render::BurnInCue { range: [cue.start, cue.end], lines: cue.lines.clone(), anchor: cue.anchor }).collect();
    let compositor = optional_string(arg, "compositor")?;
    let options = media::render::RenderOptions {
        subtitles: Some(&burned),
        audio_codec: audio_codec.as_deref(),
        compositor: compositor.as_deref(),
        ..Default::default()
    };
    let stats = media::render::render_project_with(&project_json, std::path::Path::new(&out), &options, &mut |_, _| {})
        .map_err(core_error)?;
    json_to_js(ctx.env(), &to_json(&stats))
}

/// Write a before/after page for the selected panels.
///
/// Argument: `{ before, project, production, out, only?, ...layout }`. Both
/// revisions are rendered with the same painter, so the difference is the edit
/// and not an encode artifact.
pub fn write_comparison(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeComparison requires an options object"))?;
    let before = arg.get_named("before")?.as_string()?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let only = panel_filter(arg)?;
    let page = media::render::write_comparison(&before, &project, &production, std::path::Path::new(&out), &only, &options).map_err(core_error)?;
    json_to_js(ctx.env(), &json!({ "path": page.path, "panels": page.panels, "frames": page.frames }))
}

/// Write a chapter overview: one row per shot with its first and last frame.
pub fn write_chapters(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeChapters requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let page = media::render::write_chapters(&project, &production, std::path::Path::new(&out), &options).map_err(core_error)?;
    json_to_js(
        ctx.env(),
        &json!({
            "index": page.index,
            "path": page.path,
            "cells": page.cells.iter().map(cell_json).collect::<Vec<_>>(),
        }),
    )
}

/// Reads the comma-separated `only` panel filter.
fn panel_filter(arg: JsValue) -> Result<Vec<String>> {
    Ok(optional_string(arg, "only")?
        .map(|list| list.split(',').map(|panel| panel.trim().to_owned()).filter(|panel| !panel.is_empty()).collect())
        .unwrap_or_default())
}

/// Recompute one cue after its text changes, without applying the edit.
///
/// Argument: `{ project, production, cue, text, maxChars?, maxLines?,
/// maxFrames?, maxCps? }`. Returns the new lines or the reason they do not
/// fit, plus the shots and panels the cue overlaps so a host can re-render only
/// those storyboard rows.
pub fn revise_cue(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("reviseCue requires an options object"))?;
    let project_json = arg.get_named("project")?.as_string()?;
    let project: media::scene::Project =
        serde_json::from_str(&project_json).map_err(|error| Error::new(format!("invalid_input: {error}")))?;
    let production = parse_production(arg)?;
    let cue = media::scene::CueId::new(arg.get_named("cue")?.as_string()?).map_err(core_error)?;
    let text = arg.get_named("text")?.as_string()?;
    let mut style = media::scene::SubtitleStyle::default();
    if let Some(value) = optional_u32(arg, "maxChars")? {
        style.max_chars = value as usize;
    }
    if let Some(value) = optional_u32(arg, "maxLines")? {
        style.max_lines = value as usize;
    }
    if let Some(value) = optional_u32(arg, "minFrames")? {
        style.min_frames = value;
    }
    if let Some(value) = optional_f32(arg, "maxCps")? {
        style.max_cps = value;
    }
    let revision = media::scene::revise_cue(&project, &production, &cue, &text, &style).map_err(core_error)?;
    let lines = match &revision.lines {
        Ok(lines) => json!({ "ok": true, "lines": lines }),
        Err(error) => json!({ "ok": false, "error": error }),
    };
    json_to_js(
        ctx.env(),
        &json!({
            "cue": revision.cue.as_str(),
            "range": revision.range,
            "shots": revision.shots,
            "panels": revision.panels,
            "reading": revision.reading,
            "lines": lines,
        }),
    )
}

/// Export the production's cues as a subtitle file body.
///
/// Argument: `{ project, production, format, maxChars?, maxLines?, minFrames?,
/// maxCps? }`. `format` is `srt` or `vtt`. Returns `{ format, text, cues }`.
/// Cues are resolved from shot-local to project frames once; a cue that is too
/// fast to read or needs more lines than the style allows fails instead of
/// being retimed or shrunk.
pub fn export_subtitles(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("exportSubtitles requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let format = match arg.get_named("format")?.as_string()?.as_str() {
        "srt" => media::scene::SubtitleFormat::Srt,
        "vtt" => media::scene::SubtitleFormat::WebVtt,
        other => return Err(Error::new(format!("invalid_input: unknown subtitle format `{other}`"))),
    };
    let mut style = media::scene::SubtitleStyle::default();
    if let Some(value) = optional_u32(arg, "maxChars")? {
        style.max_chars = value as usize;
    }
    if let Some(value) = optional_u32(arg, "maxLines")? {
        style.max_lines = value as usize;
    }
    if let Some(value) = optional_u32(arg, "minFrames")? {
        style.min_frames = value;
    }
    if let Some(value) = optional_f32(arg, "maxCps")? {
        style.max_cps = value;
    }
    let parsed_project: media::scene::Project =
        serde_json::from_str(&project).map_err(|error| Error::new(format!("invalid_input: {error}")))?;
    let text = media::scene::export(&parsed_project, &production, &style, format).map_err(core_error)?;
    json_to_js(
        ctx.env(),
        &json!({
            "format": match format { media::scene::SubtitleFormat::Srt => "srt", media::scene::SubtitleFormat::WebVtt => "vtt" },
            "text": text,
            "cues": production.cues.len(),
        }),
    )
}

/// Write a timeline overview: one row per shot, panel ticks and a cue strip.
///
/// Argument: `{ project, production, out, width?, height?, margin?, gap?,
/// titleSize?, labelSize? }`. `out` is the PNG path.
pub fn write_timeline(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeTimeline requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let options = storyboard_options(arg)?;
    let page = media::render::write_timeline(&project, &production, std::path::Path::new(&out), &options).map_err(core_error)?;
    json_to_js(
        ctx.env(),
        &json!({
            "index": page.index,
            "path": page.path,
            "cells": page.cells.iter().map(cell_json).collect::<Vec<_>>(),
        }),
    )
}

/// Write cover candidates from frames the film actually shows.
///
/// Argument: `{ project, production, out, count? }`. `out` is a directory;
/// candidates are written as `cover-01.png`… and returned sorted by the
/// shortlist score, so a human still picks the final cover.
pub fn write_cover_candidates(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeCoverCandidates requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let count = optional_u32(arg, "count")?.unwrap_or(4).max(1);
    let candidates = media::render::write_cover_candidates(&project, &production, std::path::Path::new(&out), count).map_err(core_error)?;
    let candidates: Vec<serde_json::Value> = candidates
        .iter()
        .map(|candidate| json!({ "frame": candidate.frame, "path": candidate.path, "score": candidate.score }))
        .collect();
    json_to_js(ctx.env(), &json!({ "candidates": candidates }))
}

/// Render a low-detail motion preview of the whole film.
///
/// Argument: `{ project, production, out, scale? }`. `scale` is clamped to
/// `0.1..=1.0`; timing, scenes and audio are unchanged, only the raster gets
/// smaller. Returns the usual render statistics.
pub fn write_motion_preview(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("writeMotionPreview requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let production = parse_production(arg)?;
    let out = arg.get_named("out")?.as_string()?;
    let path = std::path::Path::new(&out);
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| Error::new(format!("cannot create output directory: {error}")))?;
    }
    let scale = optional_f32(arg, "scale")?.unwrap_or(0.5);
    let stats = media::render::write_motion_preview(&project, &production, path, scale, &mut |done, total| {
        if done == total || done % 60 == 0 {
            eprintln!("film: motion {done}/{total}");
        }
    })
    .map_err(core_error)?;
    json_to_js(ctx.env(), &to_json(&stats))
}

/// Render a reviewed frame range into an MP4 at a reduced raster.
///
/// Argument: `{ project, out, startFrame, endFrame, scale? }`. The range is
/// half-open and renumbered from zero, matching `renderProject`. `scale` is
/// clamped to `0.1..=1.0` and rounds up to even dimensions, so review output
/// keeps the same timing and scenes but compresses faster than a final export.
pub fn preview_range(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("previewRange requires an options object"))?;
    let project = arg.get_named("project")?.as_string()?;
    let out = arg.get_named("out")?.as_string()?;
    let start = optional_u32(arg, "startFrame")?.ok_or_else(|| Error::new("previewRange requires startFrame"))?;
    let end = optional_u32(arg, "endFrame")?.ok_or_else(|| Error::new("previewRange requires endFrame"))?;
    let scale = optional_f32(arg, "scale")?;
    let cache = optional_string(arg, "cacheDir")?.map(std::path::PathBuf::from);
    let path = std::path::Path::new(&out);
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| Error::new(format!("cannot create output directory: {error}")))?;
    }
    let (data, _) = render_range_cached(
        &project,
        path,
        FrameRange { start, end },
        scale,
        cache.as_deref(),
        &mut |done, total| {
            if done == total || done % 30 == 0 {
                eprintln!("film: preview {done}/{total}");
            }
        },
    )?;
    json_to_js(ctx.env(), &data)
}

/// FNV-1a builder shared by preview cache keys.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Stable key for a validated preview and its renderer settings.
fn preview_key(dependencies: &str, range: FrameRange, scale: Option<f32>) -> String {
    let mut hash = Fnv::new();
    hash.write(b"preview-dependencies-v1:");
    hash.write(env!("CARGO_PKG_VERSION").as_bytes());
    hash.write(b"\x1f");
    hash.write(dependencies.as_bytes());
    hash.write(b"\x1f");
    hash.write(&range.start.to_le_bytes());
    hash.write(&range.end.to_le_bytes());
    hash.write(&scale.unwrap_or(1.0).to_le_bytes());
    format!("{:016x}", hash.0)
}

/// Renders an interval, reusing `<cacheDir>/previews` when the inputs repeat.
///
/// The cache stores the MP4 plus its stats sidecar, so a hit returns the same
/// provenance except for `backend`, `out`, `bytes` and `cached`. The preview is
/// always copied to `out` because the WebView can only read inside its content
/// directory, while the cache lives with the project.
pub fn render_range_cached(
    project: &str,
    out: &std::path::Path,
    range: FrameRange,
    scale: Option<f32>,
    cache: Option<&std::path::Path>,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<(serde_json::Value, bool)> {
    if range.end <= range.start {
        return Err(Error::new("invalid_input: endFrame must be greater than startFrame"));
    }
    let scaled = scaled_project(project, scale)?;
    let request_hash = media::types::digest(scaled.as_bytes());
    let dependencies = media::render::render::preview_dependency_digest(&scaled, range).map_err(core_error)?;
    let key = preview_key(&dependencies, range, scale);
    let Some(cache) = cache else {
        let stats = render_range(&scaled, out, range, None, progress)?;
        let mut data = to_json(&stats);
        data["requestProjectHash"] = json!(request_hash);
        data["cacheKey"] = json!(key);
        data["cached"] = json!(false);
        return Ok((data, false));
    };
    let previews = cache.join("previews");
    std::fs::create_dir_all(&previews).map_err(|error| Error::new(format!("cannot create cache directory: {error}")))?;
    let cached = previews.join(format!("{key}.mp4"));
    let sidecar = previews.join(format!("{key}.json"));
    if let (Ok(text), Ok(metadata)) = (std::fs::read_to_string(&sidecar), std::fs::metadata(&cached)) {
        if metadata.len() > 0 {
            if let Ok(mut data) = serde_json::from_str::<serde_json::Value>(&text) {
                copy_file(&cached, out)?;
                data["out"] = json!(out.to_string_lossy());
                data["bytes"] = json!(metadata.len());
                data["backend"] = json!("cache");
                data["requestProjectHash"] = json!(request_hash);
                data["cacheKey"] = json!(key);
                data["cached"] = json!(true);
                return Ok((data, true));
            }
        }
    }
    let stats = render_range(&scaled, &cached, range, None, progress)?;
    let mut data = to_json(&stats);
    if let Err(error) = std::fs::write(&sidecar, data.to_string()) {
        eprintln!("film: cannot write preview cache sidecar: {error}");
    }
    copy_file(&cached, out)?;
    data["out"] = json!(out.to_string_lossy());
    data["requestProjectHash"] = json!(request_hash);
    data["cacheKey"] = json!(key);
    data["cached"] = json!(false);
    Ok((data, false))
}

fn copy_file(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    if from == to {
        return Ok(());
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| Error::new(format!("cannot copy preview to {}: {error}", to.display())))
}

/// Shared interval render used by `previewRange` and the GUI host.
fn render_range(
    project: &str,
    out: &std::path::Path,
    range: FrameRange,
    scale: Option<f32>,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<RenderStats> {
    if range.end <= range.start {
        return Err(Error::new("invalid_input: endFrame must be greater than startFrame"));
    }
    let project = scaled_project(project, scale)?;
    let options = RenderOptions {
        range: Some(range),
        ..Default::default()
    };
    media::render::render_project_with(&project, out, &options, progress).map_err(core_error)
}

/// Rewrites a project's raster for review previews without touching timing.
fn scaled_project(project: &str, scale: Option<f32>) -> Result<String> {
    let Some(scale) = scale else {
        return Ok(project.to_owned());
    };
    let scale = scale.clamp(0.1, 1.0);
    let mut value: serde_json::Value = serde_json::from_str(project)
        .map_err(|error| Error::new(format!("invalid_input: project json: {error}")))?;
    let even = |value: f32| {
        let rounded = value.round().max(2.0) as u32;
        if rounded % 2 == 0 { rounded } else { rounded + 1 }
    };
    let width = value.get("width").and_then(|width| width.as_f64()).unwrap_or(1920.0) as f32;
    let height = value.get("height").and_then(|height| height.as_f64()).unwrap_or(1080.0) as f32;
    value["width"] = json!(even(width * scale));
    value["height"] = json!(even(height * scale));
    value["supersample"] = serde_json::Value::Null;
    serde_json::to_string(&value).map_err(|error| Error::new(format!("project json: {error}")))
}

fn parse_production(arg: JsValue) -> Result<media::scene::Production> {
    let raw = arg.get_named("production")?.as_string()?;
    serde_json::from_str(&raw).map_err(|error| Error::new(format!("invalid_input: {error}")))
}

fn cell_json(cell: &media::render::StoryboardCell) -> serde_json::Value {
    json!({
        "shot": cell.shot,
        "panel": cell.panel,
        "frames": cell.frames,
        "dialogue": cell.dialogue,
    })
}

fn storyboard_options(arg: JsValue) -> Result<media::render::StoryboardOptions> {
    let mut options = media::render::StoryboardOptions::default();
    if let Some(width) = optional_u32(arg, "width")? {
        options.width = width;
    }
    if let Some(height) = optional_u32(arg, "height")? {
        options.height = height;
    }
    if let Some(rows) = optional_u32(arg, "rows")? {
        options.rows = rows.max(1);
    }
    if let Some(columns) = optional_u32(arg, "columns")? {
        options.columns = columns.max(1);
    }
    if let Some(value) = optional_f32(arg, "margin")? {
        options.margin = value;
    }
    if let Some(value) = optional_f32(arg, "gap")? {
        options.gap = value;
    }
    if let Some(value) = optional_f32(arg, "titleSize")? {
        options.title_size = value;
    }
    if let Some(value) = optional_f32(arg, "labelSize")? {
        options.label_size = value;
    }
    Ok(options)
}

fn optional_f32(arg: JsValue, name: &str) -> Result<Option<f32>> {
    let value = arg.get_named(name)?;
    if value.is_undefined()? {
        return Ok(None);
    }
    let number = match value.as_f64() {
        Ok(number) => number,
        // `null` is how a caller spells "not set"; any other non-numeric value
        // is a contract violation instead of a silent default.
        Err(_) if value.as_i64().is_err() => return Ok(None),
        Err(error) => return Err(error),
    };
    Ok(Some(number as f32))
}

fn optional_u32(arg: JsValue, name: &str) -> Result<Option<u32>> {
    let value = arg.get_named(name)?;
    if value.is_undefined()? {
        return Ok(None);
    }
    let number = match value.as_i64() {
        Ok(number) => number,
        // `null` is how a caller spells "not set"; any other non-numeric value
        // is a contract violation instead of a silent "whole film".
        Err(_) if value.as_f64().is_err() => return Ok(None),
        Err(error) => return Err(error),
    };
    u32::try_from(number).map(Some).map_err(|_| Error::new(format!("{name} must be a non-negative frame index")))
}

/// Read an optional `number[]` of extra sample times (seconds) from host options.
///
/// `undefined` and `null` both mean "no extra points"; a non-array or a
/// non-numeric entry is a contract violation rather than a silent drop.
fn optional_f64_array(arg: JsValue, name: &str) -> Result<Vec<f64>> {
    let value = arg.get_named(name)?;
    if value.is_undefined()? {
        return Ok(Vec::new());
    }
    // JS `null` fails both number conversions, so like the other option helpers
    // it means "not set" rather than a contract violation.
    if value.as_f64().is_err() && value.as_i64().is_err() && !value.is_array()? {
        return Ok(Vec::new());
    }
    if !value.is_array()? {
        return Err(Error::new(format!("invalid_input: `{name}` must be an array of seconds")));
    }
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let item = value.element(index)?;
        if item.is_undefined()? {
            break;
        }
        let seconds = item
            .as_f64()
            .map_err(|_| Error::new(format!("invalid_input: `{name}` entries must be numbers")))?;
        out.push(seconds);
        index += 1;
    }
    Ok(out)
}

/// Read an optional string from host options.
pub fn optional_string(arg: JsValue, name: &str) -> Result<Option<String>> {
    wae::optional_string_prop(arg, name)
}

fn core_error(error: media::Error) -> Error {
    Error::new(format!("{}: {}", error.code(), error))
}

fn to_json(stats: &RenderStats) -> serde_json::Value {
    json!({
        "frames": stats.frames,
        "width": stats.width,
        "height": stats.height,
        "fps": stats.fps,
        "timeBase": stats.time_base,
        "seconds": stats.seconds,
        "out": stats.out,
        "bytes": stats.bytes,
        "backend": stats.backend,
        "compositor": stats.compositor,
        "audio": stats.audio,
        "range": stats.range,
        "fonts": stats.fonts,
        "fontHashes": stats.font_hashes,
        "projectHash": stats.project_hash,
        "assets": stats.assets,
        "scenes": stats.scenes,
        "audioLevel": stats.audio_level.map(|level| json!({
            "peakDbfs": level.peak_db,
            "rmsDbfs": level.rms_db,
            "clipped": level.clipped,
            "samples": level.samples,
        })),
        "limiter": stats.limiter.map(|limiter| json!({
            "max_reduction_db": limiter.max_reduction_db,
            "output_peak_db": limiter.output_peak_db,
            "output_true_peak_db": limiter.output_true_peak_db,
            "limited": limiter.limited,
            "iterations": limiter.iterations,
        })),
        "loudness": stats.loudness.map(|loudness| json!({
            "target_lufs": loudness.target_lufs,
            "pcm_before_lufs": loudness.pcm_before_lufs,
            "pcm_after_lufs": loudness.pcm_after_lufs,
            "gain_db": loudness.gain_db,
            "iterations": loudness.iterations,
        })),
        "timings": json!({
            "audio_micros": stats.timings.audio_micros,
            "paint_micros": stats.timings.paint_micros,
            "prepare_micros": stats.timings.prepare_micros,
            "upload_micros": stats.timings.upload_micros,
            "dispatch_micros": stats.timings.dispatch_micros,
            "readback_micros": stats.timings.readback_micros,
            "post_micros": stats.timings.post_micros,
            "encode_micros": stats.timings.encode_micros,
            "total_micros": stats.timings.total_micros,
        }),
        "recovered": stats.recovered.iter().map(|failure| json!({
            "stage": failure.stage,
            "op": failure.op,
            "hresult": failure.hresult,
            "device_removed": failure.device_removed,
            "message": failure.message,
        })).collect::<Vec<_>>(),
        "optionalMissing": stats.optional_missing,
    })
}

/// Convert a structured film report to a JavaScript value.
pub fn json_to_js(env: Env, value: &serde_json::Value) -> Result<JsValue> {
    match value {
        serde_json::Value::Null => env.null(),
        serde_json::Value::Bool(inner) => env.boolean(*inner),
        serde_json::Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                env.int64(integer)
            } else {
                env.double(number.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(text) => env.string(text),
        serde_json::Value::Array(items) => {
            let array = env.array_with_length(items.len())?;
            for (index, item) in items.iter().enumerate() {
                array.set_element(index as u32, json_to_js(env, item)?)?;
            }
            Ok(array)
        }
        serde_json::Value::Object(map) => {
            let object = env.object()?;
            for (key, item) in map {
                object.set_named(key, json_to_js(env, item)?)?;
            }
            Ok(object)
        }
    }
}

/// Register one addon with a common film API and product-specific functions.
/// WAE generates private metadata next to each callback, so the wrappers
/// and the single module entry point must be emitted in the consuming crate.
#[macro_export]
macro_rules! register_film_module {
    ($($local:ident),+ $(,)?) => {
        $crate::register_film_module!(@exports [$($local),+]
            project_accents => "projectAccents",
            project_narration => "projectNarration",
            align_cues => "alignCues",
            align_karaoke => "alignKaraoke",
            render_project => "renderProject",
            monitor_tracks => "monitorTracks",
            render_audio => "renderAudio",
            open_audio_audition => "openAudioAudition",
            prepare_audio_audition_seek_index => "prepareAudioAuditionSeekIndex",
            read_audio_audition => "readAudioAudition",
            close_audio_audition => "closeAudioAudition",
            preview_frame => "previewFrame",
            validate_production => "validateProduction",
            plan_tasks => "planTasks",
            asset_digest => "assetDigest",
            write_storyboard => "writeStoryboard",
            write_contact_sheet => "writeContactSheet",
            inspect_delivery => "inspectDelivery",
            check_archive => "checkArchive",
            lookup_frame => "lookupFrame",
            write_seams => "writeSeams",
            write_scene_overview => "writeSceneOverview",
            render_with_subtitles => "renderWithSubtitles",
            write_comparison => "writeComparison",
            write_chapters => "writeChapters",
            revise_cue => "reviseCue",
            export_subtitles => "exportSubtitles",
            write_timeline => "writeTimeline",
            write_cover_candidates => "writeCoverCandidates",
            write_motion_preview => "writeMotionPreview",
            preview_range => "previewRange",
        );
    };
    (@exports [$($local:ident),+] $($name:ident => $js:tt,)+) => {
        $(
            #[wae::function(js_name = $js)]
            fn $name(ctx: wae::CallContext) -> wae::Result<wae::JsValue> {
                $crate::$name(ctx)
            }
        )+
        wae::register_module![$($local,)+ $($name),+];
    };
}
