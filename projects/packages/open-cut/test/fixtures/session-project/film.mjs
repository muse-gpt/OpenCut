/**
 * Fixture film for the session snapshot test: one scene, one shot, one cue.
 *
 * It imports the built package by relative path so it resolves from a test
 * fixture directory that has no workspace link.
 */
import { Film, text } from '../../../dist/index.js';

const film = new Film({ width: 64, height: 36, fps: 12 });

film.scene({
    id: 'intro',
    duration: 1,
    items: [text({ at: 0, dur: 1, content: 'session', size: 10, x: 0.5, y: 0.5, align: 'center' })],
});

film.production({
    shots: [
        {
            id: 's1',
            scene: 'intro',
            panels: [{ id: 'p1', range: [0, 6], purpose: 'show the title', composition: 'centred' }],
        },
    ],
    cues: [{ id: 'c1', shot: 's1', range: [0, 6], text: 'session', timing: { kind: 'manual', basis: 'fixture' } }],
});

export default film;
