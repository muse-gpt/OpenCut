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
