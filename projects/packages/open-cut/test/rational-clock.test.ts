import test from 'node:test';
import assert from 'node:assert/strict';

import { Film, projectAccents } from '../dist/index.js';

/** 600 s at 30000/1001 lands on frame 17982; the integer hint says 18000. */
const ntsc: [number, number] = [30000, 1001];
const words = [{ text: '阈值', startMs: 600_000, endMs: 601_000 }];

test('narration, cues and karaoke project one word onto one rational frame', () => {
    const film = new Film({ width: 64, height: 36, fps: 30, rationalFps: ntsc }).scene({ duration: 10.01, items: [] });
    const take = film.narration({ src: 'fixture.wav', words });
    assert.deepEqual(take.words[0]!.range, [17982, 18012]);
    assert.deepEqual(film.cuesFromWords(take.words)[0]!.range, [17982, 18012]);
    assert.equal(film.karaokeFromWords('阈值', take.words, '#ffffff').segments[0]!.atFrame, 17982);
});

test('accent projection follows the declared rational base, not the hint', () => {
    const timings = projectAccents({ tempo: [{ beat: 0, bpm: 120 }], fps: 30, rationalFps: ntsc, phase: 0 }, [{ beat: 1200 }]);
    assert.equal(timings[0]!.frame, 17982);
    assert.equal(timings[0]!.contact, 600);
});

test('an integer-only film keeps the whole-frame clock it always had', () => {
    const film = new Film({ width: 64, height: 36, fps: 30 }).scene({ duration: 10, items: [] });
    assert.deepEqual(film.narration({ src: 'fixture.wav', words }).words[0]!.range, [18000, 18030]);
    const timings = projectAccents({ tempo: [{ beat: 0, bpm: 120 }], fps: 30, phase: 0 }, [{ beat: 1200 }]);
    assert.equal(timings[0]!.frame, 18000);
});
