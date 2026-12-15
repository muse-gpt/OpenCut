import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

import { Film } from '../dist/index.js';

const room = { size: 0.8, damp: 0.2 };

/** Renders a one-event bed and returns the WAV bytes. */
function bed(dir: string, name: string, withRoom: boolean): Buffer {
    const out = join(dir, `${name}.wav`);
    const film = new Film({ width: 64, height: 36, fps: 12 });
    film.scene({ duration: 0.6, items: [] });
    film.audio({
        sfx: [{
            kind: 'impact',
            at: 0,
            duration: 0.4,
            seed: 7,
            path: [{ at: 0, pan: -0.6, distance: 1 }],
            ...(withRoom ? { room } : {}),
        }],
    });
    film.renderAudio(out);
    return readFileSync(out);
}

test('a declared room changes the rendered effect bed without moving the event', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-room-'));
    try {
        const dry = bed(dir, 'dry', false);
        const wet = bed(dir, 'wet', true);
        assert.equal(dry.length, wet.length, '房间不改变事件时长');
        assert.notEqual(Buffer.compare(dry, wet), 0, '早期反射必须真的进入样本');

        const film = new Film({ width: 64, height: 36, fps: 12 });
        film.scene({ duration: 0.6, items: [] });
        film.audio({ sfx: [{ kind: 'impact', at: 0, duration: 0.4, seed: 7, room }] });
        const spec = (film.toProject().audio as { sfx: Array<{ room?: unknown }> }).sfx[0]!;
        assert.deepEqual(spec.room, room, '房间声明必须原样落到工程里');
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('a room outside the contract is refused by the render', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-room-bad-'));
    const out = join(dir, 'bad.wav');
    const film = new Film({ width: 64, height: 36, fps: 12 });
    film.scene({ duration: 0.6, items: [] });
    film.audio({ sfx: [{ kind: 'impact', at: 0, duration: 0.4, room: { size: 1.5, damp: 0.5 } }] });
    try {
        assert.throws(() => film.renderAudio(out), /room/);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
