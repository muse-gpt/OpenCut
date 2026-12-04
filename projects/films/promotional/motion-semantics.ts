/**
 * OpenCut sample - "Motion Is Meaning"
 *
 * A self-contained technical title sequence about a request becoming evidence.
 * It exercises independent object transforms, path travel, a fast counter with
 * a held final value, chart progress, rich text, overlapping transitions,
 * screen-space labels, composed cameras and the film-level grade.
 *
 * Run from the repository root:
 *   node --experimental-strip-types projects/films/promotional/motion-semantics.ts out.mp4
 */
import { pathToFileURL } from 'node:url';
import {
    Film,
    callout,
    chart,
    code,
    colorToken,
    counter,
    footnote,
    glow,
    grain,
    path,
    shape,
    text,
} from '@wae/open-cut';

const W = 1920;
const H = 1080;
const film = new Film({
    width: W,
    height: H,
    fps: 30,
    supersample: 1.5,
    post: {
        vignette: 0.22,
        scope: 'world',
        grade: {
            mix: 0.72,
            map: {
                kind: 'stops',
                stops: [
                    { at: 0, color: '#0a1020' },
                    { at: 0.42, color: '#101f36' },
                    { at: 0.72, color: '#23405f' },
                    { at: 1, color: '#f2dfbd' },
                ],
            },
            adjustments: { exposure: 0.2, contrast: 0.08, saturation: -0.08, temperature: -0.03 },
        },
    },
});

film.design({
    colors: [
        { role: 'ink', value: '#edf4ff', locked: true },
        { role: 'muted', value: '#8294b3' },
        { role: 'faint', value: '#33445f' },
        { role: 'accent', value: '#69a8ff' },
        { role: 'cyan', value: '#63e1d4' },
        { role: 'warm', value: '#f0bd72' },
        { role: 'panel', value: '#0d182b' },
    ],
});

const C = {
    ink: colorToken('ink'),
    muted: colorToken('muted'),
    faint: colorToken('faint'),
    accent: colorToken('accent'),
    cyan: colorToken('cyan'),
    warm: colorToken('warm'),
    panel: colorToken('panel'),
};

const scenes = {
    opening: { start: 0, duration: 7 },
    numbers: { duration: 8, transition: 0.8 },
    throughput: { duration: 8, transition: 0.7 },
    evidence: { duration: 8, transition: 0.7 },
    lens: { duration: 7, transition: 0.7 },
    close: { duration: 5, transition: 0.8 },
};

film.camera([
    { at: 0, zoom: 1, focus: [0.5, 0.5], ease: 'in-out-sine' },
    { at: 12, zoom: 1.05, focus: [0.51, 0.49], ease: 'in-out-sine' },
    { at: 24, zoom: 1.02, focus: [0.49, 0.5], ease: 'in-out-sine' },
    { at: 31, zoom: 1.08, focus: [0.52, 0.5], ease: 'in-out-sine' },
    { at: 38.8, zoom: 1, focus: [0.5, 0.5], ease: 'out-cubic' },
]);

const background = (colors: string[]) => ({ kind: 'v-gradient' as const, colors });
const monoLabel = (content: string, x: number, y: number, at: number, dur: number, align: 'left' | 'center' | 'right' = 'left') =>
    text({ content, x, y, at, dur, size: 21, color: C.muted, align, tracking: 4, fadeIn: 0.25, fadeOut: 0.3 });
const chapter = (index: string, title: string, x: number, y: number, at: number, dur: number) => [
    monoLabel(index, x, y, at, dur),
    shape({ shape: 'line', x, y: y + 0.045, w: 0.055, h: 0, color: C.warm, stroke: 2, at, dur, fadeIn: 0.2, fadeOut: 0.3 }),
    text({ content: title, x, y: y + 0.075, at: at + 0.1, dur: dur - 0.1, size: 42, bold: true, color: C.ink, align: 'left', fadeIn: 0.3, fadeOut: 0.3 }),
];
const frame = (x: number, y: number, w: number, h: number, at: number, dur: number, color = '#142238') =>
    shape({ shape: 'rect', x, y, w, h, color, opacity: 0.72, radius: 18, at, dur, fadeIn: 0.45, fadeOut: 0.35 });

// 01 — a request travels along a visible route and becomes the opening title.
{
    const s = scenes.opening;
    film.scene({
        id: 'opening',
        duration: s.duration,
        background: background(['#050810', '#0c182b', '#04060c']),
        items: [
            glow({ x: 0.72, y: 0.42, radius: 0.24, color: '#1d5c9c', intensity: 0.42, at: 0, dur: 7, fadeIn: 1 }),
            path({
                points: [[-0.05, 0.72], [0.18, 0.72], [0.34, 0.54], [0.55, 0.54], [0.72, 0.35], [1.05, 0.35]],
                smooth: true,
                closed: false,
                color: C.faint,
                stroke: 2,
                progress: 1,
                at: 0,
                dur: 7,
                fadeIn: 0.8,
                fadeOut: 0.4,
            }),
            path({
                points: [[-0.05, 0.72], [0.18, 0.72], [0.34, 0.54], [0.55, 0.54], [0.72, 0.35], [1.05, 0.35]],
                smooth: true,
                color: C.accent,
                stroke: 3,
                blend: 'add',
                at: 0,
                dur: 7,
                anim: { progress: [{ at: 0, value: 0 }, { at: 3.4, value: 1, ease: 'in-out-cubic' }] },
                fadeIn: 0.3,
                fadeOut: 0.4,
            }),
            shape({
                id: 'travelling-request',
                shape: 'rect',
                x: 0.05,
                y: 0.72,
                w: 0.055,
                h: 0.055,
                color: C.warm,
                radius: 9,
                at: 0.2,
                dur: 6.5,
                fadeIn: 0.2,
                fadeOut: 0.4,
                anim: {
                    travel: [
                        { at: 0.2, value: 0 },
                        { at: 3.8, value: 1, ease: 'in-out-cubic' },
                    ],
                    scale: [
                        { at: 0.2, value: 1 },
                        { at: 2.4, value: 0.72 },
                        { at: 3.8, value: 0.25, ease: 'in-out-cubic' },
                    ],
                    rotate: [{ at: 0.2, value: -12 }, { at: 3.8, value: 160, ease: 'in-out-cubic' }],
                    follow: { points: [[-0.05, 0.72], [0.18, 0.72], [0.34, 0.54], [0.55, 0.54], [0.72, 0.35], [1.05, 0.35]], smooth: true },
                },
            }),
            ...chapter('01 / INPUT', 'A request becomes motion', 0.08, 0.16, 0.35, 6.3),
            text({
                content: 'MOTION\nIS MEANING',
                x: 0.08,
                y: 0.43,
                align: 'left',
                size: 92,
                lineHeight: 1.02,
                bold: true,
                color: C.ink,
                tracking: 0,
                at: 1.15,
                dur: 5.5,
                fadeIn: 0.65,
                fadeOut: 0.4,
                spans: [{ start: 7, end: 17, color: '#82c7ff' }],
            }),
            text({ content: 'OpenCut / structured film engine', x: 0.085, y: 0.76, align: 'left', size: 25, color: C.muted, at: 2.0, dur: 4.5, fadeIn: 0.5 }),
            footnote({ text: 'OBJECT TRANSFORM  ×  PATH TRAVEL  ×  CONTENT PROGRESS', x: 0.08, y: 0.93, size: 18, color: C.faint, at: 2.4, dur: 4.1 }),
        ],
    });
}

// 02 — three metrics occupy different depths; the count ends early and holds.
{
    const s = scenes.numbers;
    film.scene({
        id: 'numbers',
        duration: s.duration,
        transition: { kind: 'iris-wipe', duration: s.transition },
        background: background(['#060a13', '#101d31', '#05070e']),
        items: [
            text({ content: '02', x: 0.88, y: 0.08, size: 230, bold: true, color: '#101d30', at: 0, dur: 8, align: 'right', fadeIn: 0.4, fadeOut: 0.4 }),
            ...chapter('02 / SCALE', 'Count fast. Hold the answer.', 0.08, 0.13, 0.15, 7.5),
            frame(0.27, 0.55, 0.34, 0.36, 0.4, 7.2),
            counter({ id: 'metric-frames', at: 0.7, dur: 6.7, from: 0, to: 2355, countDur: 1.55, x: 0.27, y: 0.46, size: 108, color: C.ink, decimals: 0, fadeIn: 0.2, fadeOut: 0.35 }),
            monoLabel('FRAMES / ONE CONTINUOUS TAKE', 0.27, 0.68, 1.0, 6.2, 'center'),
            counter({ at: 1.1, dur: 6.2, from: 0, to: 1080, countDur: 1.2, x: 0.73, y: 0.39, size: 76, color: C.accent, suffix: 'p', fadeIn: 0.2, fadeOut: 0.35 }),
            counter({ at: 1.5, dur: 5.8, from: 0, to: 30, countDur: 0.9, x: 0.73, y: 0.57, size: 76, color: C.cyan, suffix: ' fps', fadeIn: 0.2, fadeOut: 0.35 }),
            path({ points: [[0.48, 0.77], [0.6, 0.77]], color: C.faint, stroke: 2, at: 1.8, dur: 5.4, fadeIn: 0.4 }),
            text({ content: 'The number and the visible window\nare no longer the same clock.', x: 0.73, y: 0.72, size: 24, lineHeight: 1.5, color: C.muted, at: 2.1, dur: 5.1, align: 'center', fadeIn: 0.45, fadeOut: 0.35 }),
        ],
    });
}

// 03 — data is a spatial system, not a row of identical cards.
{
    const s = scenes.throughput;
    film.scene({
        id: 'throughput',
        duration: s.duration,
        transition: { kind: 'slices-wipe', duration: s.transition },
        background: background(['#050912', '#0d1a2d', '#04070d']),
        camera: { zoomFrom: 1.08, zoomTo: 1.0, focusFrom: [0.42, 0.52], focusTo: [0.5, 0.5] },
        items: [
            ...chapter('03 / THROUGHPUT', 'Every category earns its place', 0.08, 0.12, 0.15, 7.6),
            chart({
                at: 0.55,
                dur: 7.1,
                x: 0.43,
                y: 0.57,
                w: 0.59,
                h: 0.48,
                domain: [0, 100],
                bars: [
                    { values: [28, 44, 39, 63, 72, 58, 86, 94], color: C.accent },
                    { values: [18, 31, 35, 42, 51, 49, 62, 71], color: '#2c496d' },
                ],
                axis: C.faint,
                grid: '#17243a',
                yTicks: [{ value: 25, label: '25' }, { value: 50, label: '50' }, { value: 75, label: '75' }, { value: 100, label: '100' }],
                xLabels: ['IN', 'MAP', 'FILTER', 'INDEX', 'LINK', 'RANK', 'PROVE', 'SHIP'],
                labelSize: 18,
                valueLabels: false,
                anim: { progress: [{ at: 0.55, value: 0 }, { at: 4.1, value: 1, ease: 'in-out-cubic' }] },
                fadeIn: 0.25,
                fadeOut: 0.35,
            }),
            callout({
                at: 3.7,
                dur: 4.1,
                ax: 0.73,
                ay: 0.36,
                x: 0.82,
                y: 0.24,
                text: 'EVIDENCE',
                note: 'the final category stays readable',
                size: 23,
                color: C.warm,
                textColor: C.ink,
                panel: C.panel,
                elbow: true,
                progress: 1,
                fadeIn: 0.3,
                fadeOut: 0.3,
            }),
            frame(0.82, 0.61, 0.25, 0.24, 1.2, 6.4, '#0b1525'),
            counter({ at: 1.5, dur: 6.1, from: 0, to: 99.98, decimals: 2, countDur: 2.4, x: 0.82, y: 0.53, size: 50, color: '#8df5e9', fadeIn: 0.2, fadeOut: 0.3 }),
            monoLabel('% INDEXED', 0.82, 0.66, 1.8, 5.8, 'center'),
            footnote({ text: 'sample values for the motion study, not benchmark claims', x: 0.08, y: 0.94, size: 18, color: C.faint, at: 2.0, dur: 5.6 }),
        ],
    });
}

// 04 — code and annotations share the same evidence frame.
{
    const s = scenes.evidence;
    film.scene({
        id: 'evidence',
        duration: s.duration,
        transition: { kind: 'crossfade', duration: s.transition },
        background: background(['#070b13', '#111c2d', '#050810']),
        items: [
            ...chapter('04 / PROOF', 'One source. Multiple views.', 0.08, 0.12, 0.15, 7.6),
            frame(0.35, 0.58, 0.54, 0.54, 0.35, 7.2, '#0a1322'),
            code({
                at: 0.65,
                dur: 6.8,
                x: 0.11,
                y: 0.34,
                size: 25,
                lineHeight: 1.55,
                typing: 34,
                lines: [
                    'const trajectory = await index.read(request)',
                    'const matches = edges.filter(isVisible)',
                    '',
                    'for (const proof of matches) {',
                    '  await timeline.reveal(proof.id)',
                    '}',
                    '',
                    'return delivery.verify(master)',
                ],
                theme: { panel: '#0a132200' },
                fadeIn: 0.25,
                fadeOut: 0.35,
            }),
            callout({ at: 2.7, dur: 4.7, ax: 0.56, ay: 0.55, x: 0.79, y: 0.42, text: 'stable identity', note: 'motion follows objects, not array slots', size: 23, color: C.cyan, panel: '#101d31', fadeIn: 0.3, fadeOut: 0.3 }),
            callout({ at: 4.3, dur: 3.1, ax: 0.47, ay: 0.74, x: 0.77, y: 0.75, text: 'encoded delivery', note: 'measured after decode', size: 23, color: C.warm, panel: '#101d31', fadeIn: 0.3, fadeOut: 0.3 }),
            // Screen space keeps the review HUD fixed during the shot move.
            text({ space: 'screen', content: 'REC  /  REVIEW 04', x: 0.92, y: 0.075, size: 18, color: C.cyan, align: 'right', tracking: 3, at: 0.5, dur: 7.1, fadeIn: 0.2, fadeOut: 0.25 }),
            shape({ space: 'screen', shape: 'circle', x: 0.825, y: 0.094, w: 0.012, h: 0.012, color: C.warm, at: 0.5, dur: 7.1, fadeIn: 0.2, fadeOut: 0.25 }),
        ],
    });
}

// 05 — two visual fields overlap; the camera move helps compare them.
{
    const s = scenes.lens;
    film.scene({
        id: 'lens',
        duration: s.duration,
        transition: { kind: 'flash', duration: s.transition },
        background: background(['#050811', '#14243c', '#04060c']),
        camera: { zoomFrom: 1.0, zoomTo: 1.22, focusFrom: [0.35, 0.5], focusTo: [0.64, 0.5], ease: 'in-out-cubic' },
        items: [
            path({ points: [[0.08, 0.76], [0.24, 0.32], [0.42, 0.68], [0.6, 0.28], [0.79, 0.62], [0.94, 0.38]], smooth: true, color: C.accent, stroke: 3, blend: 'add', at: 0, dur: 7, anim: { progress: [{ at: 0, value: 0 }, { at: 3.5, value: 1 }] }, fadeIn: 0.4, fadeOut: 0.4 }),
            path({ points: [[0.08, 0.79], [0.24, 0.35], [0.42, 0.71], [0.6, 0.31], [0.79, 0.65], [0.94, 0.41]], smooth: true, color: '#2b486e', stroke: 18, opacity: 0.2, at: 0, dur: 7, fadeIn: 0.5, fadeOut: 0.4 }),
            ...chapter('05 / LENS', 'Move with the information', 0.08, 0.13, 0.2, 6.8),
            text({ content: 'WORLD', x: 0.24, y: 0.79, size: 24, color: C.muted, tracking: 5, at: 1.0, dur: 5.8, align: 'center' }),
            text({ content: 'SCREEN', x: 0.76, y: 0.79, size: 24, color: C.warm, tracking: 5, at: 1.0, dur: 5.8, align: 'center' }),
            shape({ space: 'screen', shape: 'rect', x: 0.5, y: 0.5, w: 0.31, h: 0.002, color: '#405470', opacity: 0.65, at: 0, dur: 7, fadeIn: 0.4, fadeOut: 0.4 }),
            text({ space: 'screen', content: 'FIXED HUD / MOVING WORLD', x: 0.5, y: 0.88, size: 18, color: C.muted, align: 'center', tracking: 3, at: 0.8, dur: 6, fadeIn: 0.3, fadeOut: 0.3 }),
            glow({ x: 0.64, y: 0.42, radius: 0.18, color: '#276ca8', intensity: 0.32, at: 0, dur: 7, fadeIn: 0.8 }),
        ],
    });
}

// 06 — a quiet sign-off; the route completes instead of adding more noise.
{
    const s = scenes.close;
    film.scene({
        id: 'close',
        duration: s.duration,
        transition: { kind: 'crossfade', duration: s.transition },
        background: background(['#04070d', '#0b1627', '#03050a']),
        items: [
            path({ points: [[0.12, 0.67], [0.32, 0.67], [0.44, 0.5], [0.58, 0.5], [0.72, 0.36], [0.88, 0.36]], smooth: true, color: C.accent, stroke: 2, at: 0, dur: 5, anim: { progress: [{ at: 0, value: 0 }, { at: 2.4, value: 1 }] }, fadeIn: 0.4, fadeOut: 0.5 }),
            shape({ shape: 'circle', x: 0.5, y: 0.43, w: 0.075, h: 0.075, color: C.warm, opacity: 0.9, at: 1.4, dur: 3.4, fadeIn: 0.5, fadeOut: 0.5, anim: { scale: [{ at: 1.4, value: 0.6 }, { at: 2.4, value: 1, ease: 'out-back' }] } }),
            text({ content: 'Make motion mean something.', x: 0.5, y: 0.56, size: 54, bold: true, color: C.ink, tracking: 0.5, at: 1.8, dur: 3, align: 'center', fadeIn: 0.55, fadeOut: 0.45 }),
            monoLabel('OPENCUT  /  STRUCTURED FILM ENGINE', 0.5, 0.7, 2.2, 2.6, 'center'),
            footnote({ text: 'all visuals generated in-tree · no external footage', x: 0.5, y: 0.92, size: 18, color: C.faint, align: 'center', at: 2.4, dur: 2.4 }),
            grain({ at: 0, dur: 5, strength: 0.025, density: 7000, fadeIn: 0.5, fadeOut: 0.5 }),
        ],
    });
}

// A restrained A-minor pulse. Patterns own the drums; notes and clips own the
// harmonic layer. Final delivery loudness is checked after AAC decoding.
film.audio({
    bgm: { volume: 0.055, mood: 'pad' },
    patterns: [
        { at: 0, preset: 'half-time', bpm: 108, bars: 2, volume: 0.34 },
        { at: 7.2, preset: 'four-on-floor', bpm: 116, bars: 4, volume: 0.3 },
        { at: 23.2, preset: 'breakbeat', bpm: 116, bars: 4, volume: 0.24 },
        { at: 30.1, preset: 'half-time', bpm: 108, bars: 3, volume: 0.28 },
    ],
    notes: [
        { at: 0.2, instrument: 'strings', note: 45, duration: 6.2, velocity: 0.28 },
        { at: 6.8, instrument: 'bass', note: 45, duration: 2.8, velocity: 0.36 },
        { at: 7.2, instrument: 'strings', note: 48, duration: 7.2, velocity: 0.3 },
        { at: 15.2, instrument: 'bass', note: 41, duration: 3.2, velocity: 0.34 },
        { at: 15.6, instrument: 'pluck', note: 60, duration: 1.1, velocity: 0.24 },
        { at: 17.0, instrument: 'pluck', note: 64, duration: 1.1, velocity: 0.22 },
        { at: 18.4, instrument: 'pluck', note: 67, duration: 1.2, velocity: 0.22 },
        { at: 23.2, instrument: 'strings', note: 43, duration: 7.4, velocity: 0.28 },
        { at: 23.6, instrument: 'pluck', note: 62, duration: 1.0, velocity: 0.22 },
        { at: 25.2, instrument: 'pluck', note: 67, duration: 1.0, velocity: 0.2 },
        { at: 23.2, instrument: 'bass', note: 40, duration: 3.0, velocity: 0.32 },
        { at: 23.4, instrument: 'strings', note: 45, duration: 6.2, velocity: 0.28 },
        { at: 30.1, instrument: 'pad', note: 50, duration: 6.2, velocity: 0.24 },
        { at: 35.7, instrument: 'pluck', note: 69, duration: 1.8, velocity: 0.2 },
    ],
    sfx: [
        { at: 1.1, kind: 'whoosh', volume: 0.16, duration: 0.8 },
        { at: 6.3, kind: 'impact', volume: 0.24, intensity: 0.55 },
        { at: 14.8, kind: 'tick', volume: 0.18 },
        { at: 22.8, kind: 'riser', volume: 0.13, duration: 1.1 },
        { at: 30.8, kind: 'whoosh', volume: 0.17, duration: 0.7 },
        { at: 30.1, kind: 'impact', volume: 0.2, intensity: 0.45 },
        { at: 35.9, kind: 'sub', volume: 0.16, duration: 1.2 },
    ],
});

export default film;

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const out = process.argv[2] ?? 'motion-semantics.mp4';
    const fromIndex = process.argv.indexOf('--from');
    const toIndex = process.argv.indexOf('--to');
    const startFrame = fromIndex >= 0 ? Math.round(Number(process.argv[fromIndex + 1]) * 30) : undefined;
    const endFrame = toIndex >= 0 ? Math.round(Number(process.argv[toIndex + 1]) * 30) : undefined;
    const stats = film.render(out, { startFrame, endFrame, loudnessTargetLufs: -14, limiterCeilingDb: -1 });
    console.log(`rendered ${stats.frames} frames -> ${stats.out}`);
    console.log(`compositor: ${stats.compositor}`);
    console.log(`pcm: ${stats.loudness?.pcm_before_lufs.toFixed(2)} -> ${stats.loudness?.pcm_after_lufs.toFixed(2)} LUFS`);
    console.log(`timings: ${JSON.stringify(stats.timings)}`);
}
