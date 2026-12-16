import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import type { HostCapabilities, SessionInput } from '../dist/index.js';
import { buildSession, resolveProject, sessionPath, writeSession } from '../dist/index.js';

const packageRoot = fileURLToPath(new URL('..', import.meta.url));

function scratch(): string {
    return mkdtempSync(path.join(os.tmpdir(), 'opencut-session-'));
}

function place(root: string, name: string, body: string): string {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, body);
    return file;
}

function manifest(entry: string, extra: Record<string, unknown> = {}): string {
    return `${JSON.stringify({ schema: 'open-cut.project/v0', entry, ...extra }, null, 2)}\n`;
}

/** A snapshot body with no native calls: the pure part of the contract. */
function sessionInput(root: string, overrides: Partial<SessionInput> = {}): SessionInput {
    const resolved = resolveProject(root);
    return {
        resolved,
        project: {
            width: 64,
            height: 36,
            fps: 12,
            durationFrames: 12,
            scenes: [{ id: 'intro', range: [0, 12] }],
            tracks: [],
            irDigest: 'sha256:00',
        },
        production: {
            shots: 1,
            panels: 1,
            cues: 1,
            assets: 1,
            tasks: 0,
            delivery: 0,
            shotList: [
                {
                    id: 's1',
                    scene: 'intro',
                    locked: false,
                    range: [0, 12],
                    panels: [
                        {
                            id: 'p1',
                            range: [0, 6],
                            absolute: [0, 6],
                            purpose: 'show the title',
                            composition: 'centred',
                            dialogue: null,
                            camera: null,
                            sound: null,
                            witness: [],
                            notes: [],
                        },
                    ],
                },
            ],
            cueList: [{ id: 'c1', shot: 's1', range: [0, 6], absolute: [0, 6], text: 'session', speaker: null }],
            assetList: [{ id: 'a1', path: 'assets/plate.png', digest: 'fnv:1' }],
        },
        report: { ok: true, problems: [], counts: { shots: 1, panels: 1, cues: 1, assets: 1, tasks: 0, delivery: 0 } },
        plan: { run: [], fresh: [], problems: [] },
        build: { version: '0.0.1', sourceRev: 'test', dirty: false, mediaRev: 'test', mediaSource: 'test', profile: 'release' },
        capabilities: {} as HostCapabilities,
        sourceDigest: 'sha256:11',
        ...overrides,
    };
}

test('resolveProject reads a manifest and keeps every path inside the root', () => {
    const root = scratch();
    place(root, 'opencut.project.json', manifest('film.mjs', { name: 'Session Fixture', assets: 'assets' }));
    place(root, 'film.mjs', 'export default {};\n');
    const project = resolveProject(root);
    assert.equal(project.root, path.resolve(root));
    assert.equal(project.entry, path.join(path.resolve(root), 'film.mjs'));
    assert.equal(project.name, 'Session Fixture');
    assert.equal(project.output, path.join(path.resolve(root), 'dist'));
    assert.equal(project.assets, path.join(path.resolve(root), 'assets'));
    assert.equal(project.manifest, path.join(path.resolve(root), 'opencut.project.json'));
});

test('resolveProject discovers the only entry candidate in a directory', () => {
    const root = scratch();
    place(root, 'film.ts', 'export default {};\n');
    const project = resolveProject(root);
    assert.equal(project.entry, path.join(path.resolve(root), 'film.ts'));
    assert.equal(project.name, 'film');
    assert.equal(project.output, path.join(path.resolve(root), 'dist'));
    assert.equal(project.assets, null);
    assert.equal(project.manifest, null);
});

test('resolveProject refuses a directory with two entry candidates', () => {
    const root = scratch();
    place(root, 'film.ts', 'export default {};\n');
    place(root, 'film.mjs', 'export default {};\n');
    assert.throws(() => resolveProject(root), /project_entry_ambiguous/);
});

test('resolveProject reports a directory with no entry and no descriptor', () => {
    const root = scratch();
    place(root, 'notes.md', 'nothing to open\n');
    assert.throws(() => resolveProject(root), /project_entry_missing/);
});

test('resolveProject refuses an entry that escapes the project root', () => {
    const root = scratch();
    place(root, 'opencut.project.json', manifest('../outside.ts'));
    place(root, 'film.mjs', 'export default {};\n');
    assert.throws(() => resolveProject(root), /project_path_escape/);
});

test('resolveProject refuses an absolute asset root', () => {
    const root = scratch();
    place(root, 'opencut.project.json', manifest('film.mjs', { assets: path.resolve(root, '..', 'art') }));
    place(root, 'film.mjs', 'export default {};\n');
    assert.throws(() => resolveProject(root), /project_path_escape/);
});

test('resolveProject keeps an explicit module over a descriptor naming another entry', () => {
    const root = scratch();
    place(root, 'opencut.project.json', manifest('film.mjs', { name: 'Declared' }));
    place(root, 'film.mjs', 'export default {};\n');
    const explicit = place(root, 'alt.mjs', 'export default {};\n');
    const project = resolveProject(explicit);
    assert.equal(project.entry, explicit);
    assert.equal(project.root, path.resolve(root));
    assert.equal(project.name, 'Declared');
});

test('resolveProject rejects a descriptor with an unknown schema', () => {
    const root = scratch();
    place(root, 'opencut.project.json', `${JSON.stringify({ schema: 'open-cut.project/v1', entry: 'film.mjs' })}\n`);
    place(root, 'film.mjs', 'export default {};\n');
    assert.throws(() => resolveProject(root), /project_manifest_invalid/);
});

test('writeSession stores one file per revision and refuses a foreign revision', () => {
    const root = scratch();
    place(root, 'film.mjs', 'export default {};\n');
    const snapshot = buildSession(sessionInput(root));
    assert.match(snapshot.revision, /^sha256:[0-9a-f]{64}$/);
    assert.equal(snapshot.entry, 'film.mjs');
    assert.equal(snapshot.sourceDigest, 'sha256:11');

    const file = writeSession(snapshot.root, snapshot);
    assert.equal(file, sessionPath(snapshot.root, snapshot.revision));
    assert.match(file, /\.opencut[\\/]sessions[\\/][0-9a-f]{64}\.json$/);
    const first = readFileSync(file, 'utf8');
    assert.equal(JSON.parse(first).revision, snapshot.revision);
    // Rewriting the same revision must produce identical bytes: the snapshot is
    // cache, so a reload of an unchanged project cannot churn the file.
    assert.equal(writeSession(snapshot.root, snapshot), file);
    assert.equal(readFileSync(file, 'utf8'), first);

    assert.throws(() => sessionPath(snapshot.root, '../../escape'), /session_revision_invalid/);
});

test('the revision follows the project, the book and the asset digests', () => {
    const root = scratch();
    place(root, 'film.mjs', 'export default {};\n');
    const base = buildSession(sessionInput(root));
    const moved = buildSession(sessionInput(root, {
        production: { ...sessionInput(root).production, cues: 2 },
    }));
    assert.notEqual(moved.revision, base.revision);
    const reordered = buildSession(sessionInput(root, {
        production: {
            ...sessionInput(root).production,
            assetList: [
                { id: 'a2', path: 'assets/b.png', digest: 'fnv:2' },
                { id: 'a1', path: 'assets/plate.png', digest: 'fnv:1' },
            ],
        },
    }));
    const swapped = buildSession(sessionInput(root, {
        production: {
            ...sessionInput(root).production,
            assetList: [
                { id: 'a1', path: 'assets/plate.png', digest: 'fnv:1' },
                { id: 'a2', path: 'assets/b.png', digest: 'fnv:2' },
            ],
        },
    }));
    assert.equal(reordered.revision, swapped.revision, 'asset declaration order must not change the revision');
    assert.notEqual(reordered.revision, base.revision);
});

test('the session command writes a snapshot for a project directory', () => {
    const fixture = path.join(packageRoot, 'test', 'fixtures', 'session-project');
    const cli = path.join(packageRoot, 'dist', 'cli.js');
    const run = (): string => execFileSync(process.execPath, [cli, 'session', fixture, '--json'], {
        cwd: packageRoot,
        encoding: 'utf8',
    });

    const first = JSON.parse(run());
    assert.equal(first.ok, true, `session reported ${JSON.stringify(first.session?.report?.problems ?? [])}`);
    const session = first.session;
    assert.equal(session.schema, 'open-cut.session/v0');
    assert.equal(session.name, 'Session Fixture');
    assert.equal(session.entry, 'film.mjs');
    assert.match(session.revision, /^sha256:[0-9a-f]{64}$/);
    assert.match(session.sourceDigest, /^sha256:[0-9a-f]{64}$/);
    assert.equal(session.project.width, 64);
    assert.equal(session.project.height, 36);
    assert.equal(session.project.fps, 12);
    assert.equal(session.project.durationFrames, 12);
    assert.match(session.project.irDigest, /^sha256:[0-9a-f]{64}$/);
    assert.equal(session.production.shots, 1);
    assert.equal(session.production.panels, 1);
    assert.equal(session.production.cues, 1);
    assert.equal(session.production.shotList[0].id, 's1');
    assert.deepEqual(session.production.shotList[0].range, [0, 12]);
    assert.deepEqual(session.production.shotList[0].panels[0].absolute, [0, 6]);
    assert.equal(session.production.cueList[0].text, 'session');
    assert.equal(session.report.ok, true);
    assert.deepEqual(session.plan.problems, []);
    assert.equal(session.capabilities.codec.portableEncode, true);
    assert.equal(typeof session.build.sourceRev, 'string');

    const stored = readFileSync(first.path, 'utf8');
    assert.equal(JSON.parse(stored).revision, session.revision);
    const second = JSON.parse(run());
    assert.equal(second.path, first.path, 'an unchanged project must reuse the same snapshot path');
    assert.equal(readFileSync(second.path, 'utf8'), stored);
});

test('a changed timing basis invalidates the review revision and keeps the picture', () => {
    const fixture = path.join(packageRoot, 'test', 'fixtures', 'session-project');
    const cli = path.join(packageRoot, 'dist', 'cli.js');
    const source = path.join(fixture, 'film.mjs');
    const original = readFileSync(source, 'utf8');
    const run = (): { revision: string; irDigest: string; timing: unknown; path: string } => {
        const answer = JSON.parse(execFileSync(process.execPath, [cli, 'session', fixture, '--json'], {
            cwd: packageRoot,
            encoding: 'utf8',
        }));
        return {
            revision: answer.session.revision,
            irDigest: answer.session.project.irDigest,
            timing: answer.session.production.cueList[0].timing,
            path: answer.path,
        };
    };

    try {
        const manual = run();
        assert.deepEqual(manual.timing, { kind: 'manual', basis: 'fixture' });
        writeFileSync(source, original.replace("kind: 'manual', basis: 'fixture'", "kind: 'estimated', basis: 'model'"));
        const estimated = run();
        assert.deepEqual(estimated.timing, { kind: 'estimated', basis: 'model' });
        assert.notEqual(estimated.revision, manual.revision, 'the approval identity follows the timing judgement');
        assert.notEqual(estimated.path, manual.path);
        assert.equal(estimated.irDigest, manual.irDigest, 'the picture itself is unchanged and may be reused');
    }
    finally {
        writeFileSync(source, original);
    }
});
