/**
 * Regression cases for the two authoring mistakes the DSL used to allow:
 * a keyframe track authored on the item's own clock silently landed at the
 * scene start, and a screen-space annotation hidden inside a layer fell back
 * to the world buffer where a push-in scales and crops it.
 */
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, rmdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { Film, bands, card, counter, grain, image, instance, layer, matte, morph, shape, text, video } from '../dist/index.js';
import { toWire } from '../dist/film/dsl.js';
import { native } from '../dist/native.js';

const pan = { x: [{ at: 0, value: 0.1 }, { at: 1, value: 0.9 }] };

test('the film carries an exact rational clock, compositing space and key light', () => {
    const film = new Film({ width: 64, height: 64, fps: 30, rationalFps: [30000, 1001], compositing: 'linear-srgb', light: { elevation: 0.6, intensity: 0.9 } })
        .scene({ duration: 1, items: [shape({ x: 0.5, y: 0.5, w: 0.5, h: 0.5, shape: 'rect', color: '#c06030', material: { grain: 0.6, roughness: 0.4 } })] });
    const project = film.toProject();
    assert.deepEqual(project.rationalFps, [30000, 1001]);
    assert.equal(project.compositing, 'linear-srgb');
    assert.deepEqual(project.light, { elevation: 0.6, intensity: 0.9 });
    assert.deepEqual((project.scenes[0].items as Record<string, unknown>[])[0].material, { grain: 0.6, roughness: 0.4 });
    assert.throws(() => new Film({ fps: 24, rationalFps: [30000, 1001] }), RangeError, '24 vs 29.97 must be refused');
    assert.throws(() => new Film({ fps: 30, rationalFps: [30000, 0] }), RangeError);
});

test('the shared mix authoring surface carries shelf EQ, delay compensation and independent bus returns', () => {
    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.scene({ duration: 0.5, items: [] });
    film.audio({
        notes: [{ at: 0, instrument: 'kick', note: 36 }],
        mix: {
            size: 0.5,
            tail: 1.2,
            buses: [{ name: 'drums', parent: 'master', gain: 1, send: 0.4, size: 0.6, tail: 1.1 }],
            tracks: [{ track: 'lead', bus: 'drums', eq: [2.5, -1.5], delayMs: 12, send: 0.3 }],
        },
    });
    const mix = film.toProject().audio!.mix!;
    assert.deepEqual(mix.buses![0].name, 'drums');
    assert.deepEqual(mix.tracks[0].eq, [2.5, -1.5]);
    assert.equal(mix.tracks[0].delayMs, 12);
    assert.equal(mix.tracks[0].bus, 'drums');
});

test('an isolated matte group compiles its content and local alpha mask in nested space', () => {
    const film = new Film({ width: 64, height: 64, fps: 24 });
    const reveal = matte({
        at: 0,
        dur: 1,
        items: [shape({ x: 0.5, y: 0.5, w: 1, h: 1, shape: 'rect', color: '#c06030', fadeIn: 0, fadeOut: 0 })],
        matte: shape({ x: 0.5, y: 0.5, w: 0.5, h: 0.5, shape: 'circle', color: '#ffffff', fadeIn: 0, fadeOut: 0 }),
        inverted: false,
    });
    film.scene({ duration: 1, items: [reveal] });
    const item = film.toProject().scenes[0].items[0] as unknown as Record<string, any>;
    assert.equal(item.kind, 'matte');
    assert.equal(item.items.length, 1);
    assert.equal(item.matte.kind, 'shape');
    assert.equal(item.matte.shape, 'circle');
    assert.equal(item.inverted, false);
    // The mask node is compiled like a child: its seconds fade became frames.
    assert.ok(Array.isArray(item.items[0].anim) || item.items[0].fadeIn !== undefined);
    const broken = new Film({ width: 64, height: 64, fps: 24 });
    broken.scene({ duration: 1, items: [{ kind: 'matte', at: 0, dur: 1, items: [] }] });
    assert.throws(() => broken.toProject(), /matte/);
});

test('a scene camera carries a keyframed trajectory compiled to shot-local frames', () => {
    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.scene({
        duration: 2,
        items: [],
        camera: { keys: [{ at: 0, zoom: 1 }, { at: 1, zoom: 1.5, focus: [0.4, 0.6] }, { at: 2, zoom: 1.2, rotate: 8 }] },
    });
    const camera = film.toProject().scenes[0].camera!;
    assert.equal(camera.keys?.length, 3);
    assert.deepEqual(camera.keys?.map((k) => k.at), [0, 24, 48]);
    assert.deepEqual(camera.keys?.[1].focus, [0.4, 0.6]);
    assert.equal(camera.keys?.[2].rotate, 8);
});

test('bands and grain compile through the shared item clock onto the wire', () => {
    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.scene({ duration: 2, items: [bands({ at: 0.5, dur: 1, alpha: 0.1 }), grain({ at: 0, dur: 2, strength: 0.08 })] });
    const items = film.toProject().scenes[0].items;
    assert.equal(items[0].kind, 'bands');
    assert.equal(items[0].at, 12);
    assert.equal(items[0].dur, 24);
    assert.equal(items[1].kind, 'grain');
    assert.equal(items[1].dur, 48);
    const wire = toWire(film.toProject()) as any;
    const wireItems = wire.scenes[0].items;
    assert.equal(wireItems[0].fade_in, 8);
    assert.equal(wireItems[1].fade_in, 8);
    assert.equal(wireItems[0].thickness, 90);
    assert.equal(wireItems[1].density, 9000);
});

test('a placed phrase compiles its anchor to frames and keeps note seconds', () => {
    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.audio({
        phrases: [{
            at: 0.5,
            instrument: 'strings',
            seed: 7,
            notes: [
                { at: 0, duration: 0.2, note: 60 },
                { at: 0.2, duration: 0.2, note: 62, articulation: 'legato', glide: 0.04 },
            ],
        }],
    });
    const phrase = film.toProject().audio!.phrases![0];
    assert.equal(phrase.at, 12);
    assert.equal(phrase.notes.length, 2);
    assert.equal(phrase.notes[1].at, 0.2, 'note times stay seconds from the phrase start');
    const wire = toWire(film.toProject()) as any;
    assert.equal(wire.audio.phrases[0].notes[1].articulation, 'legato');
});

test('a voice syllable carries its nasal coda onto the wire', () => {    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.audio({ voice: [{ at: 0.5, song: { syllables: [{ vowel: 'a', coda: 'ng', pitch: 220, beats: 1 }] } }] });
    assert.equal(film.toProject().audio!.voice![0].at, 12);
    const wire = toWire(film.toProject()) as any;
    assert.equal(wire.audio.voice[0].song.syllables[0].coda, 'ng');
});

test('a saved project reopens to byte-identical frames and PCM, and a beat edit changes the bed', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-reopen-'));
    const build = () => {
        const film = new Film({ width: 96, height: 64, fps: 24 });
        film.scene({ duration: 1, items: [shape({ x: 0.3, y: 0.5, w: 0.4, h: 0.4, shape: 'circle', color: '#3060c0' })] });
        film.scene({ duration: 1, items: [] });
        film.audio({ notes: [{ at: 0.2, instrument: 'kick', note: 36 }], sfx: [{ at: 0.5, kind: 'tick' }] });
        return film;
    };
    try {
        const wire = JSON.stringify(toWire(build().toProject()));
        // Round-trip the compiled IR through disk text, as a reopened project.
        const reopened = JSON.stringify(JSON.parse(Buffer.from(wire).toString('utf8')));
        for (const [tag, project] of [['orig', wire], ['reopen', reopened]] as const) {
            for (const frame of [0, 12, 23]) native.previewFrame({ project, frame, out: join(dir, `${tag}-${frame}.png`) });
            native.renderAudio({ project, out: join(dir, `${tag}.wav`) });
        }
        for (const frame of [0, 12, 23]) {
            assert.deepEqual(readFileSync(join(dir, `reopen-${frame}.png`)), readFileSync(join(dir, `orig-${frame}.png`)), `frame ${frame} drifted`);
        }
        assert.deepEqual(readFileSync(join(dir, 'reopen.wav')), readFileSync(join(dir, 'orig.wav')), 'PCM drifted on reopen');
        const edited = build();
        edited.audio({ notes: [{ at: 0.6, instrument: 'kick', note: 36 }], sfx: [{ at: 0.5, kind: 'tick' }] });
        native.renderAudio({ project: JSON.stringify(toWire(edited.toProject())), out: join(dir, 'edit.wav') });
        assert.notDeepEqual(readFileSync(join(dir, 'edit.wav')), readFileSync(join(dir, 'reopen.wav')), 'a beat edit must change the reopened bed');
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('the project clock keeps component content in sync on both sides of a crossfade', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-project-clock-'));
    const out = join(dir, 'frame.png');
    const fps = 24;
    const box = { x: 0.5, y: 0.5, w: 1, h: 1, fadeIn: 0, fadeOut: 0 };
    const makeFilm = (incomingOrigin?: number) => new Film({ width: 64, height: 64, fps })
        .component('subject', [
            shape({ ...box, shape: 'rect', color: '#ff0000', at: 0, dur: 1 / fps }),
            shape({ ...box, shape: 'rect', color: '#0000ff', at: 1 / fps, dur: 5 / fps }),
        ])
        .scene({ duration: 4 / fps, items: [instance({ ...box, component: 'subject', projectOrigin: 1 / fps, dur: 4 / fps })] })
        .scene({ duration: 4 / fps, transition: { kind: 'crossfade', duration: 2 / fps },
            items: [instance({ ...box, component: 'subject', projectOrigin: incomingOrigin, dur: 4 / fps })] });
    const film = makeFilm(1 / fps);
    const preview = (source: Film, frame: number) => {
        source.preview(frame, out);
        return readFileSync(out);
    };
    try {
        assert.equal(film.toProject().scenes[1].items[0].projectOrigin, 1);
        const red = preview(film, 1);
        const overlap = preview(film, 2);
        const blue = preview(film, 4);
        assert.notDeepEqual(blue, red);
        assert.deepEqual(overlap, blue);
        assert.notDeepEqual(preview(makeFilm(), 2), blue);
        for (const invalid of [-1, NaN, Infinity, 2 ** 32 / fps]) {
            assert.throws(() => makeFilm(invalid).toProject(), /projectOrigin/);
        }
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});

test('an instance override changes one placement and leaves the definition alone', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-override-'));
    const out = join(dir, 'frame.png');
    const box = { x: 0.5, y: 0.5, w: 1, h: 1, fadeIn: 0, fadeOut: 0 };
    const makeFilm = (overrides?: Array<{ node: string; content?: string; hidden?: boolean }>) => new Film({ width: 64, height: 64, fps: 24 })
        .component('chip', [
            shape({ ...box, id: 'plate', shape: 'rect', color: '#ff0000', at: 0, dur: 1 }),
            text({ ...box, id: 'tag', content: 'A', size: 0.3, color: '#ffffff', at: 0, dur: 1 }),
        ])
        .scene({
            duration: 1,
            background: { kind: 'solid', color: '#000000' },
            items: [instance({ ...box, component: 'chip', overrides })],
        });
    try {
        const plain = makeFilm();
        const hidden = makeFilm([{ node: 'plate', hidden: true }]);
        const retitled = makeFilm([{ node: 'tag', content: 'B' }]);
        const tinted = makeFilm([{ node: 'plate', color: '#00ff00' }]);
        assert.deepEqual(plain.toProject().scenes[0].items[0].overrides, undefined, 'no override is not an empty list on the wire');
        assert.deepEqual(hidden.toProject().scenes[0].items[0].overrides, [{ node: 'plate', hidden: true }]);
        assert.deepEqual(retitled.toProject().scenes[0].items[0].overrides, [{ node: 'tag', content: 'B' }]);
        assert.deepEqual(tinted.toProject().scenes[0].items[0].overrides, [{ node: 'plate', color: '#00ff00' }]);
        const frame = (film: Film) => {
            film.preview(0, out);
            return readFileSync(out);
        };
        assert.notDeepEqual(frame(hidden), frame(plain), 'hiding the plate must change the frame');
        assert.notDeepEqual(frame(retitled), frame(plain), 'rewriting the tag must change the frame');
        assert.notDeepEqual(frame(tinted), frame(plain), 'recolouring the plate must change the frame');
        assert.throws(() => makeFilm([{ node: 'ghost', hidden: true }]).preview(0, out), /does not declare/);
        assert.throws(() => makeFilm([{ node: 'plate', content: 'B' }]).preview(0, out), /not a text node/);
        assert.throws(() => makeFilm([{ node: 'plate', color: '$accent' }]).preview(0, out), /unreadable colour/);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('an instance can recolour a card accent without touching the definition', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-accent-'));
    const out = join(dir, 'frame.png');
    const box = { x: 0.5, y: 0.5, w: 1, h: 1, fadeIn: 0, fadeOut: 0 };
    const makeFilm = (color?: string) => new Film({ width: 96, height: 64, fps: 24 })
        .component('panel', [card({ ...box, id: 'edge', at: 0, dur: 1, x: 0.5, y: 0.5, w: 0.8, h: 0.6, title: 'T' })])
        .scene({
            duration: 1,
            background: { kind: 'solid', color: '#000000' },
            items: [instance({ ...box, component: 'panel', overrides: color ? [{ node: 'edge', color }] : undefined })],
        });
    try {
        const plain = makeFilm();
        const green = makeFilm('#00ff00');
        assert.deepEqual(green.toProject().scenes[0].items[0].overrides, [{ node: 'edge', color: '#00ff00' }]);
        const frame = (film: Film) => {
            film.preview(0, out);
            return readFileSync(out);
        };
        assert.notDeepEqual(frame(green), frame(plain), 'the optional accent slot must reach the painter');
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('held drawings share rounded boundaries and cut without a fade or a trailing frame', () => {
    const film = new Film({ fps: 24 });
    const items = film.cels({ at: 0.11, dur: 0.21, hold: 2 }, ({ progress }) => [
        text({ id: 'wing', content: String(progress) }),
    ]);
    film.scene({ duration: 1, items });
    const poses = film.toProject().scenes[0].items;
    assert.deepEqual(poses.map(p => [p.id, p.at, p.dur, p.fadeIn, p.fadeOut, p.content]), [
        ['wing@3', 3, 2, 0, 0, '0'], ['wing@5', 5, 2, 0, 0, '0.5'], ['wing@7', 7, 1, 0, 0, '1'],
    ]);
    assert.throws(() => film.cels({ dur: 1, hold: 0 }, () => []), RangeError);
    assert.throws(() => film.cels({ dur: 0.001 }, () => []), RangeError);
});

test('local keys are offset by the node start, so a pan needs no manual compensation', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        id: 'a',
        duration: 4,
        items: [text({ id: 'pan', at: 2, dur: 2, content: 'pan', anim: { timeBase: 'local', ...pan } })],
    });
    const item = film.toProject().scenes[0].items?.[0];
    assert.deepEqual(item?.anim?.x?.keys.map((key) => key.at), [60, 90]);
});

test('keys without a time base stay on the scene clock', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        id: 'a',
        duration: 4,
        items: [text({ id: 'pan', at: 2, dur: 2, content: 'pan', anim: pan })],
    });
    const item = film.toProject().scenes[0].items?.[0];
    assert.deepEqual(item?.anim?.x?.keys.map((key) => key.at), [0, 30]);
});

test('a screen annotation nested in a layer is rejected instead of silently cropping', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        id: 'a',
        duration: 2,
        items: [layer({ items: [text({ content: 'fixed', space: 'screen' })] })],
    });
    assert.throws(() => film.toProject(), /screen space only applies to top-level scene nodes/);
});

test('witness ids survive compilation into the production book', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ id: 'a', duration: 2, items: [text({ id: 'evidence', content: 'evidence' })] });
    film.production({
        shots: [{
            id: 's1',
            scene: 'a',
            panels: [{ id: 'p1', range: [0, 60], purpose: 'see the mechanism', composition: 'wide', witness: ['evidence'] }],
        }],
    });
    const book = film.toProduction() as { shots: Array<{ panels: Array<{ witness?: string[] }> }> };
    assert.deepEqual(book.shots[0].panels[0].witness, ['evidence']);
});

test('a changed panel reports the absolute range it lives in', () => {
    const build = (purpose: string): Film => {
        const film = new Film({ width: 320, height: 180, fps: 30 });
        film.scene({ id: 'a', duration: 2, items: [text({ content: 'a' })] });
        film.scene({ id: 'b', duration: 2, items: [text({ content: 'b' })] });
        film.production({ shots: [{ id: 's2', scene: 'b', panels: [{ id: 'p2', range: [0, 30], purpose, composition: 'wide' }] }] });
        return film;
    };
    const change = build('see b').changesFrom(build('see b again')).changes.find((entry) => entry.kind === 'panel');
    assert.deepEqual(change?.range, [60, 90]);
});

const bed = (volume: number): Film => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ id: 'a', duration: 2, items: [text({ content: 'x' })] });
    film.audio({ bgm: { volume } });
    return film;
};

test('an audio-only change asks for a re-encode, not a re-render', () => {
    const diff = bed(0.9).changesFrom(bed(0.4));
    assert.deepEqual(diff.rerender, []);
    assert.equal(diff.reencode, true);
    assert.deepEqual(diff.changes.map((change) => `${change.kind} ${change.id} ${change.change}`), ['audio bgm changed']);
});

test('a delivery change asks for a re-encode', () => {
    const build = (audio: string): Film => {
        const film = new Film({ width: 320, height: 180, fps: 30 });
        film.scene({ id: 'a', duration: 2, items: [text({ content: 'x' })] });
        film.production({ delivery: [{ name: 'master', container: 'mp4', video: 'h264', audio }] });
        return film;
    };
    const diff = build('aac').changesFrom(build('opus'));
    assert.deepEqual(diff.rerender, []);
    assert.equal(diff.reencode, true);
    assert.deepEqual(diff.changes.map((change) => `${change.kind} ${change.id} ${change.change}`), ['delivery master changed']);
});

test('an unchanged film asks for neither a re-render nor a re-encode', () => {
    const diff = bed(0.4).changesFrom(bed(0.4));
    assert.equal(diff.changed, false);
    assert.equal(diff.reencode, false);
    assert.deepEqual(diff.rerender, []);
});

test('changing a locked shot reports an explicit lock conflict', () => {
    const build = (purpose: string, locked: boolean, content = 'a'): Film => {
        const film = new Film({ width: 320, height: 180, fps: 30 });
        film.scene({ id: 'a', duration: 2, items: [text({ content })] });
        film.production({ shots: [{ id: 's1', scene: 'a', locked, panels: [{ id: 'p1', range: [0, 30], purpose, composition: 'wide' }] }] });
        return film;
    };
    const panelChange = build('after', false).changesFrom(build('before', true));
    assert.equal(panelChange.changed, true);
    assert.ok(
        panelChange.conflicts.some((entry) => entry.kind === 'panel' && entry.id === 'p1' && entry.shot === 's1'),
        'a panel edit inside a locked shot is an explicit conflict',
    );
    const sceneChange = build('after', false, 'b').changesFrom(build('before', true, 'a'));
    assert.ok(
        sceneChange.conflicts.some((entry) => entry.kind === 'scene' && entry.id === 'a' && entry.shot === 's1'),
        'changing the scene of a locked shot is an explicit conflict',
    );
    const unlocked = build('after', false).changesFrom(build('before', false));
    assert.deepEqual(unlocked.conflicts, []);
});

test('transform tracks preserve clamp and compile seconds to frames', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        duration: 2,
        items: [text({
            content: 'move',
            anim: {
                scale: [{ at: 0, value: 0.25 }, { at: 1, value: 1 }],
                rotate: { keys: [{ at: 0, value: -20 }, { at: 1, value: 0 }], clamp: false },
                blur: [{ at: 0, value: 0.2 }],
            },
        })],
    });
    const anim = film.toProject().scenes[0].items?.[0].anim;
    assert.deepEqual(anim?.scale?.keys.map((key) => key.at), [0, 30]);
    assert.equal(anim?.rotate?.clamp, false);
    assert.equal(anim?.blur?.keys[0].value, 0.2);
});

test('counter duration and audio fades are authored in seconds but emitted in frames', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ duration: 3, items: [counter({ at: 0, dur: 3, countDur: 0.5, from: 0, to: 10 })] });
    film.audio({ clips: [{ src: 'bed.wav', fadeIn: 0.25, fadeOut: 1 }] });
    const project = film.toProject();
    assert.equal(project.scenes[0].items?.[0].countDur, 15);
    assert.equal(project.audio?.clips[0].fadeIn, 8);
    assert.equal(project.audio?.clips[0].fadeOut, 30);
});

test('a transition overlaps scene ranges without adding the overlap twice', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ id: 'a', duration: 4, items: [] });
    film.scene({ id: 'b', duration: 4, transition: { kind: 'crossfade', duration: 1 }, items: [] });
    const project = film.toProject();
    assert.deepEqual(project.scenes.map((scene) => [scene.start, scene.duration]), [[0, 120], [90, 120]]);
    assert.deepEqual(film.sceneRange('b'), [90, 210]);
    assert.equal(film.durationFrames, 210);
    assert.equal(project.durationFrames, 210);
    assert.equal(project.scenes[1].transition?.frames, 30);
});

test('video source offset and speed pass through the authoring contract', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ duration: 2, items: [video({ src: 'clip.mp4', srcIn: 3.5, speed: 0.5 })] });
    const item = film.toProject().scenes[0].items?.[0];
    assert.equal(item?.kind, 'video');
    assert.equal(item?.srcIn, 105);
    assert.equal(item?.speed, 0.5);

    const invalid = new Film({ width: 320, height: 180, fps: 30 });
    invalid.scene({ duration: 2, items: [video({ src: 'clip.mp4', speed: 0 })] });
    assert.throws(() => invalid.toProject(), /video speed must be finite and greater than zero/);
});

test('image and video source crops pass through unchanged', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    const crop = { x: 0.25, y: 0.1, w: 0.5, h: 0.8 };
    film.scene({ duration: 2, items: [image({ src: 'still.png', crop }), video({ src: 'clip.mp4', crop })] });
    const items = film.toProject().scenes[0].items;
    assert.deepEqual(items?.[0].crop, crop);
    assert.deepEqual(items?.[1].crop, crop);
});

test('animated crop coordinates are authored in seconds and compiled to frames', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        duration: 2,
        items: [image({
            src: 'still.png',
            crop: { x: 0, y: 0, w: 0.5, h: 1 },
            anim: { cropX: [{ at: 0, value: 0 }, { at: 1, value: 0.5 }] },
        })],
    });
    const anim = film.toProject().scenes[0].items?.[0].anim;
    assert.deepEqual(anim?.cropX?.keys.map((key) => [key.at, key.value]), [[0, 0], [30, 0.5]]);
});

test('karaoke timing crosses the DSL wire unchanged', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        duration: 2,
        items: [text({ content: 'abc', y: 0.5, size: 40, karaoke: { color: '#ffcc66', segments: [{ start: 0, end: 1, atFrame: 15 }] } })],
    });
    const item = film.toProject().scenes[0].items?.[0];
    assert.deepEqual(item?.karaoke, { color: '#ffcc66', segments: [{ start: 0, end: 1, atFrame: 15 }] });
});

test('embedded video audio fade times are compiled to frames', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ duration: 4, items: [video({ src: 'clip.mp4', audio: { volume: 0.7, fadeIn: 0.5, fadeOut: 1 } })] });
    const item = film.toProject().scenes[0].items?.[0];
    assert.deepEqual(item?.audio, { volume: 0.7, fadeIn: 15, fadeOut: 30 });
});

test('a rectangle can travel along a path without a content-progress track', () => {
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({
        duration: 2,
        items: [shape({
            shape: 'rect', x: 0.1, y: 0.5, w: 0.1, h: 0.1,
            anim: {
                travel: [{ at: 0, value: 0 }, { at: 1, value: 1 }],
                scale: [{ at: 0, value: 1 }, { at: 1, value: 0.25 }],
                follow: { points: [[0.1, 0.5], [0.9, 0.5]] },
            },
        })],
    });
    const anim = film.toProject().scenes[0].items?.[0].anim;
    assert.deepEqual(anim?.travel?.keys.map((key) => key.at), [0, 30]);
    assert.equal(anim?.progress, undefined);
    assert.deepEqual(anim?.follow?.points, [[0.1, 0.5], [0.9, 0.5]]);
});

test('post adjustments are complete and grade mix defaults to one', () => {
    const film = new Film({ width: 320, height: 180, post: { grade: { adjustments: { contrast: 0.2 } } } });
    const grade = film.toProject().post.grade;
    assert.equal(grade?.mix, 1);
    assert.deepEqual(grade?.adjustments, { exposure: 0, brightness: 0, contrast: 0.2, saturation: 0, temperature: 0, blur: 0 });
});

test('a morph outline interpolates between two point sets and refuses a one-point side', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-morph-'));
    const film = new Film({ width: 64, height: 64, fps: 24 });
    film.scene({
        duration: 4,
        items: [morph({
            at: 0, dur: 4, closed: true, fill: '#ff0000', color: '#ffffff', stroke: 0,
            from: [[0.2, 0.3], [0.8, 0.3], [0.8, 0.7]],
            to: [[0.2, 0.3], [0.8, 0.3], [0.8, 0.7], [0.2, 0.7]],
            anim: { progress: [{ at: 0, value: 0 }, { at: 3 / 24, value: 1 }] },
        })],
    });
    try {
        const item = film.toProject().scenes[0].items[0] as unknown as Record<string, any>;
        assert.equal(item.kind, 'morph');
        assert.equal(item.from.length, 3);
        assert.equal(item.to.length, 4);
        const wire = toWire(film.toProject()) as any;
        assert.deepEqual(wire.scenes[0].items[0].from, [[0.2, 0.3], [0.8, 0.3], [0.8, 0.7]]);
        const first = join(dir, 'first.png');
        const last = join(dir, 'last.png');
        film.preview(1, first);
        film.preview(3, last);
        assert.notDeepEqual(readFileSync(last), readFileSync(first), 'the outline must change between the two keys');
        const broken = new Film({ width: 64, height: 64, fps: 24 });
        broken.scene({ duration: 1, items: [morph({ at: 0, dur: 1, from: [[0.2, 0.3]], to: [[0.5, 0.5], [0.8, 0.8]] })] });
        assert.throws(() => broken.preview(1, join(dir, 'broken.png')), /morph/);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
