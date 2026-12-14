import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, rmdirSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { Film, projectAccents, video } from '../dist/index.js';

test('a tempo change, pickups and long loops keep separate picture and sample clocks', () => {
    const tempo = [{ beat: 0, bpm: 120 }, { beat: 8, bpm: 137 }];
    for (const fps of [24, 30]) for (const sampleRate of [44100, 48000]) {
        const clock = { tempo, phase: 0.137, fps, sampleRate };
        const accents = [{ beat: 137008, offsetMs: -12 }, { beat: 8, offsetMs: 12 }, { beat: 1, attackMs: 17 }];
        const timings = projectAccents(clock, accents);
        const expected = [[60004.137, 60004.125], [4.137, 4.149], [0.637, 0.62]];
        timings.forEach(({ sample, frame }, i) => {
            const [picture, sound] = expected[i]!;
            assert.ok(Math.abs(frame - picture! * fps) <= 0.500001);
            assert.ok(Math.abs(sample - sound! * sampleRate) <= 0.500001);
        });
        assert.throws(() => projectAccents({ ...clock, tempo: [...tempo].reverse() }, accents));
    }
});

test('a performed onset moves actual PCM by samples, including a cropped pickup', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-pickup-'));
    const out = join(dir, 'mix.wav');
    function pcm(fps: number, onset: number) {
        const film = new Film({ width: 320, height: 180, fps });
        film.scene({ duration: 1, items: [] });
        film.audio({ notes: [{ at: 0, onset, instrument: 'bell', duration: 0.34, seed: 71 }] });
        film.renderAudio(out);
        return readFileSync(out).subarray(44);
    }
    try {
        const origin = pcm(24, 0);
        const n = 529 * 8;
        assert.ok(origin.some(v => v !== 0));
        assert.deepEqual(pcm(30, 0.012).subarray(n), origin.subarray(0, -n));
        assert.deepEqual(pcm(24, -0.012).subarray(0, -n), origin.subarray(n));
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});

test('float stems null against the mix, range mastering preserves tails and failures preserve output', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-audition-'));
    const out = join(dir, 'mix.wav');
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ duration: 2, items: [video({ src: 'absent.mp4', required: true, audio: { track: 'location' } })] });
    film.audio({ notes: [
        { track: 'left', group: 'band', at: 0, instrument: 'bell', duration: 1.7, note: 67, pan: -1 },
        { track: 'right', group: 'band', at: 0.5, instrument: 'pluck', duration: 1, note: 72, pan: 1 },
    ] });
    const read = (options: Parameters<typeof film.renderAudio>[1]) => {
        const { samples } = film.renderAudio(out, options);
        const wav = readFileSync(out);
        assert.equal(wav.readUInt16LE(20), 3);
        assert.equal(wav.readUInt16LE(22), 2);
        assert.equal(wav.length, 44 + samples * 8);
        return new Float32Array(wav.buffer, wav.byteOffset + 44, samples * 2);
    };
    try {
        const left = read({ solo: ['left'] });
        const right = read({ mute: ['left', 'location'] });
        const mix = read({ solo: ['band'] });
        assert.equal(mix.length, 44100 * 4);
        assert.ok(left.some(v => Math.abs(v) > 0.01) && right.some(v => Math.abs(v) > 0.01));
        for (let i = 0; i < mix.length; i++) {
            assert.ok(Math.abs(left[i]! + right[i]! - mix[i]!) < 1e-6);
            assert.ok(Math.abs((i % 2 ? left : right)[i]!) < 1e-6);
        }
        const mastered = { solo: ['band'], loudnessTargetLufs: -17, limiterCeilingDb: -2 };
        const full = read(mastered);
        const excerpt = read({ ...mastered, startFrame: 12, endFrame: 36 });
        assert.deepEqual(excerpt, full.slice(44100, 132300));
        const before = readFileSync(out);
        assert.throws(() => film.renderAudio(out), /absent|decode|open/i);
        assert.throws(() => film.renderAudio(out, { solo: ['typo'] }), /Unknown audio/);
        assert.throws(() => film.renderAudio(out, { ...mastered, cancelFile: out }), /cancel/i);
        assert.deepEqual(readFileSync(out), before);
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});
