import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

import { Film, anim, shape } from '../dist/index.js';

type Curve = [number, number, number, number];

/** One rectangle sliding right, either on the named linear ease or on a curve. */
function slider(curve?: Curve): Film {
    const film = new Film({ width: 96, height: 54, fps: 12 });
    // Anim keys are authored in seconds; the compiler owns the frame floor.
    const key = (at: number, value: number) => ({
        at,
        value,
        ...(curve === undefined ? { ease: 'linear' as const } : { curve }),
    });
    film.scene({
        id: 'slide',
        duration: 2.5,
        items: [shape({
            shape: 'rect',
            at: 0,
            dur: 2.5,
            x: 0.5,
            y: 0.5,
            w: 0.12,
            h: 0.2,
            color: '#7aa2ff',
            anim: anim({ x: { keys: [key(0, 0.2), key(2, 0.8)] } }),
        })],
    });
    return film;
}

test('a key curve changes the middle frames but not the keyed endpoints', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-curve-'));
    const frame = (film: Film, name: string, index: number): Buffer => {
        const out = join(dir, `${name}.png`);
        film.preview(index, out);
        return readFileSync(out);
    };
    try {
        const linear = slider();
        const eased = slider([0.6, 0.05, 0.9, 0.4]);
        assert.equal(Buffer.compare(frame(linear, 'a0', 0), frame(eased, 'b0', 0)), 0, '起点必须一致');
        assert.equal(Buffer.compare(frame(linear, 'a24', 24), frame(eased, 'b24', 24)), 0, '终点必须一致');
        assert.notEqual(Buffer.compare(frame(linear, 'a12', 12), frame(eased, 'b12', 12)), 0, '中段速度必须不同');
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('a curve outside the contract is refused before a frame is written', () => {
    const dir = mkdtempSync(join(tmpdir(), 'cut-curve-bad-'));
    const out = join(dir, 'bad.png');
    try {
        assert.throws(() => slider([1.4, 0.0, 0.5, 1.0]).preview(10, out), /curve/);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
