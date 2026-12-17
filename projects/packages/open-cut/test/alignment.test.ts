import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { Film, text } from '../dist/index.js';

/** Measured boundaries from a Chinese speech engine, in milliseconds. */
const words = [
    { text: '蓄水', startMs: 0, endMs: 400 },
    { text: '到达', startMs: 420, endMs: 700 },
    { text: '阈值', startMs: 760, endMs: 1000 },
];

test('placed words split into subtitle lines at pauses, never inside a word', () => {
    const film = new Film({ width: 64, height: 36, fps: 30 });
    const placed = film.narration({ src: 'fixture.wav', words }).words;
    const cues = film.cuesFromWords(placed, { gapMs: 20, minFrames: 4, maxCps: 100 });
    assert.deepEqual(cues.map((cue) => cue.range), [[0, 12], [13, 21], [23, 30]]);
    assert.deepEqual(cues.map((cue) => cue.text), ['蓄水', '到达', '阈值']);

    // A higher pause threshold keeps one line: the words are not cut by length.
    const whole = film.cuesFromWords(placed, { minFrames: 4 });
    assert.equal(whole.length, 1);
    assert.equal(whole[0].text, '蓄水到达阈值');
    assert.deepEqual(whole[0].range, [0, 30]);
});

test('placed words keep Latin spacing and report unreadable runs', () => {
    const film = new Film({ width: 64, height: 36, fps: 30 });
    const latin = film.cuesFromWords(film.narration({
        src: 'fixture.wav',
        words: [
            { text: 'Water', startMs: 0, endMs: 300 },
            { text: 'fills', startMs: 350, endMs: 600 },
            { text: 'the', startMs: 650, endMs: 760 },
            { text: 'basin', startMs: 800, endMs: 1100 },
        ],
    }).words, { maxChars: 24, maxCps: 40 });
    assert.equal(latin[0].text, 'Water fills the basin');
    assert.deepEqual(latin[0].range, [0, 33]);

    const short = film.narration({ src: 'fixture.wav', words: [{ text: '先看', startMs: 0, endMs: 100 }] }).words;
    assert.throws(
        () => film.cuesFromWords(short),
        /shorter than the 12 frame minimum/,
    );
});

test('measured karaoke segments reach the project and render', () => {
    const film = new Film({ width: 64, height: 36, fps: 30 });
    const placed = film.narration({ src: 'fixture.wav', words }).words;
    const highlight = film.karaokeFromWords('蓄水到达阈值。', placed, '#7aa2ff');
    assert.equal(highlight.color, '#7aa2ff');
    assert.deepEqual(highlight.segments, [
        { start: 0, end: 2, atFrame: 0 },
        { start: 2, end: 4, atFrame: 13 },
        // The closing full stop lights with the last word instead of a beat later.
        { start: 4, end: 7, atFrame: 23 },
    ]);

    film.scene({
        id: 'labels',
        duration: 1,
        items: [text({ at: 0, dur: 1, content: '蓄水到达阈值。', size: 10, x: 0.5, y: 0.5, karaoke: highlight })],
    });
    const node = film.toProject().scenes[0]!.items[0] as {
        karaoke: { color: string; segments: Array<{ start: number; end: number; atFrame: number }> };
    };
    assert.deepEqual(node.karaoke, highlight);

    // The same project renders, so the IR the native core reads carries the
    // measured ranges rather than a shape only TypeScript understands.
    const out = path.join(mkdtempSync(path.join(os.tmpdir(), 'opencut-align-')), 'frame.png');
    const preview = film.preview(6, out);
    assert.equal(preview.frame, 6);
    assert.ok(existsSync(out));
});

test('a word the content never contains is an error, not a dropped highlight', () => {
    const film = new Film({ width: 64, height: 36, fps: 30 });
    const placed = film.narration({ src: 'fixture.wav', words }).words;
    assert.throws(() => film.karaokeFromWords('再看一次', placed, '#ffffff'), /not in the content/);
});

test('a rational time base puts measured cues on the exact frame', () => {
    const film = new Film({ width: 64, height: 36, fps: 30, rationalFps: [30000, 1001] });
    const placed = film.narration({ src: 'fixture.wav', words: [{ text: '先看', startMs: 0, endMs: 1001 }] }).words;
    const cues = film.cuesFromWords(placed, { minFrames: 1 });
    assert.deepEqual(cues[0]!.range, [0, 30], '1001 ms at 30000/1001 is exactly 30 frames');
});

test('an exported English cue breaks between words, not inside them', () => {
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ id: 's1', duration: 5, items: [] });
    film.production({
        shots: [{ id: 'shot', scene: 's1' }],
        cues: [{
            id: 'c1',
            shot: 'shot',
            range: [0, 120],
            text: 'A careful exploration of basins',
            timing: { kind: 'estimated' },
        }],
    });
    const result = film.subtitles('srt', { maxChars: 12, maxLines: 3 });
    assert.ok(
        result.text.includes('A careful\nexploration\nof basins'),
        `words must stay whole, got\n${result.text}`,
    );
});
