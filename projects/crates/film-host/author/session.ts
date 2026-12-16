/**
 * Project discovery and review-session snapshots.
 *
 * A project is a directory: an optional `opencut.project.json`, one film entry
 * module and the files that entry reads. Everything else — the compiled
 * project, the production report, the task plan, the snapshot itself — is
 * derived data rebuilt on every open, so a review page never becomes a second
 * source of truth next to the `.ts` film.
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { MonitorTrack } from './audition.js';
import type { HostCapabilities, ProductionReport, TaskPlan } from './native.js';

/** Schema id of the optional project descriptor. */
export const PROJECT_SCHEMA = 'open-cut.project/v0';

/** Schema id of the review-session snapshot. */
export const SESSION_SCHEMA = 'open-cut.session/v0';

/** Entry module names tried, in order, when a directory declares no entry. */
const ENTRY_CANDIDATES = ['film.ts', 'film.mts', 'film.mjs', 'film.js'];

/** The optional `opencut.project.json` beside a film. It only names the entry. */
export interface ProjectManifest {
    schema: typeof PROJECT_SCHEMA;
    /** Display name; defaults to the entry file name without its extension. */
    name?: string;
    /** Entry module relative to the project root. */
    entry: string;
    /** Delivery directory relative to the project root; defaults to `dist`. */
    output?: string;
    /** Asset root relative to the project root. */
    assets?: string;
}

/** A project resolved to absolute paths that all stay inside one root. */
export interface ResolvedProject {
    /** Absolute project root. Every other path here is inside it. */
    root: string;
    /** Absolute path of the entry module. */
    entry: string;
    /** Display name from the manifest, or the entry file name. */
    name: string;
    /** Absolute delivery directory. */
    output: string;
    /** Absolute asset root, or `null` when the project declares none. */
    assets: string | null;
    /** Absolute path of the manifest that was used, or `null`. */
    manifest: string | null;
}

/** One production asset as the snapshot records it for revision purposes. */
export interface SessionAsset {
    id: string;
    /** Path as declared by the author, relative to the project root. */
    path: string;
    /** Digest recorded when the asset entered the work. */
    digest: string;
}

/** One panel resolved to shot-local and absolute frames. */
export interface SessionPanel {
    id: string;
    range: [number, number];
    absolute: [number, number] | null;
    purpose: string;
    composition: string;
    dialogue: string | null;
    camera: string | null;
    sound: string | null;
    witness: string[];
    notes: string[];
}

/** One shot resolved against the compiled scene timeline. */
export interface SessionShot {
    id: string;
    scene: string;
    locked: boolean;
    /** Absolute half-open frames, or `null` when the referenced scene is missing. */
    range: [number, number] | null;
    panels: SessionPanel[];
}

/** One cue resolved to absolute frames. */
export interface SessionCue {
    id: string;
    shot: string;
    range: [number, number];
    absolute: [number, number] | null;
    text: string;
    speaker: string | null;
    /** Timing judgement behind the cue; part of the review identity. */
    timing: { kind: string; basis: string } | null;
    /** Source or evidence the cue's text was checked against. */
    source: string | null;
}

/** Compiled project facts a snapshot carries, without the item tree. */
export interface SessionProject {
    width: number;
    height: number;
    fps: number;
    /** Exact video clock `[numerator, denominator]` when the film declares one. */
    rationalFps?: [number, number];
    durationFrames: number;
    scenes: Array<{ id: string; range: [number, number] }>;
    /** Audio track identities the core reports for this project. */
    tracks: MonitorTrack[];
    /** Digest of the serialized IR this snapshot was built from. */
    irDigest: string;
}

/** Production book facts: counts, resolved shots and the recorded assets. */
export interface SessionProduction {
    shots: number;
    panels: number;
    cues: number;
    assets: number;
    tasks: number;
    delivery: number;
    /** Full task parameters and delivery rules: the review identity follows
     *  what was approved, not how many entries happened to be declared. */
    taskPlan: unknown[];
    deliveryRules: unknown[];
    shotList: SessionShot[];
    cueList: SessionCue[];
    assetList: SessionAsset[];
}

/** Build provenance of the native binary that produced the snapshot. */
export interface SessionBuild {
    version: string;
    sourceRev: string;
    dirty: boolean;
    mediaRev: string;
    mediaSource: string;
    profile: string;
}

/** Immutable snapshot shared by the native host and the review page. */
export interface SessionSnapshot {
    schema: typeof SESSION_SCHEMA;
    /** Absolute project root. */
    root: string;
    /** Entry module relative to `root`, with `/` separators. */
    entry: string;
    name: string;
    /** Identity of this snapshot: project, book and asset digests. */
    revision: string;
    /** Digest of the entry module and its descriptor. */
    sourceDigest: string;
    project: SessionProject;
    production: SessionProduction;
    report: ProductionReport;
    plan: TaskPlan;
    build: SessionBuild;
    capabilities: HostCapabilities;
    /** Interval the workbench opens with; a host concern, not project truth. */
    preview?: { scale: number; autoPreview: { startFrame: number; endFrame: number } | null };
}

/** Everything `buildSession` needs; the caller owns the native calls. */
export interface SessionInput {
    resolved: ResolvedProject;
    project: SessionProject;
    production: SessionProduction;
    report: ProductionReport;
    plan: TaskPlan;
    build: SessionBuild;
    capabilities: HostCapabilities;
    /** Digest from `sourceDigest(resolved.entry, resolved.manifest)`. */
    sourceDigest: string;
    preview?: SessionSnapshot['preview'];
}

function reject(code: string, message: string): never {
    throw new Error(`${code}: ${message}`);
}

function detail(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
}

/**
 * Resolves a value declared relative to `root`.
 *
 * An absolute path or a `..` escape is an authoring error, not something to
 * clamp: a project that points outside its own directory cannot be archived.
 */
function inside(root: string, value: string, field: string): string {
    if (value.trim().length === 0) {
        reject('project_path_invalid', `${field} is empty`);
    }
    if (path.isAbsolute(value) || /^[a-zA-Z]:[\\/]/.test(value)) {
        reject('project_path_escape', `${field} \`${value}\` must be relative to the project root`);
    }
    const resolved = path.resolve(root, value);
    const relative = path.relative(root, resolved);
    if (relative.length === 0 || relative.startsWith('..') || path.isAbsolute(relative)) {
        reject('project_path_escape', `${field} \`${value}\` escapes the project root`);
    }
    return resolved;
}

/** Reads and validates one `opencut.project.json`. */
export function readManifest(file: string): ProjectManifest {
    let text: string;
    try {
        text = readFileSync(file, 'utf8');
    }
    catch (error) {
        reject('project_manifest_invalid', `${file}: ${detail(error)}`);
    }
    let raw: unknown;
    try {
        raw = JSON.parse(text);
    }
    catch (error) {
        reject('project_manifest_invalid', `${file}: ${detail(error)}`);
    }
    if (raw === null || typeof raw !== 'object' || Array.isArray(raw)) {
        reject('project_manifest_invalid', `${file}: expected a JSON object`);
    }
    const manifest = raw as Record<string, unknown>;
    if (manifest.schema !== PROJECT_SCHEMA) {
        reject(
            'project_manifest_invalid',
            `${file}: schema must be \`${PROJECT_SCHEMA}\`, got ${JSON.stringify(manifest.schema)}`,
        );
    }
    if (typeof manifest.entry !== 'string' || manifest.entry.trim().length === 0) {
        reject('project_manifest_invalid', `${file}: entry must be a non-empty relative path`);
    }
    for (const field of ['name', 'output', 'assets'] as const) {
        const value = manifest[field];
        if (value !== undefined && (typeof value !== 'string' || value.trim().length === 0)) {
            reject('project_manifest_invalid', `${file}: ${field} must be a non-empty string`);
        }
    }
    return manifest as unknown as ProjectManifest;
}

/**
 * Resolves a project directory or a film module.
 *
 * Discovery order inside a directory: `opencut.project.json` → the only entry
 * candidate → `project_entry_ambiguous`. An explicit module wins over a
 * descriptor that names another entry, so existing scripts keep working.
 */
export function resolveProject(input: string): ResolvedProject {
    const absolute = path.resolve(input);
    if (!existsSync(absolute)) {
        reject('project_entry_missing', `${input} does not exist`);
    }
    const info = statSync(absolute);
    if (!info.isDirectory() && !info.isFile()) {
        reject('project_entry_missing', `${absolute} is neither a directory nor a film entry`);
    }
    const root = info.isDirectory() ? absolute : path.dirname(absolute);
    const manifestFile = path.join(root, 'opencut.project.json');
    const manifest = existsSync(manifestFile) ? readManifest(manifestFile) : null;
    let entry: string;
    if (info.isFile()) {
        entry = absolute;
    }
    else if (manifest !== null) {
        entry = inside(root, manifest.entry, 'entry');
    }
    else {
        const [only, ...rest] = ENTRY_CANDIDATES.filter((name) => existsSync(path.join(root, name)));
        if (only === undefined) {
            reject(
                'project_entry_missing',
                `${root} has no opencut.project.json and none of ${ENTRY_CANDIDATES.join(', ')}`,
            );
        }
        if (rest.length > 0) {
            reject('project_entry_ambiguous', `${root} has ${[only, ...rest].join(', ')}; declare one entry in opencut.project.json`);
        }
        entry = path.join(root, only);
    }
    if (!existsSync(entry)) {
        reject('project_entry_missing', `${entry} does not exist`);
    }
    return {
        root,
        entry,
        name: manifest?.name ?? path.basename(entry, path.extname(entry)),
        output: inside(root, manifest?.output ?? 'dist', 'output'),
        assets: manifest?.assets === undefined ? null : inside(root, manifest.assets, 'assets'),
        manifest: manifest === null ? null : manifestFile,
    };
}

/**
 * Digest of the entry module and the descriptor that chose it.
 *
 * This is what separates "the source changed but the picture did not" from
 * "the output changed": the revision covers the compiled result, this covers
 * the text a person edited.
 */
export function sourceDigest(entry: string, manifest: string | null = null): string {
    const hash = createHash('sha256');
    hash.update(readFileSync(entry));
    hash.update('\0');
    if (manifest !== null) {
        hash.update(readFileSync(manifest));
    }
    return `sha256:${hash.digest('hex')}`;
}

/**
 * Revision of a snapshot: the compiled project, the book and every asset digest.
 *
 * Asset entries are hashed in id order and skipped inside the book body, so
 * reordering the declarations never changes the identity of a work that is
 * materially the same.
 */
export function sessionRevision(parts: { project: unknown; production: unknown; assets: SessionAsset[] }): string {
    const hash = createHash('sha256');
    hash.update(JSON.stringify(parts.project));
    hash.update('\0');
    hash.update(JSON.stringify(withoutAssets(parts.production)));
    hash.update('\0');
    const ordered = [...parts.assets].sort((left, right) => (left.id < right.id ? -1 : left.id > right.id ? 1 : 0));
    for (const asset of ordered) {
        hash.update(`${asset.id}\0${asset.path}\0${asset.digest}\0`);
    }
    return `sha256:${hash.digest('hex')}`;
}

/** The book body without its asset list, which is hashed on its own. */
function withoutAssets(production: unknown): unknown {
    if (production === null || typeof production !== 'object' || Array.isArray(production)) {
        return production;
    }
    const body = { ...(production as Record<string, unknown>) };
    delete body.assetList;
    return body;
}

/** Assembles a snapshot and computes its revision. */
export function buildSession(input: SessionInput): SessionSnapshot {
    const revision = sessionRevision({
        project: input.project,
        production: input.production,
        assets: input.production.assetList,
    });
    return {
        schema: SESSION_SCHEMA,
        root: input.resolved.root,
        entry: path.relative(input.resolved.root, input.resolved.entry).split(path.sep).join('/'),
        name: input.resolved.name,
        revision,
        sourceDigest: input.sourceDigest,
        project: input.project,
        production: input.production,
        report: input.report,
        plan: input.plan,
        build: input.build,
        capabilities: input.capabilities,
        ...(input.preview === undefined ? {} : { preview: input.preview }),
    };
}

/** Absolute path of the snapshot file a revision owns. */
export function sessionPath(root: string, revision: string): string {
    if (!path.isAbsolute(root)) {
        reject('project_root_invalid', `${root} is not an absolute project root`);
    }
    const hex = revision.startsWith('sha256:') ? revision.slice('sha256:'.length) : '';
    if (!/^[0-9a-f]{16,128}$/.test(hex)) {
        reject('session_revision_invalid', `\`${revision}\` is not a sha256 revision`);
    }
    return path.join(root, '.opencut', 'sessions', `${hex}.json`);
}

/**
 * Writes a snapshot under `<root>/.opencut/sessions` and returns its path.
 *
 * Snapshots are cache, not an artifact: rewriting the same revision overwrites
 * identical bytes, and deleting the directory loses nothing but the cache.
 */
export function writeSession(root: string, snapshot: SessionSnapshot): string {
    const file = sessionPath(root, snapshot.revision);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, `${JSON.stringify(snapshot, null, 2)}\n`);
    return file;
}
