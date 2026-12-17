import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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

test('an inserted pause propagates to narration, cues and highlights without rewriting measurements', () => {
    const film = new Film({ width: 96, height: 64, fps: 30, rationalFps: [30000, 1001] }).scene({ duration: 2, items: [] });
    const words = [
        { text: '蓄水', startMs: 0, endMs: 400 },
        { text: '到达', startMs: 420, endMs: 700 },
        { text: '阈值', startMs: 1100, endMs: 1340 },
    ];
    const base = film.narration({ src: 'fixture.wav', words });
    const baseCues = film.cuesFromWords(base.words, { minFrames: 4 });
    const baseKaraoke = film.karaokeFromWords('蓄水到达阈值', base.words, '#ffffff');

    // Only insert 6 frames before the last word; the measured words stay untouched.
    const edited = film.narration({ src: 'fixture.wav', words, pauses: [{ before: 2, frames: 6 }] });
    const editedCues = film.cuesFromWords(edited.words, { minFrames: 4 });
    const editedKaraoke = film.karaokeFromWords('蓄水到达阈值', edited.words, '#ffffff');

    assert.deepEqual(base.words.map((word) => word.range), [[0, 12], [13, 21], [33, 40]]);
    assert.deepEqual(edited.words[0]!.range, base.words[0]!.range, 'the untouched first word keeps its frames');
    assert.deepEqual(edited.words[1]!.range, base.words[1]!.range, 'the untouched second word keeps its frames');
    assert.deepEqual(edited.words[2]!.range, [39, 46], 'the inserted pause moves the tail word by exactly 6 frames');
    assert.ok(edited.clips.length > 1, 'an inserted pause splits the recorded tail into clips');
    assert.deepEqual(baseCues.map((cue) => cue.range), [[0, 21], [33, 40]]);
    assert.deepEqual(editedCues.map((cue) => cue.range), [[0, 21], [39, 46]], 'cues consume the placed ranges');
    assert.equal(baseKaraoke.segments[2]!.atFrame, 33);
    assert.equal(editedKaraoke.segments[2]!.atFrame, 39, 'the highlight starts on the same frame as the narration');
});

test('a non-zero start, two pauses and integer fps share one arranged word range', () => {
    const film = new Film({ width: 96, height: 64, fps: 30 }).scene({ duration: 3, items: [] });
    const words = [
        { text: '甲', startMs: 0, endMs: 470 },
        { text: '乙', startMs: 700, endMs: 920 },
        { text: '丙', startMs: 1150, endMs: 1300 },
    ];
    const plan = film.narration({
        src: 'fixture.wav',
        at: 3 / 30,
        words,
        pauses: [{ before: 1, frames: 9 }, { before: 2, frames: 6 }],
    });
    assert.deepEqual(
        plan.words.map((word) => word.range),
        [[3, 17], [33, 40], [53, 57]],
        'non-zero start and both pauses land on whole frames',
    );
    assert.deepEqual(
        plan.clips.map((clip) => Math.round(clip.at * 30)),
        [3, 30, 49],
        'the split audio segments start on the same shifted frames',
    );
    const cues = film.cuesFromWords(plan.words, { minFrames: 4 });
    assert.equal(cues[0]!.range[0], 3, 'the first cue starts on the delayed narration');
    assert.equal(cues[cues.length - 1]!.range[1], 57, 'the last cue ends on the last placed word');
    const karaoke = film.karaokeFromWords('甲乙丙', plan.words, '#ffffff');
    assert.deepEqual(
        karaoke.segments.map((segment) => segment.atFrame),
        [3, 33, 53],
        'highlights consume the same non-zero start and both pauses',
    );
    const clean = film.narration({ src: 'fixture.wav', words });
    assert.deepEqual(
        clean.words.map((word) => word.range),
        [[0, 14], [21, 28], [35, 39]],
        'integer 30 fps rounds each boundary once',
    );
});

test('an inserted pause moves the rendered marker samples by the exact frame delay', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'cut-joint-marker-'));
    try {
        const rate = 44_100;
        const frames = rate * 2;
        const pcm = Buffer.alloc(44 + frames * 4);
        pcm.write('RIFF', 0);
        pcm.writeUInt32LE(36 + frames * 4, 4);
        pcm.write('WAVE', 8);
        pcm.write('fmt ', 12);
        pcm.writeUInt32LE(16, 16);
        pcm.writeUInt16LE(1, 20);
        pcm.writeUInt16LE(2, 22);
        pcm.writeUInt32LE(rate, 24);
        pcm.writeUInt32LE(rate * 4, 28);
        pcm.writeUInt16LE(4, 32);
        pcm.writeUInt16LE(16, 34);
        pcm.write('data', 36);
        pcm.writeUInt32LE(frames * 4, 40);
        // A 5 ms full-amplitude marker at 1100 ms, silence everywhere else.
        for (let frame = Math.round(1.1 * rate); frame < Math.round(1.105 * rate); frame += 1) {
            pcm.writeInt16LE(22000, 44 + frame * 4);
            pcm.writeInt16LE(22000, 44 + frame * 4 + 2);
        }
        const source = path.join(dir, 'marker.wav');
        writeFileSync(source, pcm);

        const words = [
            { text: '蓄水', startMs: 0, endMs: 400 },
            { text: '到达', startMs: 420, endMs: 700 },
            { text: '阈值', startMs: 1100, endMs: 1340 },
        ];
        const film = new Film({ width: 96, height: 64, fps: 24 }).scene({ duration: 4, items: [] });
        const loudFrame = (plan: { clips: unknown[] }, name: string): number => {
            film.audio({ clips: plan.clips as never });
            const out = path.join(dir, name);
            film.renderAudio(out);
            const bytes = readFileSync(out);
            assert.equal(bytes.subarray(0, 4).toString('ascii'), 'RIFF');
            let cursor = 12;
            let channels = 2;
            let sampleRate = rate;
            let bits = 32;
            let format = 3;
            let dataStart = 44;
            let dataEnd = bytes.length;
            while (cursor + 8 <= bytes.length) {
                const id = bytes.subarray(cursor, cursor + 4).toString('ascii');
                const size = bytes.readUInt32LE(cursor + 4);
                if (id === 'fmt ') {
                    format = bytes.readUInt16LE(cursor + 8);
                    channels = bytes.readUInt16LE(cursor + 10);
                    sampleRate = bytes.readUInt32LE(cursor + 12);
                    bits = bytes.readUInt16LE(cursor + 22);
                }
                if (id === 'data') {
                    dataStart = cursor + 8;
                    dataEnd = Math.min(bytes.length, dataStart + size);
                    break;
                }
                cursor += 8 + size + (size % 2);
            }
            assert.ok(sampleRate === rate && channels === 2, `unexpected render format: ${sampleRate}/${channels}`);
            const step = (bits / 8) * channels;
            for (let offset = dataStart; offset + step <= dataEnd; offset += step) {
                const amplitude = format === 3 ? Math.abs(bytes.readFloatLE(offset)) : Math.abs(bytes.readInt16LE(offset)) / 32_768;
                if (amplitude > 0.05) return Math.round(((offset - dataStart) / step) / sampleRate * 1000);
            }
            throw new Error(`${name} has no audible marker`);
        };

        const base = film.narration({ src: source, words });
        const edited = film.narration({ src: source, words, pauses: [{ before: 2, frames: 6 }] });
        assert.equal(loudFrame(base, 'base.wav'), 1100, 'the recorded marker lands on its measured millisecond');
        assert.equal(loudFrame(edited, 'edited.wav'), 1350, 'six frames at 24 fps move the marker to 1350 ms');
        const reverted = film.narration({ src: source, words });
        assert.deepEqual(reverted.words, base.words, 'removing the pause restores the original word ranges');
        assert.deepEqual(reverted.clips, base.clips, 'removing the pause restores the original clip placements');
        assert.equal(loudFrame(reverted, 'reverted.wav'), 1100, 'removing the pause restores the marker millisecond');
    }
    finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('a long script keeps every word on its shifted frame without drift', () => {
    const film = new Film({ width: 96, height: 64, fps: 30 }).scene({ duration: 200, items: [] });
    const glyphs = '甲乙丙丁戊己庚辛壬癸';
    const words = Array.from({ length: 240 }, (_, index) => ({
        text: glyphs[index % glyphs.length]!,
        startMs: index * 500,
        endMs: index * 500 + 320,
    }));
    const pauses = Array.from({ length: 5 }, (_, index) => ({
        before: (index + 1) * 40,
        frames: index % 2 === 0 ? 3 : 7,
    }));
    const base = film.narration({ src: 'fixture.wav', words });
    const edited = film.narration({ src: 'fixture.wav', words, pauses });
    assert.equal(edited.words.length, 240);
    let shift = 0;
    for (let index = 0; index < edited.words.length; index += 1) {
        const pause = pauses.find((entry) => entry.before === index);
        if (pause) shift += pause.frames;
        const before = base.words[index]!.range;
        const after = edited.words[index]!.range;
        assert.deepEqual(after, [before[0] + shift, before[1] + shift], `word ${index} shifted by ${shift} frames`);
    }
    const cues = film.cuesFromWords(edited.words, { minFrames: 4 });
    assert.equal(cues[0]!.range[0], edited.words[0]!.range[0]);
    assert.equal(cues[cues.length - 1]!.range[1], edited.words[edited.words.length - 1]!.range[1]);
    for (let index = 1; index < cues.length; index += 1) {
        assert.ok(cues[index]!.range[0] >= cues[index - 1]!.range[1], `cue ${index} stays ordered`);
    }
    const karaoke = film.karaokeFromWords(words.map((word) => word.text).join(''), edited.words, '#ffffff');
    assert.deepEqual(
        karaoke.segments.map((segment) => segment.atFrame),
        edited.words.map((word) => word.range[0]),
        'every highlight starts on its placed word after two hundred and forty words',
    );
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
