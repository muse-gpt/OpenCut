import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { Film, instance, shape } from '../dist/index.js';
import { toWire } from '../dist/film/dsl.js';
import { native } from '../dist/native.js';

/**
 * The joint revision fixture of the acceptance plan: three linked scenes,
 * one reused component, a crossfade, an independent shot and a performed bed.
 * Every edit is compared as real pixels and real PCM, local against full.
 */
function buildFilm(subjectX = 0.3, bellAt = 1.5): Film {
    const film = new Film({ width: 96, height: 64, fps: 24 });
    film.component('subject', [
        shape({ x: subjectX, y: 0.5, w: 0.4, h: 0.4, shape: 'rect', color: '#3060c0', at: 0, dur: 2 }),
        shape({ x: 0.5, y: 0.85, w: 0.2, h: 0.2, shape: 'circle', color: '#c06030', at: 0, dur: 2 }),
    ]);
    film.scene({ id: 's1', duration: 2, items: [instance({ x: 0.5, y: 0.5, component: 'subject', dur: 2 })] });
    film.scene({
        id: 's2',
        duration: 2,
        transition: { kind: 'crossfade', duration: 1 / 24 },
        items: [instance({ x: 0.5, y: 0.5, component: 'subject', dur: 2 })],
    });
    film.scene({ id: 's3', duration: 2, items: [shape({ x: 0.7, y: 0.3, w: 0.2, h: 0.2, shape: 'rect', color: '#208040' })] });
    film.audio({
        notes: [
            { at: 0, instrument: 'kick', note: 36 },
            { at: bellAt, instrument: 'fm-bell', note: 84 },
            { at: 3.5, instrument: 'reed-pipe', note: 72 },
        ],
    });
    return film;
}

function wire(film: Film): string {
    return JSON.stringify(toWire(film.toProject()));
}

function frames(dir: string, tag: string, project: string, picks: number[]): Buffer[] {
    return picks.map((frame) => {
        native.previewFrame({ project, frame, out: path.join(dir, `${tag}-${frame}.png`) });
        return readFileSync(path.join(dir, `${tag}-${frame}.png`));
    });
}

test('a beat edit moves only the bed after the moved accent and never the picture', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'cut-joint-'));
    try {
        const base = wire(buildFilm());
        native.renderAudio({ project: base, out: path.join(dir, 'base.wav') });
        const basePcm = readFileSync(path.join(dir, 'base.wav'));

        const moved = wire(buildFilm(0.3, 1.75));
        native.renderAudio({ project: moved, out: path.join(dir, 'moved.wav') });
        const movedPcm = readFileSync(path.join(dir, 'moved.wav'));

        // 44 bytes of WAV header, then 44.1 kHz stereo float32: the prefix up
        // to just before the original 1.5 s attack must stay byte-identical.
        const prefix = 44 + Math.floor(1.45 * 44_100) * 8;
        assert.ok(movedPcm.length > prefix, 'fixture bed is long enough to compare');
        assert.deepEqual(movedPcm.subarray(0, prefix), basePcm.subarray(0, prefix), 'audio before the edit drifted');
        assert.notDeepEqual(movedPcm, basePcm, 'the moved accent must change the bed');

        const basePicture = frames(dir, 'base', base, [40, 110]);
        const movedPicture = frames(dir, 'moved', moved, [40, 110]);
        assert.deepEqual(movedPicture, basePicture, 'a bed edit must not move picture pixels');
    }
    finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('an instance edit changes its scenes and leaves the independent shot alone', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'cut-joint-picture-'));
    try {
        const base = wire(buildFilm(0.3));
        const moved = wire(buildFilm(0.2));
        const baseShots = frames(dir, 'base', base, [12, 60, 110]);
        const movedShots = frames(dir, 'moved', moved, [12, 60, 110]);
        assert.notDeepEqual(movedShots[0], baseShots[0], 'the edited component must move its own shot');
        assert.notDeepEqual(movedShots[1], baseShots[1], 'the shared component must move its second placement');
        assert.deepEqual(movedShots[2], baseShots[2], 'the independent shot must keep its pixels');
    }
    finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('a longer word and an extended pause propagate to cues and highlights downstream', () => {
    const film = new Film({ width: 96, height: 64, fps: 30, rationalFps: [30000, 1001] }).scene({ duration: 2, items: [] });
    const words = [
        { text: '蓄水', startMs: 0, endMs: 400 },
        { text: '到达', startMs: 420, endMs: 700 },
        { text: '阈值', startMs: 760, endMs: 1000 },
    ];
    const base = film.narration({ src: 'fixture.wav', words });
    const baseCues = film.cuesFromWords(words, { minFrames: 4 });
    const baseKaraoke = film.karaokeFromWords('蓄水到达阈值', words, '#ffffff');

    // Only the pause before the last word widens; the first two words stand.
    const editedWords = [
        { text: '蓄水', startMs: 0, endMs: 400 },
        { text: '到达', startMs: 420, endMs: 700 },
        { text: '阈值', startMs: 1100, endMs: 1340 },
    ];
    const edited = film.narration({ src: 'fixture.wav', words: editedWords, pauses: [{ before: 2, frames: 6 }] });
    const editedCues = film.cuesFromWords(editedWords, { minFrames: 4 });
    const editedKaraoke = film.karaokeFromWords('蓄水到达阈值', editedWords, '#ffffff');

    assert.deepEqual(edited.words[0]!.range, base.words[0]!.range, 'the untouched first word keeps its frames');
    assert.deepEqual(edited.words[1]!.range, base.words[1]!.range, 'the untouched second word keeps its frames');
    assert.ok(edited.words[2]!.range[0] > base.words[2]!.range[0] + 6, 'the widened pause moves the tail word');
    assert.ok(edited.clips.length > 1, 'an inserted pause splits the recorded tail into clips');
    assert.notDeepEqual(
        editedCues.map((cue) => cue.range),
        baseCues.map((cue) => cue.range),
        'cue ranges follow the edited alignment',
    );
    assert.ok(baseCues[0]!.text.startsWith(editedCues[0]!.text), 'the first line keeps its head');
    assert.ok(editedCues.length > baseCues.length, 'the widened measured pause starts a new line');
    assert.equal(editedKaraoke.segments[0]!.atFrame, baseKaraoke.segments[0]!.atFrame, 'the first highlight still starts with the recording');
    assert.notEqual(editedKaraoke.segments[2]!.atFrame, baseKaraoke.segments[2]!.atFrame, 'the later highlight follows the edit');
});

test('the reopened project reproduces every frame and every sample byte for byte', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'cut-joint-reopen-'));
    try {
        const original = wire(buildFilm());
        const reopened = JSON.stringify(JSON.parse(original));
        native.renderAudio({ project: original, out: path.join(dir, 'a.wav') });
        native.renderAudio({ project: reopened, out: path.join(dir, 'b.wav') });
        assert.deepEqual(readFileSync(path.join(dir, 'b.wav')), readFileSync(path.join(dir, 'a.wav')), 'PCM drifted on reopen');
        const picks = [0, 12, 24, 47, 71];
        assert.deepEqual(frames(dir, 'b', reopened, picks), frames(dir, 'a', original, picks), 'frames drifted on reopen');
    }
    finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
