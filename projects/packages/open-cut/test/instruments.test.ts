import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, statSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { Film } from '../dist/index.js';

/** The three newest core instruments must reach both authoring entries. */
test('brass-section, reed-pipe and fm-bell synthesize through the film bed', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'opencut-instruments-'));
    for (const instrument of ['brass-section', 'reed-pipe', 'fm-bell'] as const) {
        const film = new Film({ width: 64, height: 36, fps: 30 }).scene({ duration: 1, items: [] });
        film.audio({ notes: [{ at: 0, instrument, note: 84 }] });
        const out = path.join(dir, `${instrument}.wav`);
        film.renderAudio(out);
        const bytes = readFileSync(out).subarray(0, 12);
        assert.equal(bytes.subarray(0, 4).toString('latin1'), 'RIFF', `${instrument} wrote a WAV`);
        assert.ok(statSync(out).size > 4096, `${instrument} rendered audible audio`);
    }
});

/** The core material table must be authorable through the shared bed. */
test('contact materials reach the bed and unsupported families refuse', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'cut-materials-'));
    const bed = (material: string): Buffer => {
        const film = new Film({ width: 64, height: 36, fps: 30 }).scene({ duration: 1, items: [] });
        film.audio({ sfx: [{ at: 0.2, kind: 'impact', material }] });
        const out = path.join(dir, `${material}.wav`);
        film.renderAudio(out);
        return readFileSync(out);
    };
    assert.notDeepEqual(bed('metal'), bed('wood'), 'the bed must hear the surface');
    assert.notDeepEqual(bed('neutral'), bed('glass'), 'a declared glass differs from neutral');
    const film = new Film({ width: 64, height: 36, fps: 30 }).scene({ duration: 1, items: [] });
    film.audio({ sfx: [{ at: 0.2, kind: 'whoosh', material: 'metal' }] });
    assert.throws(() => film.renderAudio(path.join(dir, 'bad.wav')), undefined, 'a whoosh cannot wear a material');
});
