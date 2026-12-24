export { Film, anim, bands, callout, card, chart, code, colorToken, counter, footnote, glow, grain, image, instance, layer, matte, morph, path, progress, projectAccents, shape, text, video } from './dsl.js';
export type {
    AssetInput,
    AssetKind,
    AssetSource,
    CameraInput,
    CalloutOptions,
    CardOptions,
    ChartOptions,
    CodeOptions,
    ComponentInput,
    CounterOptions,
    CueInput,
    CueLimits,
    CueTiming,
    DeliveryInput,
    FilmOptions,
    FootnoteOptions,
    GlowOptions,
    ItemInput,
    KaraokeHighlight,
    LayerOptions,
    MeasuredCue,
    MorphOptions,
    NodeOptions,
    PanelInput,
    PathOptions,
    PlacedWord,
    ProductionInput,
    SceneInput,
    ShapeOptions,
    ShotInput,
    TaskInput,
    TaskRunInput,
    TaskStatus,
    TextOptions,
    WordInput,
} from './dsl.js';
export type {
    ArchiveReport,
    AssetCheck,
    AssetDigest,
    AssetFingerprint,
    AudioLevel,
    CodecCapabilities,
    CoverCandidate,
    CueRevision,
    DeliveryAudio,
    DeliveryReport,
    FrameLookup,
    GpuCapability,
    HostCapabilities,
    PreviewRangeOptions,
    PreviewResult,
    ProductionCounts,
    ProductionReport,
    RenderOptions,
    AudioRenderOptions,
    RenderResult,
    RenderTimings,
    RecoveredFailure,
    LoudnessStats,
    LimiterStats,
    SceneSpan,
    StoryboardCell,
    StoryboardOptions,
    StoryboardPage,
    SubtitleExport,
    SubtitleFormat,
    SubtitleStyle,
    TaskPlan,
} from './native.js';
export type { RenderCheck } from './verify.js';
export { verifyRender } from './verify.js';
export {
    PROJECT_SCHEMA,
    SESSION_SCHEMA,
    buildSession,
    readManifest,
    resolveProject,
    sessionPath,
    sessionRevision,
    sourceDigest,
    writeSession,
} from './session.js';
export type {
    ProjectManifest,
    ResolvedProject,
    SessionAsset,
    SessionBuild,
    SessionCue,
    SessionInput,
    SessionPanel,
    SessionProject,
    SessionProduction,
    SessionShot,
    SessionSnapshot,
} from './session.js';
export type * from './types.js';
export type { AudioAuditionRange, AudioAuditionRead, AudioAuditionSeekOptions, AudioAuditionSeekReport, AudioAuditionSelection, AudioAuditionSession, AudioPreview, AudioSelection, MonitorTrack } from './audition.js';

import { native } from '../native.js';
import type { ArchiveReport, AssetDigest, DeliveryReport, HostCapabilities } from './native.js';

/** Digest of one file, computed with the function render reports quote.
 *
 *  A production asset's `digest` can be filled from this call and compared
 *  with a render report without translating between hashes. */
export function assetDigest(path: string): AssetDigest {
    return native.assetDigest({ path });
}

/**
 * Probes the native host once: build provenance, codec abilities, GPU state,
 * GUI availability and the font strategy.
 *
 * A host or workbench should disable a control when the matching fact is
 * `false` instead of discovering the failure mid-render.
 */
export function capabilities(): HostCapabilities {
    return native.capabilities();
}

/**
 * Reopens a delivered file and reports what the decoder actually sees.
 *
 * The default sample set spans the video track's own head and tail, so a
 * silent file that only decoded the opening no longer passes. `suspects` is
 * advisory: a dark or held scene is reported, not failed. Pass
 * `expectedSeconds` to also compare the measured length with the length the
 * project declares; `times` adds caller-chosen sample points (seconds) such as
 * the frames around a shot boundary.
 */
export function inspectDelivery(
    path: string,
    probes = 12,
    expectedSeconds?: number,
    toleranceSeconds = 0.5,
    expectedSize?: { width: number; height: number },
    loudnessGate?: { targetLufs: number; toleranceLu?: number; maxTruePeakDb?: number },
    times?: number[],
): DeliveryReport {
    return native.inspectDelivery({
        path,
        probes,
        expectedSeconds,
        toleranceSeconds,
        expectedWidth: expectedSize?.width,
        expectedHeight: expectedSize?.height,
        loudnessTargetLufs: loudnessGate?.targetLufs,
        loudnessToleranceLu: loudnessGate?.toleranceLu,
        maxTruePeakDb: loudnessGate?.maxTruePeakDb,
        times,
    });
}

/**
 * Re-reads every asset of a production under `root` and compares it with the
 * recorded digest.
 *
 * `missing` and `mismatched` are separate so an archive is never built over a
 * hole or a silently replaced file.
 */
export function checkArchive(root: string, production: string | object): ArchiveReport {
    return native.checkArchive({ root, production: typeof production === 'string' ? production : JSON.stringify(production) });
}
