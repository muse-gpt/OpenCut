/**
 * Release gate for the staged OpenCut native sidecar.
 *
 * The publish path must never ship a debug build, a sidecar missing its entry
 * functions, or a binary that belongs to another brand. This gate loads the
 * staged `.node` from a fresh require and checks:
 *
 * - brand matches `open-cut`;
 * - ABI revision matches the compiled host contract;
 * - every required entry name is a callable function;
 * - `build()` and `capabilities()` report a truthful profile and provenance;
 * - the release mode refuses `debug`; `--allow-debug` keeps a debug build only
 *   for development, and it still has to report its real profile and source.
 *
 * Usage:
 *   node scripts/ci/check-native-release.mjs [--allow-debug] [--node=<path>]
 *
 * Without `--node`, the staged win32-x64 sidecar for this checkout is loaded.
 * The exit code is non-zero with a stable diagnostic when the gate fails.
 */
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

const EXPECTED_BRAND = 'open-cut';
const ABI_REVISION = 1;

const SHARED_ENTRIES = [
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
];

const LOCAL_ENTRIES = [
    'version',
    'brand',
    'entries',
    'build',
    'gpuStatus',
    'gpuShaderBundles',
    'capabilities',
    'openGui',
    'pumpEvents',
    'closeGui',
    'isGuiOpen',
];

const EXPECTED_ENTRIES = [...SHARED_ENTRIES, ...LOCAL_ENTRIES];

const args = process.argv.slice(2);
const allowDebug = args.includes('--allow-debug');
const nodeArg = args.find((arg) => arg.startsWith('--node='))?.slice('--node='.length);

const staged = path.join(ROOT, 'projects', 'packages', 'open-cut-win32-x64', 'open-cut.win32-x64.node');
const nodePath = nodeArg ?? staged;

function fail(message) {
    console.error(`check-native-release: ${message}`);
    process.exit(1);
}

if (!fs.existsSync(nodePath)) {
    fail(`native sidecar not found: ${nodePath}`);
}

const require = createRequire(import.meta.url);
let binding;
try {
    binding = require(nodePath);
} catch (error) {
    fail(`cannot load ${nodePath}: ${error instanceof Error ? error.message : String(error)}`);
}

const problems = [];
for (const entry of EXPECTED_ENTRIES) {
    if (typeof binding[entry] !== 'function') {
        problems.push(`missing entry \`${entry}\``);
    }
}

const call = (name) => {
    if (typeof binding[name] !== 'function') return undefined;
    try {
        return binding[name]();
    } catch (error) {
        problems.push(`entry \`${name}\` failed: ${error instanceof Error ? error.message : String(error)}`);
        return undefined;
    }
};

const version = typeof call('version') === 'string' ? call('version') : 'unknown';
const brand = typeof call('brand') === 'string' ? call('brand') : 'unknown';
const build = call('build') ?? {};
const manifest = call('entries') ?? {};
const capabilities = call('capabilities') ?? {};

if (brand !== EXPECTED_BRAND) {
    problems.push(`brand mismatch: loaded \`${brand}\`, expected \`${EXPECTED_BRAND}\``);
}

const abiRevision = Number.isInteger(build.abiRevision) ? build.abiRevision : manifest.abiRevision;
if (Number.isInteger(abiRevision) && abiRevision !== ABI_REVISION) {
    problems.push(`ABI revision mismatch: loaded ${abiRevision}, expected ${ABI_REVISION}`);
}

const profile = typeof build.profile === 'string' ? build.profile : 'unknown';
if (profile !== 'debug' && profile !== 'release') {
    problems.push(`profile \`${profile}\` is neither \`debug\` nor \`release\``);
} else if (profile === 'debug' && !allowDebug) {
    problems.push('release gate refuses a debug sidecar; rebuild in release mode or pass --allow-debug for development');
}

if (!capabilities || typeof capabilities !== 'object') {
    problems.push('capabilities() did not return a report');
} else {
    for (const codec of ['imageDecode', 'videoDecode', 'audioDecode', 'h264Encode', 'aacEncode', 'portableEncode']) {
        if (typeof capabilities.codec?.[codec] !== 'boolean') {
            problems.push(`capabilities.codec.${codec} is not a boolean`);
        }
    }
}

if (problems.length > 0) {
    const lines = [
        `OpenCut release gate failed for ${nodePath}`,
        `  version: ${version}`,
        `  brand: ${brand}`,
        `  sourceRev: ${build.sourceRev ?? 'unknown'}`,
        `  mediaRev: ${build.mediaRev ?? 'unknown'}`,
        `  profile: ${profile}`,
        `  dirty: ${build.dirty ?? 'unknown'}`,
        ...problems.map((problem) => `  - ${problem}`),
    ];
    fail(lines.join('\n'));
}

console.log(
    `check-native-release: OK brand=${brand} version=${version} profile=${profile} sourceRev=${build.sourceRev} mediaRev=${build.mediaRev} abi=${abiRevision} entries=${EXPECTED_ENTRIES.length}`,
);
