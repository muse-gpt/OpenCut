/**
 * Pure loader contract checks shared by both product bindings.
 *
 * A TypeScript type assertion does not prove the loaded sidecar matches the
 * current host. This module inspects a loaded native addon object at runtime:
 * brand, ABI revision, provenance and every required entry name are checked
 * before first use. A rejected addon reports the version it actually loaded,
 * the real resolved path and the exact missing entries, so the diagnostic is
 * actionable instead of a generic "module not found".
 */

/** Must stay in sync with the Rust `film_host::ABI_REVISION` constant. */
export const ABI_REVISION = 1;

/** Must stay in sync with the Rust `film_host::SHARED_ENTRIES` array. */
export const SHARED_ENTRY_NAMES = [
    'projectAccents',
    'projectNarration',
    'alignCues',
    'alignKaraoke',
    'renderProject',
    'monitorTracks',
    'renderAudio',
    'openAudioAudition',
    'prepareAudioAuditionSeekIndex',
    'readAudioAudition',
    'closeAudioAudition',
    'previewFrame',
    'validateProduction',
    'planTasks',
    'assetDigest',
    'writeStoryboard',
    'writeContactSheet',
    'inspectDelivery',
    'checkArchive',
    'lookupFrame',
    'writeSeams',
    'writeSceneOverview',
    'renderWithSubtitles',
    'writeComparison',
    'writeChapters',
    'reviseCue',
    'exportSubtitles',
    'writeTimeline',
    'writeCoverCandidates',
    'writeMotionPreview',
    'previewRange',
] as const;

/** Provenance facts the Rust addon bakes at build time. */
export interface BindingIdentity {
    version: string;
    brand: string;
    sourceRev: string;
    dirty: boolean;
    mediaRev: string;
    mediaSource: string;
    profile: string;
    abiRevision: number;
}

/** Runtime report the host can print without touching the renderer. */
export interface BindingReport {
    /** Real absolute path the loader resolved to. */
    resolvedPath: string;
    /** Specifier the loader tried (env override or platform package name). */
    specifier: string;
    version: string;
    identity: BindingIdentity;
    /** Shared plus product-specific entries present on the addon. */
    entries: string[];
    /** Stable problems; empty means the addon passed the contract check. */
    problems: string[];
}

export interface InspectionInput {
    binding: unknown;
    resolvedPath: string;
    specifier: string;
    expectedBrand: string;
    expectedEntries: string[];
}

function asObject(value: unknown): Record<string, unknown> {
    return value && typeof value === 'object' ? (value as Record<string, unknown>) : {};
}

/** Call a zero-argument function entry, recording the problem when absent. */
function readCall(obj: Record<string, unknown>, name: string, problems: string[]): unknown {
    const entry = obj[name];
    if (typeof entry !== 'function') {
        problems.push(`missing entry \`${name}\``);
        return undefined;
    }
    try {
        return entry.call(obj);
    } catch (error) {
        problems.push(`entry \`${name}\` failed: ${error instanceof Error ? error.message : String(error)}`);
        return undefined;
    }
}

function asString(value: unknown): string {
    return typeof value === 'string' ? value : typeof value === 'number' ? String(value) : '';
}

function asBool(value: unknown): boolean {
    return typeof value === 'boolean' ? value : false;
}

function asObjectReport(value: unknown): Record<string, unknown> {
    return asObject(value);
}

/**
 * Inspect a loaded addon against the expected brand and entries.
 *
 * The returned `ok` mirrors `problems.length === 0`; callers may either throw
 * the formatted diagnostic or keep the report for the host to display.
 */
export function inspectBinding(input: InspectionInput): { ok: boolean; report: BindingReport } {
    const { binding, resolvedPath, specifier, expectedBrand, expectedEntries } = input;
    const problems: string[] = [];
    const obj = asObject(binding);

    for (const entry of expectedEntries) {
        if (typeof obj[entry] !== 'function') {
            problems.push(`missing entry \`${entry}\``);
        }
    }

    const version = asString(readCall(obj, 'version', problems));
    const brand = asString(readCall(obj, 'brand', problems));
    const build = asObjectReport(readCall(obj, 'build', problems));

    const sourceRev = asString(build.sourceRev);
    const dirty = asBool(build.dirty);
    const mediaRev = asString(build.mediaRev);
    const mediaSource = asString(build.mediaSource);
    const profile = asString(build.profile);
    const abiRevision = typeof build.abiRevision === 'number' ? build.abiRevision : Number.NaN;

    if (brand && brand !== expectedBrand) {
        problems.push(`brand mismatch: loaded \`${brand}\`, expected \`${expectedBrand}\``);
    }
    if (Number.isInteger(abiRevision) && abiRevision !== ABI_REVISION) {
        problems.push(`ABI revision mismatch: loaded ${abiRevision}, expected ${ABI_REVISION}`);
    }
    if (profile !== 'debug' && profile !== 'release') {
        problems.push(`profile \`${profile}\` is neither \`debug\` nor \`release\``);
    }

    const capabilities = asObjectReport(readCall(obj, 'capabilities', problems));
    const reportedEntries = Array.isArray(capabilities.entries)
        ? capabilities.entries.filter((entry): entry is string => typeof entry === 'string')
        : expectedEntries;

    const report: BindingReport = {
        resolvedPath,
        specifier,
        version: version || 'unknown',
        identity: {
            version: version || 'unknown',
            brand: brand || 'unknown',
            sourceRev: sourceRev || 'unknown',
            dirty,
            mediaRev: mediaRev || 'unknown',
            mediaSource,
            profile: profile || 'unknown',
            abiRevision,
        },
        entries: reportedEntries,
        problems,
    };
    return { ok: problems.length === 0, report };
}

/** Format the report as a single stable diagnostic message. */
export function formatDiagnostic(report: BindingReport): string {
    const lines = [
        `Native binding ${report.identity.brand || 'unknown'} failed its contract check:`,
        `  specifier: ${report.specifier}`,
        `  resolved: ${report.resolvedPath}`,
        `  version: ${report.version}`,
        `  sourceRev: ${report.identity.sourceRev}`,
        `  mediaRev: ${report.identity.mediaRev}`,
        `  profile: ${report.identity.profile}`,
        `  dirty: ${report.identity.dirty}`,
        ...report.problems.map((problem) => `  - ${problem}`),
    ];
    return lines.join('\n');
}
