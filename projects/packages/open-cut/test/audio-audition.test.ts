import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, rmdirSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { Film, video } from '../dist/index.js';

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
