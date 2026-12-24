import type { AudioAuditionRange, AudioAuditionRead, AudioAuditionSeekOptions, AudioAuditionSeekReport, AudioPreview, MonitorTrack } from './audition.js';

export interface RenderResult {
    frames: number;
    width: number;
    height: number;
    fps: number;
    /** Exact video clock `[numerator, denominator]` the container was written with. */
    timeBase: [number, number];
    seconds: number;
    out: string;
    bytes: number;
    backend: string;
    /** The compositor that painted the frames: `gpu: <adapter> (<backend>)`,
     *  `cpu`, or `cpu (degraded: <reason>)` when `auto` found no adapter. */
    compositor: string;
    audio: boolean;
    /** Half-open frame range written, in project frames. */
    range: [number, number];
    /** Font files the render loaded, in role order. */
    fonts: string[];
    /** FNV-1a hash of each loaded font file's bytes, in the same order. */
    fontHashes: string[];
    /** FNV-1a hash of the project JSON that produced the file. */
    projectHash: string;
    /** External files the render loaded, with byte length and hash. */
    assets: AssetFingerprint[];
    /** Every scene with its frame range and whether it was written. */
    scenes: SceneSpan[];
    /** Level of the mixed audio bed; `null` when the film has no audio. */
    audioLevel: AudioLevel | null;
    /** What the delivery limiter did; `null` when none was requested. */
    limiter: LimiterStats | null;
    /** What loudness normalization did; `null` when no target was requested. */
    loudness: LoudnessStats | null;
    /** Wall time spent in each render stage, in microseconds. */
    timings: RenderTimings;
    /** GPU device failures recovered by reopening the device. */
    recovered: RecoveredFailure[];
    /** Declared optional resources that stayed empty. */
    optionalMissing: string[];
}

export interface RenderTimings {
    audio_micros: number;
    paint_micros: number;
    prepare_micros: number;
    upload_micros: number;
    dispatch_micros: number;
    readback_micros: number;
    post_micros: number;
    encode_micros: number;
    total_micros: number;
}

export interface RecoveredFailure {
    stage: string;
    op: string | null;
    hresult: string | null;
    device_removed: string | null;
    message: string;
}

/** Report of one loudness normalization pass on the pre-encode PCM bed. */
export interface LoudnessStats {
    target_lufs: number;
    pcm_before_lufs: number;
    pcm_after_lufs: number;
    gain_db: number;
    iterations: number;
}

/** Report of one delivery limiter pass. */
export interface LimiterStats {
    max_reduction_db: number;
    output_peak_db: number;
    output_true_peak_db: number;
    limited: number;
    iterations: number;
}

/** Peak, RMS and clipping facts for one mixed audio bed. */
export interface AudioLevel {
    /** Peak level in dBFS. */
    peakDbfs: number;
    /** RMS level in dBFS. */
    rmsDbfs: number;
    /** Samples at or beyond full scale. */
    clipped: number;
    /** Measured interleaved samples. */
    samples: number;
}

/** One project scene mapped into frames. */
export interface SceneSpan {
    /** Declared scene id, or `scene-{index}` when the scene was not named. */
    id: string;
    /** Half-open project frame range of the scene. */
    range: [number, number];
    /** Whether this scene intersects the frame range that was written. */
    rendered: boolean;
}

/** One external file a render loaded, fingerprinted from its bytes. */
export interface AssetFingerprint {
    /** How the project uses the file: `image`, `video`, `audio` or `narration`. */
    kind: string;
    /** The path as declared in the project. */
    path: string;
    /** Byte length of the loaded file. */
    bytes: number;
    /** FNV-1a hash of the loaded bytes. */
    hash: string;
}

export interface RenderOptions {
    /** First project frame to write; frames are renumbered from zero. */
    startFrame?: number;
    /** Exclusive end frame. Required when `startFrame` is set. */
    endFrame?: number;
    /** Path polled between frames: creating it cancels the run. */
    cancelFile?: string;
    /** Required audio codec. A machine that cannot provide it fails instead
     *  of substituting another codec. */
    audioCodec?: 'aac' | 'flac';
    /** Peak ceiling in dBFS applied to the mixed bed before encoding. */
    limiterCeilingDb?: number;
    /** Integrated loudness target in LUFS for the mixed bed. */
    loudnessTargetLufs?: number;
    /** Export compositor policy. The authoring API falls back to
     *  the host compositor setting, then `auto`. `gpu` requires an adapter. */
    compositor?: 'auto' | 'gpu' | 'cpu';
}

/** Options for a review-range preview: half-open frames, optional smaller raster. */
export interface PreviewRangeOptions {
    /** First project frame of the interval. */
    startFrame: number;
    /** Exclusive end frame. */
    endFrame: number;
    /** Raster scale in `0.1..=1.0`; timing and scenes stay unchanged. */
    scale?: number;
    /** Project-local cache root; repeats of the same inputs reuse the MP4. */
    cacheDir?: string;
}

export interface PreviewResult {
    frame: number;
    width: number;
    height: number;
    /** Font files the preview loaded, in role order. */
    fonts: string[];
    projectHash: string;
}

/** Entity counts in a production book, as the core sees them. */
export interface ProductionCounts {
    shots: number;
    /** Panels summed across every shot. */
    panels: number;
    cues: number;
    assets: number;
    tasks: number;
    delivery: number;
}

/**
 * Result of validating a production book.
 *
 * `problems` is empty exactly when `ok` is true. Each entry names the handle
 * the author wrote, so a review page can point at the broken shot or cue
 * rather than showing one joined message.
 */
export interface ProductionReport {
    ok: boolean;
    problems: string[];
    counts: ProductionCounts;
}

/**
 * Which tasks still have to run.
 *
 * `run` lists tasks whose latest attempt does not match the declared input and
 * config fingerprints, in declaration order. `fresh` lists tasks whose latest
 * attempt is a current success. `problems` is the same list validation
 * reports, so a host can refuse to start a plan on a broken book.
 */
export interface TaskPlan {
    run: string[];
    fresh: string[];
    problems: string[];
}

/** Digest of one file, computed with the function render reports quote. */
export interface AssetDigest {
    digest: string;
    bytes: number;
}

/** One panel placed on a storyboard page. */
export interface StoryboardCell {
    shot: string;
    panel: string;
    /** Absolute project frames drawn for this panel. */
    frames: number[];
    dialogue: string | null;
}

/** One written storyboard page or contact sheet. */
export interface StoryboardPage {
    index: number;
    path: string;
    cells: StoryboardCell[];
}

/** Page geometry for storyboard output. */
export interface StoryboardOptions {
    width?: number;
    height?: number;
    /** Panel rows per page; each row is one panel. */
    rows?: number;
    /** Contact-sheet columns. */
    columns?: number;
    margin?: number;
    gap?: number;
    titleSize?: number;
    labelSize?: number;
}

/** One cover shortlist entry. */
export interface CoverCandidate {
    /** Project frame the candidate was taken from. */
    frame: number;
    /** Written PNG path. */
    path: string;
    /** Shortlist score: mean luminance plus contrast, not an aesthetic rank. */
    score: number;
}

/** Subtitle export formats. */
export type SubtitleFormat = 'srt' | 'vtt';

/** Line-breaking and reading-speed limits for subtitle export. */
export interface SubtitleStyle {
    maxChars?: number;
    maxLines?: number;
    minFrames?: number;
    maxCps?: number;
}

/** One exported subtitle file body. */
export interface SubtitleExport {
    format: SubtitleFormat;
    /** File contents, ready to write. */
    text: string;
    /** Number of cues the book declared. */
    cues: number;
}

/** What a cue edit affects, before it is applied. */
export interface CueRevision {
    cue: string;
    /** Absolute project frame range after the edit. */
    range: [number, number];
    /** Shots overlapping the cue. */
    shots: string[];
    /** Storyboard panels overlapping the cue. */
    panels: string[];
    /** Reading-speed problem, when the text is too fast for the range. */
    reading: string | null;
    /** New lines, or the reason they do not fit. */
    lines: { ok: true; lines: string[] } | { ok: false; error: string };
}

/** How the video track's own time range was obtained. */
export type VideoBasis = "container-index" | "sequential-decode" | "unknown";

/** Facts read back from the video track's own time range, independent of audio. */
export interface VideoReport {
    /** Number of decoded video samples, when counted. */
    frame_count: number | null;
    /** Declared frame rate as rational numerator/denominator, when known. */
    frame_rate: [number, number] | null;
    /** PTS of the first video sample, in seconds, when known. */
    first_seconds: number | null;
    /** PTS of the last video sample, in seconds, when known. */
    last_seconds: number | null;
    /** Duration of the last video sample, in seconds, when known. */
    last_duration: number | null;
    /** Measured visual span: last PTS plus last sample duration, when derivable. */
    span_seconds: number | null;
    /** How this range was obtained. */
    basis: VideoBasis;
}

/** One sampled frame read back from a delivered file. */
export interface SampleReport {
    index: number;
    /** Time the sample was requested at, in seconds. Kept for older consumers; `requested_seconds` carries the same value. */
    seconds: number;
    /** Time the sample was requested at, in seconds. */
    requested_seconds: number;
    /** Decoded frame index of the hit, when the video track was walked. */
    frame_index: number | null;
    /** PTS of the actual hit frame, in seconds, when read back. */
    hit_seconds: number | null;
    /** Mean luminance in `0..=1`. */
    mean_luma: number;
    /** Absolute luminance change from the previous sample; `0` for the first. */
    jump: number;
    /** Signed luminance change from the previous sample, used to flag flashes. */
    delta?: number;
    /** Whether the bytes are identical to the previous sample. */
    frozen: boolean;
}

/** Audio facts measured from the delivered file. */
export interface DeliveryAudio {
    sample_rate: number;
    channels: number;
    frames: number;
    seconds: number;
    peak_db: number;
    rms_db: number;
    clipped: number;
    integrated_lufs: number;
    true_peak_db: number;
    true_peak_method: string;
}

/** What the decoder sees when a delivered file is reopened. */
export interface DeliveryReport {
    path: string;
    width: number;
    height: number;
    samples: SampleReport[];
    /** Facts from the video track's own time range; `null` when no video track was read. */
    video: VideoReport | null;
    audio: DeliveryAudio | null;
    /** Duration the samples covered; taken from the video track, `null` when unknown. */
    span_seconds: number | null;
    /** Advisory findings; empty means nothing looked wrong. */
    suspects: string[];
    /** Encoded-audio gate failures; empty without a gate or on a pass. */
    loudness_violations: string[];
}

/** One asset as found relative to the archive root. */
export interface AssetCheck {
    id: string;
    path: string;
    /** Digest recorded in the production. */
    digest: string;
    /** Digest read from disk; `null` when the file is absent. */
    found: string | null;
}

/** Outcome of checking a production against a directory tree. */
export interface ArchiveReport {
    root: string;
    ok: AssetCheck[];
    /** Assets whose file is absent. */
    missing: AssetCheck[];
    /** Assets whose file no longer matches the recorded digest. */
    mismatched: AssetCheck[];
}

/** What covers one absolute project frame. */
export interface FrameLookup {
    frame: number;
    shots: string[];
    panels: string[];
    cues: string[];
}

export type AudioRenderOptions = Pick<RenderOptions, 'startFrame' | 'endFrame' | 'cancelFile' | 'limiterCeilingDb' | 'loudnessTargetLufs'>;

/** Codec abilities of the current host. */
export interface CodecCapabilities {
    imageDecode: boolean;
    videoDecode: boolean;
    audioDecode: boolean;
    /** H.264 through a system codec (Media Foundation or VideoToolbox). */
    h264Encode: boolean;
    aacEncode: boolean;
    /** The portable MP4 muxer: MJPEG video with PCM16 audio, always present. */
    portableEncode: boolean;
}

/** GPU compositor state as probed at call time. */
export interface GpuCapability {
    status: 'available' | 'unavailable' | 'disabled';
    preferred: 'gpu' | 'cpu';
    adapterName: string;
    backend: string;
}

/**
 * Honest host facts: build provenance, codecs, GPU, GUI and font strategy.
 *
 * A `false` codec or an unavailable GPU means the matching entry point will
 * refuse, not that it will write an empty artifact.
 */
export interface HostCapabilities {
    version: string;
    /** Product brand marker the loader checks against. */
    brand: string;
    sourceRev: string;
    /** Whether the checked-out tree had uncommitted changes at build time. */
    dirty: boolean;
    mediaRev: string;
    profile: string;
    /** Loader ABI revision the addon was compiled against. */
    abiRevision: number;
    /** Entry names registered by this addon. */
    entries: string[];
    platform: string;
    arch: string;
    codec: CodecCapabilities;
    gpu: GpuCapability;
    /** Whether this build can open the WebView workbench. */
    gui: boolean;
    /** Font strategy: this host discovers system faces itself. */
    fonts: string;
    /** Authoring surfaces compiled into this binary. */
    features: Record<string, boolean>;
}

export interface FilmBinding {
    /** What this native build can actually do, probed once per call. */
    capabilities(): HostCapabilities;
    projectNarration(input: string): {
        words: Array<{ text: string; range: [number, number] }>;
        segments: Array<{ at: number; offset: number; duration: number | null }>;
    };
    projectAccents(score: string): Array<{ contact: number; onset: number; frame: number; sample: number }>;
    /** Break measured words into subtitle lines in absolute project frames. */
    alignCues(input: string): { cues: Array<{ range: [number, number]; lines: string[]; text: string }> };
    /** Map measured words onto karaoke highlight ranges over one text content. */
    alignKaraoke(input: string): { color: string; segments: Array<{ start: number; end: number; atFrame: number }> };
    renderProject(options: { project: string; out: string } & RenderOptions): RenderResult;
    monitorTracks(project: string): MonitorTrack[];
    renderAudio(options: { project: string; out: string; selection: string } & AudioRenderOptions): AudioPreview;
    openAudioAudition(options: { project: string; selection: string }): { session: number; sampleRate: number };
    prepareAudioAuditionSeekIndex(options: { session: number } & AudioAuditionSeekOptions): AudioAuditionSeekReport;
    readAudioAudition(options: { session: number; out: string } & AudioAuditionRange): AudioAuditionRead;
    closeAudioAudition(options: { session: number }): boolean;
    previewRange(options: { project: string; out: string } & PreviewRangeOptions): RenderResult;
    previewFrame(options: { project: string; frame: number; out: string }): PreviewResult;
    validateProduction(options: { production: string }): ProductionReport;
    planTasks(options: { production: string }): TaskPlan;
    assetDigest(options: { path: string }): AssetDigest;
    writeStoryboard(options: { project: string; production: string; out: string; only?: string } & StoryboardOptions): { pages: StoryboardPage[] };
    writeComparison(options: { before: string; project: string; production: string; out: string; only?: string } & StoryboardOptions): { path: string; panels: string[]; frames: number[] };
    writeChapters(options: { project: string; production: string; out: string } & StoryboardOptions): StoryboardPage;
    writeSeams(options: { project: string; production: string; out: string } & StoryboardOptions): { path: string; cuts: number };
    writeSceneOverview(options: { project: string; production: string; out: string } & StoryboardOptions): { path: string; scenes: number };
    lookupFrame(options: { production: string; frame: number }): FrameLookup;
    writeContactSheet(options: { project: string; production: string; out: string } & StoryboardOptions): StoryboardPage;
    writeTimeline(options: { project: string; production: string; out: string } & StoryboardOptions): StoryboardPage;
    writeMotionPreview(options: { project: string; production: string; out: string; scale?: number }): RenderResult;
    writeCoverCandidates(options: { project: string; production: string; out: string; count?: number }): { candidates: CoverCandidate[] };
    exportSubtitles(options: { project: string; production: string; format: SubtitleFormat } & SubtitleStyle): SubtitleExport;
    reviseCue(options: { project: string; production: string; cue: string; text: string } & SubtitleStyle): CueRevision;
    inspectDelivery(options: {
        path: string;
        probes?: number;
        expectedSeconds?: number;
        toleranceSeconds?: number;
        expectedWidth?: number;
        expectedHeight?: number;
        loudnessTargetLufs?: number;
        loudnessToleranceLu?: number;
        maxTruePeakDb?: number;
        /** Extra sample times (seconds) appended to the default head-and-tail set. */
        times?: number[];
    }): DeliveryReport;
    checkArchive(options: { root: string; production: string }): ArchiveReport;
    renderWithSubtitles(options: { project: string; production: string; out: string } & SubtitleStyle & Pick<RenderOptions, 'compositor'>): RenderResult;
}
