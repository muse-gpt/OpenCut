import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, rmdirSync, writeFileSync } from 'node:fs';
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

test('monitor inventory, silence and peak envelopes agree with the cropped WAV without editing the film', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-monitor-'));
    const out = join(dir, 'monitor.wav');
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ duration: 2, items: [] });
    film.audio({ notes: [0.55, 0.85].map(at => ({
        track: 'keys', group: 'music', at, duration: 0.2, instrument: 'bell', pan: 1,
    })) });
    const before = JSON.stringify(film.toProject());
    try {
        assert.deepEqual(film.monitorTracks(), [{ track: 'keys', group: 'music', placements: 2 }]);
        const silent = film.renderAudio(out, { solo: ['music'], mute: ['keys'] });
        assert.equal(silent.peakSample, null);
        assert.ok(silent.peaks.every(p => p === 0));
        const r = film.renderAudio(out, { startFrame: 12, endFrame: 24 });
        assert.deepEqual([r.startFrame, r.endFrame, r.sampleRate, r.samples], [12, 24, 44100, 22050]);
        const bytes = readFileSync(out);
        const pcm = new Float32Array(bytes.buffer, bytes.byteOffset + 44, r.samples * 2);
        const samplePeaks = Array.from({ length: r.samples }, (_, i) => Math.max(Math.abs(pcm[i * 2]!), Math.abs(pcm[i * 2 + 1]!)));
        const peak = Math.max(...samplePeaks);
        assert.ok(peak > 0);
        assert.equal(r.peakSample, samplePeaks.indexOf(peak));
        assert.equal(r.peaks.length, 480);
        const edge = (i: number) => Math.ceil(i * r.samples / r.peaks.length);
        r.peaks.forEach((value, i) => assert.equal(Math.fround(value), Math.max(...samplePeaks.slice(edge(i), edge(i + 1)))));
        assert.equal(JSON.stringify(film.toProject()), before);
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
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

test('measured pauses move the recorded tail and leave one picture frame of fade on each side', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-speech-'));
    const src = join(dir, 'voice.wav'), out = join(dir, 'mix.wav');
    const film = new Film({ width: 320, height: 180, fps: 30 });
    film.scene({ duration: 2, items: [] });
    const words = [{ text: '看', startMs: 90, endMs: 400 }, { text: '光', startMs: 600, endMs: 900 }];
    const saved = film.narration({ src, words, pauses: [{ before: 1, frames: 12 }] });
    assert.deepEqual(saved.words.map(w => w.range), [[3, 12], [30, 39]]);
    assert.throws(() => film.narration({ src, words: [words[0]!, { ...words[1]!, startMs: 410 }],
        pauses: [{ before: 1, frames: 12 }] }), /gap/);
    // A constant reference reveals the entire gain ramp, including its midpoint.
    const wav = Buffer.alloc(44 + 44100 * 4);
    wav.write('RIFF'); wav.writeUInt32LE(wav.length - 8, 4); wav.write('WAVEfmt ', 8);
    wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(2, 22);
    wav.writeUInt32LE(44100, 24); wav.writeUInt32LE(176400, 28); wav.writeUInt16LE(4, 32);
    wav.writeUInt16LE(16, 34); wav.write('data', 36); wav.writeUInt32LE(wav.length - 44, 40);
    for (let i = 44; i < wav.length; i += 2) wav.writeInt16LE(i < 44 + 22050 * 4 ? 8192 : 16384, i);
    writeFileSync(src, wav);
    try {
        film.audio({ clips: saved.clips }).renderAudio(out);
        const mix = readFileSync(out);
        const sample = (i: number) => mix.readFloatLE(44 + i * 8);
        const cut = 22050, resume = cut + 12 * 1470;
        assert.ok(Math.abs(sample(cut - 736) - 0.125) < 0.001);
        assert.ok(mix.subarray(44 + cut * 8, 44 + resume * 8).every(v => v === 0));
        assert.ok(Math.abs(sample(resume + 735) - 0.25) < 0.001);
        assert.ok(Math.abs(sample(resume + 1470) - 0.5) < 0.001);
    } finally {
        rmSync(src, { force: true });
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});

test('a bow crossing a cut keeps its phrase and volume contour when seeking', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-bow-'));
    const out = join(dir, 'stroke.wav');
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ duration: 1, items: [] }).scene({ duration: 1, items: [] });
    const note = { instrument: 'bowed-section', at: 0.5, onset: 0.51, note: 62, duration: 1.4 } as const;
    const expression = [
        { at: 0, note: 62, pressure: 0 }, { at: 0.25, note: 62, pressure: 0 },
        { at: 0.4, note: 62 }, { at: 0.55, note: 60 }, { at: 1, note: 60 },
    ];
    try {
        film.audio({ notes: [{ ...note, expression }] });
        film.renderAudio(out);
        const full = readFileSync(out).subarray(44);
        const range = (a: number, b: number) => full.subarray(Math.round(a * 44100) * 8, Math.round(b * 44100) * 8);
        const audible = (bytes: Buffer) => new Float32Array(bytes.buffer, bytes.byteOffset, bytes.length / 4).some(x => Math.abs(x) > 0.001);
        assert.equal(audible(range(0.51, 0.76)), false);
        assert.ok(audible(range(0.99, 1.01)));
        film.renderAudio(out, { startFrame: 24, endFrame: 36 });
        assert.deepEqual(readFileSync(out).subarray(44), range(1, 1.5));
        film.audio({ notes: [{ ...note, expression: [...expression].reverse() }] });
        assert.throws(() => film.renderAudio(out), /expression/);
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});

test('room tails survive seeks and a dry detector ducks only the named target', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-console-'));
    const out = join(dir, 'mix.wav');
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ duration: 2, items: [] });
    const notes = [
        { track: 'key', instrument: 'kick', at: 0.5, duration: 0.2, pan: -1 },
        { track: 'pad', instrument: 'strings', at: 0, duration: 1.5, pan: 1 },
    ] as const;
    const read = (opts: Parameters<typeof film.renderAudio>[1] = {}) => {
        film.renderAudio(out, opts);
        const bytes = readFileSync(out);
        return new Float32Array(bytes.buffer, bytes.byteOffset + 44, (bytes.length - 44) / 4);
    };
    try {
        film.audio({ notes: [...notes] });
        const original = read();
        film.audio({ notes: [...notes], mix: { size: 0.5, tail: 1.4, tracks: [{ track: 'pad', duck: ['key', 9] }] } });
        assert.deepEqual(read({ dry: true }), original);
        const ducked = read();
        const power = (x: Float32Array, start: number, end: number, ch: number) => {
            let sum = 0;
            for (let i = start * 44100; i < end * 44100; i++) sum += x[2 * i + ch]! ** 2;
            return sum;
        };
        assert.ok(power(ducked, 0.5, 0.6, 1) < 0.6 * power(original, 0.5, 0.6, 1));
        assert.ok(Math.abs(power(ducked, 0.5, 0.6, 0) - power(original, 0.5, 0.6, 0)) < 0.01);
        assert.deepEqual(read({ solo: ['pad'] }), read({ solo: ['pad'], dry: true }));
        film.audio({ notes: [...notes], mix: { size: 0.5, tail: 1.4, tracks: [{ track: 'key', send: 0.6 }] } });
        const wet = read({ solo: ['key'] });
        assert.ok(power(wet, 1, 1.5, 1) > 0.000001);
        assert.deepEqual(read({ solo: ['key'], startFrame: 24, endFrame: 36 }), wet.slice(88200, 132300));
        film.audio({ notes: [...notes], mix: { size: 0.5, tail: 1.4, tracks: [
            { track: 'pad', gainPoints: [[0, 0], [12, 0], [24, 1]], panPoints: [[0, -1], [12, 0]] },
        ] } });
        const automated = read({ solo: ['pad'] });
        assert.equal(power(automated, 0, 0.5, 1), 0);
        assert.equal(power(automated, 1, 1.25, 1), power(original, 1, 1.25, 1));
        film.audio({ notes: [...notes], mix: { size: 0.5, tail: 1.4, tracks: [
            { track: 'key', gain: 0, send: 0.6, preFader: true },
        ] } });
        assert.ok(power(read({ solo: ['key'] }), 1, 1.5, 1) > 0.000001);
        film.audio({ notes: [...notes], mix: { size: 0.5, tail: 1, tracks: [{ track: 'key', duck: ['key', 5] }] } });
        assert.throws(() => read(), /sidechain/);
    } finally {
        rmSync(out, { force: true });
        rmdirSync(dir);
    }
});

test('a stateful audition reuses mix state and preserves output on cancellation', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-session-'));
    const out = join(dir, 'mix.wav');
    const film = new Film({ width: 320, height: 180, fps: 24 });
    film.scene({ duration: 2, items: [] });
    film.audio({ notes: [{ track: 'key', instrument: 'kick', at: 0.5, duration: 0.2 }],
        mix: { size: 0.5, tail: 1.4, tracks: [{ track: 'key', send: 0.6 }] } });
    try {
        // Exercise the runtime guard as well as the compile-time selection type.
        assert.throws(() => film.openAudioAudition({ dry: true } as never), /renderAudio/);
        film.renderAudio(out, { solo: ['key'] });
        const full = readFileSync(out);
        const session = film.openAudioAudition({ solo: ['key'] });
        try {
            assert.equal(session.sampleRate, 44100);
            session.read(out, { startFrame: 0, endFrame: 24 });
            const first = readFileSync(out);
            assert.throws(() => session.read(out, { startFrame: 24, endFrame: 48, cancelFile: out }), /cancel/i);
            assert.deepEqual(readFileSync(out), first);
            const result = session.read(out, { startFrame: 24, endFrame: 48 });
            assert.deepEqual([result.processedStart, result.processedEnd], [44100, 88200]);
            assert.equal(result.preview.samples, 44100);
            assert.ok(result.preview.peaks.some(peak => peak > 0));
            assert.deepEqual(readFileSync(out).subarray(44), full.subarray(44 + 44100 * 8));
            for (const strideFrames of [0, 0.5, 2 ** 32]) {
                assert.throws(() => session.prepareSeekIndex({ strideFrames }), /strideFrames/);
            }
            assert.throws(() => session.prepareSeekIndex({ strideFrames: 1 }), /64 checkpoints/);
            assert.deepEqual(session.prepareSeekIndex({ strideFrames: 22050 }), {
                checkpoints: 3, processedFrames: 66150, maxHistoryFrames: 22049,
            });
            assert.throws(() => session.prepareSeekIndex({ strideFrames: 44100, cancelFile: out }), /cancel/i);
            const indexed = session.read(out, { startFrame: 12, endFrame: 24 });
            assert.deepEqual([indexed.processedStart, indexed.processedEnd], [22050, 44100]);
            assert.deepEqual(readFileSync(out).subarray(44), full.subarray(44 + 22050 * 8, 44 + 44100 * 8));
        } finally {
            session.close();
        }
        session.close();
        assert.throws(() => session.prepareSeekIndex({ strideFrames: 22050 }), /closed/);
        assert.throws(() => session.read(out, { startFrame: 0, endFrame: 24 }), /closed/);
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
