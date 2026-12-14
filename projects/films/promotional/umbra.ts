/**
 * UMBRA • an imaginary eclipse in three woodcut plates.
 * node projects/films/promotional/umbra.ts [output.mp4] [--original | --arrangement | --dry | --mix | --wind] [--stems]
 * node projects/films/promotional/umbra.ts dist/breath --compare  (4–12 s, same score)
 * node projects/films/promotional/umbra.ts dist/bow --bows  (compare one bow with three attacks)
 * node projects/films/promotional/umbra.ts dist/flight --flight  (fixed, moving, receding)
 * No fonts, bitmaps or recorded tracks. All coordinates refer to a 1600 × 900 plate.
 */
import { pathToFileURL } from 'node:url';
import { Film, glow, grain, path, shape } from '@wae/open-cut';
import type { ItemInput, NoteInput, SfxInput } from '@wae/open-cut';

type Point = [number, number];
const film = new Film({ width: 1600, height: 900, fps: 24, post: { vignette: 0.15 } });
const { sin, cos, PI } = Math;
const ink = '#151321', paper = '#ffefbc', red = '#ed4221';
const seq = <T>(n: number, f: (i: number) => T) => Array.from({ length: n }, (_, i) => f(i));
const noise = (i: number) => { const n = sin(i * 238.17 + 8.4) * 3125.993; return n - Math.floor(n); };
const xy = ([x, y]: Point): Point => [x / 1600, y / 900];
const still = { dur: 30, fadeIn: 0, fadeOut: 0 };
function block(fill: string, points: Point[]) {
    return path({ ...still, points: points.map(xy), closed: true, color: fill, fill, stroke: 0 });
}
function ellipse(x: number, y: number, r: number, color: string, ry = r) {
    return shape({ ...still, shape: 'circle', color, x: x / 1600, y: y / 900, w: r / 800, h: ry / 450 });
}
function light(x: number, y: number, r: number, intensity: number, color = '#ffb348') {
    return glow({ ...still, x: x / 1600, y: y / 900, radius: r / 1600, color, intensity });
}
function pine(x: number, y: number, h: number, color: string) {
    const side = (s: number) => seq(13, i => {
        const t = (i + 1) / 14, width = h * s * t ** 0.75 * (0.104 + noise(x + i * s) * 0.11);
        const level = y - h * (1 - 0.93 * t);
        return [[x + width * 0.24, level - h * 0.078], [x + width * 0.74, level - h * 0.016],
            [x + width, level], [x + width * 0.66, level - h * 0.002], [x + width * 0.8, level + h * 0.015]] as Point[];
    }).flat();
    return block(color, [...side(1), [x + h * 0.025, y], [x - h * 0.025, y], ...side(-1).reverse()]);
}

// Cut the silhouette into crags, then print the lit and shaded faces separately.
function range(base: number, height: number, seed: number, shadow: string, lit: string) {
    const peaks = seq<Point>(13, i => [i * 154 - 126, base - height * (0.16 + noise(seed + i) * 0.55 + 0.28 * cos(i * 0.95 + seed))]);
    const ridge: Point[] = [];
    const faces: ItemInput[] = [];
    for (let i = 0; i < peaks.length - 1; i++) {
        const [x, y] = peaks[i]!, [u, v] = peaks[i + 1]!;
        const edge = seq<Point>(22, j => {
            const t = j / 22;
            return [x + (u - x) * t, y + (v - y) * t + sin(t * PI) * height * (0.08 * sin(14 * t + seed) + 0.04 * noise(i * 72 + j))];
        });
        ridge.push(...edge);
        if ((x < 820) === (v > y)) {
            faces.push(block(lit, [...edge, [u, v], [x + 42, y + height * 0.67], [x + 60, y + height * 0.31], [x + 26, y + height * 0.39]]));
        }
    }
    return [block(shadow, [...ridge, [1800, 980], [-180, 980]]), ...faces];
}

// A curved leading edge, separated primary feathers and two trailing legs.
function crane(x: number, y: number, w: number, phase: number, color: string) {
    const pose = (p: Point[]) => block(color, p.map(([a, b]) => [x + a * w, y + b * w]));
    const rise = sin(phase) * 0.64;
    const pinions = seq<Point>(14, i => [-0.39 + i * 0.024, -rise * (0.57 + i * 0.043 - (i % 2 ? 0.16 : 0))]);
    return [
        pose([[-0.4, 0.012], [-0.14, -0.041], [0.08, -0.055], [0.29, -0.099], [0.37, -0.098], [0.54, -0.057],
            [0.32, -0.063], [0.13, -0.009], [0.02, 0.048], [-0.18, 0.034], [-0.55, 0.104], [-0.24, 0.021]]),
        pose([[0.12, -0.01], [0.075, -rise * 0.62 - 0.08], [-0.06, -rise * 1.09], ...pinions.reverse(), [-0.14, 0.012]]),
        pose([[-0.11, 0], [0.11, rise * 0.35 + 0.05], [0.14, rise * 0.67], [0.09, rise * 0.91], [0.03, rise * 0.76],
            [0.02, rise * 0.87], [-0.06, rise * 0.63], [-0.09, rise * 0.69], [-0.125, rise * 0.48], [-0.18, 0.02]]),
    ];
}
const flightX = (progress: number) => -160 + progress * 2140;
function flight(dur: number, count: number, near: boolean) {
    return film.cels({ dur, hold: near ? 1 : 2 }, ({ seconds: t, progress: p }) =>
        seq(count, i => {
            const x = flightX(p) - i * 93;
            const y = (near ? 507 : 384) - 246 * p + 53 * sin(4 * p + 1) + (i % 2 ? 1 : -1) * i * 23;
            const bird = crane(x, y, near ? 325 - p * 140 : 60 - 3 * i, 4.2 * t + i * 1.5, ink);
            if (i === 0) bird[0] = { ...bird[0]!, id: near ? 'crane' : 'flock' };
            return bird;
        }).flat());
}
function mist(n: number, color: string) {
    return seq(n, i => {
        const x = noise(i + 0.3) * 1800 - 100, y = 142 + noise(i * 5) * 348, length = 100 + 470 * noise(i + 20);
        const h = 2 + 9 * noise(i * 8);
        return block(color, [[x - length, y], [x - 60, y - h], [x, y - h * 0.7], [x + length * 0.47, y], [x - 16, y + 1]]);
    });
}
const paperGrain = grain({ ...still, strength: 0.1, density: 56000 });
film.scene({
    id: 'passage', duration: 4, background: { kind: 'v-gradient', colors: ['#ab2835', '#ff7843', '#ffc875', '#fee1a0'] },
    camera: { zoomFrom: 1.28, zoomTo: 1.02, focusFrom: [0.39, 0.51], focusTo: [0.50, 0.5], ease: 'in-out-sine' },
    items: [
        light(914, 391, 600, 0.36), ellipse(914, 391, 307, paper), ...mist(13, '#ffb361'),
        ...range(760, 326, 12, '#d65337', '#ff9350'), ...range(880, 403, 23, '#82233a', '#bd3840'),
        ...flight(4, 1, true), ...range(1020, 351, 3, ink, '#3a1c33'),
        ...seq(58, i => pine(i * 29, 948, (96 + noise(i) * 176) * (1 + 0.86 * cos(i / 11)), ink)), paperGrain,
    ],
});

// Match cut into the rim. The flare is located on the last exposed edge.
function corona(x: number, y: number, r: number) {
    return seq(124, i => {
        const a = i * 2 * PI / 124, length = r * (0.06 + noise(i) ** 3 * 0.43) * (1 + 0.43 * cos(5 * a));
        const polar = (l: number, b: number): Point => [x + l * cos(b), y + l * sin(b)];
        return block(i % 4 ? '#f38c46' : paper, [
            polar(r - 3, a - 0.018), polar(r + length * 0.43, a + 0.003),
            polar(r + length, a + 0.033), polar(r, a + 0.013),
        ]);
    });
}
const night = '#100e1c';
film.scene({
    id: 'contact', duration: 4, background: { kind: 'radial', center: '#79322d', edge: night },
    camera: { zoomFrom: 2.5, zoomTo: 1, focusFrom: [0.67, 0.46], focusTo: [0.5, 0.5], ease: 'out-cubic' },
    items: [
        light(800, 450, 690, 0.66), ...corona(800, 450, 318), { ...ellipse(800, 450, 320, paper), id: 'disk' },
        ...film.cels({ dur: 4 }, ({ progress: p }) => {
            const d = 639 * (1 - Math.min(1, p / 0.79)) ** 1.48;
            return [ellipse(800 - d, 450 - 0.24 * d, 315, night)];
        }),
        { ...light(1106, 518, 277, 1.65, '#fff6ce'), id: 'flare', at: 2.56, dur: 0.84, fadeIn: 0.39, fadeOut: 0.45 },
        { ...block(paper, [[420, 518], [1099, 515], [1106, 426], [1112, 515], [1630, 518], [1111, 522], [1106, 590], [1100, 522]]),
            at: 2.77, dur: 0.4, fadeIn: 0.18, fadeOut: 0.22 }, paperGrain,
    ],
});

const shore = 637;
const sunset = { at: 2.1, dur: 7.5, fadeIn: 2.3, fadeOut: 0 };
const day = (item: ItemInput) => ({ ...item, ...sunset });
const cliff: Point[] = [[-30, 557], [172, 660], [252, 691], [377, 677], [465, 670], [536, 683], [550, 694],
    [493, 712], [486, 741], [399, 787], [378, 854], [290, 930], [-30, 930]];
const traveler = [
    block(ink, [[410, 678], [420, 627], [428, 612], [441, 616], [449, 646], [443, 664], [448, 677], [438, 677], [434, 651], [424, 678]]),
    ellipse(434, 606, 10, ink), block(ink, [[409, 608], [433, 592], [457, 607]]),
    block(red, [[423, 615], [440, 615], [435, 645], [399, 664], [416, 637]]),
    ...film.cels({ dur: 8, hold: 2 }, ({ seconds: t }) => {
        const scarf = seq<Point>(25, i => [438 - 4.5 * i, 617 + i * (0.52 * sin(i * 0.37 - t * 6) - 0.61)]);
        return [block(red, [...scarf, ...scarf.map<Point>(([x, y], i) => [x, y + 6 - 0.19 * i]).reverse()])];
    }),
];
const ridges = (warm: boolean) => [
    ...range(719, 271, 14, warm ? '#cf6348' : '#51425f', warm ? '#ffb861' : '#856075'),
    ...range(799, 323, 7, warm ? '#883044' : '#30273f', warm ? '#eb7547' : '#50465e'),
    block(warm ? '#e58250' : '#352e4a', [[0, shore], [1600, shore], [1600, 900], [0, 900]]),
];
film.scene({
    id: 'return', duration: 8, background: { kind: 'v-gradient', colors: ['#ae2536', '#fa653b', '#ffbc62', '#ffd97c'] },
    camera: { zoomFrom: 1.42, zoomTo: 1, focusFrom: [0.561, 0.456], focusTo: [0.5, 0.5], ease: 'in-out-sine' },
    items: [
        shape({ ...still, shape: 'rect', x: 0.5, y: 0.5, w: 1.1, h: 1.1, color: '#18152b', dur: 4.6, fadeOut: 2.8 }),
        ...seq(98, i => ({ ...ellipse(noise(i) * 1600, noise(i + 121) * 400, 0.6 + noise(i * 5) * 1.1, '#f2c595'), dur: 3.1, fadeOut: 1.4 })),
        light(976, 356, 520, 0.64), ...corona(976, 356, 188), { ...ellipse(976, 356, 190, paper), id: 'returning-sun' },
        ...film.cels({ dur: 5.5 }, ({ seconds: t }) => {
            // Only the overlap is silhouetted. No opaque second disc crosses the sky.
            const d = Math.max(0, t - 1.8) ** 1.65 * 55;
            if (d >= 376) return [];
            if (d <= 4) return [ellipse(976 + d, 356, 186, night)];
            const angle = Math.acos((d * d + 190 ** 2 - 186 ** 2) / (380 * d));
            const inner = Math.acos((d * d + 186 ** 2 - 190 ** 2) / (372 * d));
            const arc = (x: number, radius: number, start: number, span: number) => seq<Point>(90, i => {
                const a = start + span * i / 89;
                return [x + radius * cos(a), 356 + radius * sin(a)];
            });
            return [block(night, [...arc(976, 190, -angle, 2 * angle), ...arc(976 + d, 186, PI - inner, 2 * inner)])];
        }),
        ...mist(9, '#ff9955').map(day), ...ridges(false), ...ridges(true).map(day),
        ...seq(95, i => {
            const y = shore + 3 + noise(i + 4) * 260, w = 8 + noise(i + 42) * 91;
            const x = 976 + (noise(i) - 0.5) * (95 + 1.4 * (y - shore));
            return { ...ellipse(x, y, w, i % 3 ? '#ffcb74' : paper, 1 + noise(i) * 2.7), at: 1.95 + noise(i) * 2, fadeIn: 0.9,
                anim: { opacity: seq(12, k => ({ at: k * 0.72, value: 0.23 + noise(i * 11 + k) * 0.77 })) } };
        }),
        ...flight(8, 6, false), block(ink, cliff),
        block(ink, [[1120, 910], [1304, 816], [1448, 770], [1610, 637], [1610, 910]]),
        ...seq(28, i => pine(1310 + i * 12, 850 - i * 6, (40 + noise(i) * 143) * (0.2 + i / 17), ink)),
        ...seq(15, i => pine(i * 19, 695 + i, (195 + noise(i) * 362) * (1 - i / 16), ink)),
        ...traveler, paperGrain,
    ],
});

const notes: NoteInput[] = [];
for (const [at, root] of [[0, 38], [2, 34], [4, 31], [6, 33], [8, 38], [10, 34], [12, 41], [14, 38]] as const) {
    for (const n of [root, root + 7, root + 14]) {
        notes.push({ at, instrument: 'strings', note: n, velocity: at < 8 ? 0.16 : 0.24, duration: 1.96, tone: 0.32 });
    }
}
[74, 69, 65, 62, 57, 62, 65, 69, 72, 77, 74].forEach((note, i) =>
    notes.push({ at: [0.4, 1.5, 2.2, 3.25, 7, 8, 9.8, 10.25, 11, 12, 13.55][i]!, instrument: 'bell', note, duration: 1.75, velocity: 0.22 }));
const sfx: SfxInput[] = [
    { at: 0, kind: 'ambience', duration: 4, volume: 0.14 },
    { at: 1.4, kind: 'whoosh', duration: 1.25, pan: -0.35, volume: 0.13 },
    { at: 3.78, kind: 'sub', volume: 0.43, duration: 2.8 },
    { at: 4, kind: 'riser', duration: 2.95, volume: 0.24 },
    { at: 6.96, kind: 'impact', volume: 0.42, duration: 1.4 },
    { at: 9.81, kind: 'sparkle', duration: 2.8, volume: 0.17 },
];
// The wing moves left to right. At totality even the pedal dies away.
function valley() {
    const notes: NoteInput[] = [];
    function part(track: string, instrument: NoteInput['instrument'], pan: number, tone: number,
        phrase: [at: number, key: number, length: number, velocity: number][]) {
        for (const [at, note, duration, velocity] of phrase) {
            notes.push({ track, group: 'score', instrument, at, note, duration, velocity, tone, pan });
        }
    }
    part('cello', 'strings', -0.31, 0.18, [
        [0.62, 38, 3.76, 0.19], [4.2, 36, 1.65, 0.21], [5.67, 35, 1.15, 0.24],
        [8.45, 31, 2.7, 0.13], [11, 34, 1.95, 0.18], [12.7, 38, 2.78, 0.17],
    ]);
    part('viola', 'strings', 0.52, 0.27, [
        [2.9, 57, 3.95, 0.13], [9.63, 53, 2.17, 0.11], [11.6, 52, 1.43, 0.14], [12.9, 50, 2.28, 0.15],
    ]);
    part('bow', 'strings', -0.62, 0.39, [
        [4, 62, 1.31, 0.1], [5.15, 60, 0.95, 0.14], [5.98, 58, 0.83, 0.18],
        [10.43, 62, 1.3, 0.11], [11.65, 65, 1.67, 0.15], [13.2, 69, 1.86, 0.1],
    ]);
    part('bronze', 'bell', 0.18, 0.23, [
        [0.25, 62, 2.55, 0.29], [1.12, 69, 1.91, 0.18], [2.54, 65, 2.83, 0.23],
        [8.12, 50, 3.05, 0.2], [10.25, 74, 2.74, 0.22], [11.16, 81, 1.93, 0.12], [12.58, 77, 3.22, 0.2],
    ]);
    part('answer', 'keys', -0.45, 0.24, [[13.44, 64, 1.72, 0.21], [14.16, 62, 1.8, 0.24]]);
    const sfx: SfxInput[] = [
        { track: 'air', kind: 'ambience', at: 0, duration: 5.68, volume: 0.16, brightness: 0.28, pan: -0.72, seed: 12 },
        { track: 'air', kind: 'ambience', at: 0.4, duration: 5.87, volume: 0.13, brightness: 0.42, pan: 0.7, seed: 13 },
        { track: 'wings', kind: 'whoosh', at: 1.12, duration: 0.66, pitch: 0.49, brightness: 0.2, volume: 0.21, pan: -0.58 },
        { track: 'wings', kind: 'whoosh', at: 1.54, duration: 0.42, pitch: 0.74, brightness: 0.42, volume: 0.11, pan: 0.28 },
        { track: 'wings', kind: 'whoosh', at: 2.08, duration: 0.53, pitch: 0.58, brightness: 0.27, volume: 0.095, pan: 0.65 },
        { track: 'shadow', kind: 'sub', at: 5.25, duration: 1.56, pitch: 0.89, volume: 0.18 },
        { track: 'air', kind: 'ambience', at: 7.82, duration: 8.1, volume: 0.15, brightness: 0.24, pan: 0.78, seed: 3 },
        { track: 'air', kind: 'ambience', at: 9.6, duration: 6.32, volume: 0.2, brightness: 0.47, pan: -0.68, seed: 17 },
        { track: 'wings', kind: 'whoosh', at: 11.4, duration: 1.27, volume: 0.045, pitch: 1.28, pan: -0.64 },
    ];
    return { notes, sfx };
}

export const original = { notes, sfx };
export const arrangement = valley();
// Isolate timbre from arrangement. Keep every event, level and visual cue.
export const performance = {
    ...arrangement,
    notes: arrangement.notes.map((n): NoteInput => ({
        ...n,
        instrument: n.instrument === 'strings' ? 'bowed-section' : n.instrument === 'bell' ? 'bronze-bell' : n.instrument,
    })),
};
export const mix = {
    ...performance,
    mix: {
        size: 0.92, tail: 1.46,
        tracks: [
            { track: 'cello', gain: 0.91, send: 0.14 },
            { track: 'viola', send: 0.31 },
            { track: 'bow', gain: 0.87, send: 0.36 },
            { track: 'bronze', send: 0.47 },
            { track: 'answer', send: 0.22 },
            { track: 'wings', gain: 1.14, send: 0.19 },
            { track: 'air', gain: 1.2, send: 0.32 },
        ],
    },
};
// Keep the room, gain and score fixed for the Foley comparison.
export const foley = {
    ...mix,
    sfx: mix.sfx.map((event): SfxInput => {
        if (event.track === 'air') return { ...event, kind: 'valley-wind' };
        if (event.track === 'wings') return { ...event, kind: event.at < 4 ? 'wing' : 'flock' };
        return event;
    }),
};
// Keep the strings, bell and their room tails. A single breath crosses totality.
export const windBridge = {
    ...foley,
    sfx: [...foley.sfx, {
        track: 'air', kind: 'valley-wind', at: 5.55, duration: 3.16,
        volume: 0.18, brightness: 0.32, pan: 0.08, seed: 29,
    } as SfxInput],
};
const effects = ['shadow', 'wings', 'air'];
// All three strokes follow the same bird. Use the same 96-cel clock for
// overlapping sounds, with closest approach near the centre of the plate.
export function flightTake(recede: boolean) {
    const sfx = foley.sfx.map((event): SfxInput => {
        if (event.kind !== 'wing') return event;
        const first = Math.round(event.at * 24);
        const path = seq(9, i => {
            const at = event.duration! * (i / 8);
            const x = flightX((first + at * 24) / 95);
            const pan = Math.min(1, Math.max(-1, (x - 800) / 800));
            return { at, pan, distance: recede ? Math.hypot(1, pan * 14) : 1 };
        });
        return { ...event, path };
    });
    return { ...foley, sfx };
}
// Only the upper line changes. D–C–B♭ contracts before totality, D–F–A opens
// out after it. Retain the printed attacks as the pitch arrival times.
export function bowTake(slide: number) {
    const line = foley.notes.filter(n => n.track === 'bow');
    const strokes = [line.slice(0, 3), line.slice(3)].map((phrase): NoteInput => {
        const first = phrase[0]!, last = phrase[phrase.length - 1]!;
        const onset = Math.round(first.at * 24) / 24;
        const peak = Math.max(...phrase.map(n => n.velocity!));
        const targets = phrase.map(n => ({
            at: Math.round(n.at * 24) / 24 - onset, note: n.note!, pressure: n.velocity! / peak,
        }));
        return {
            ...first, duration: targets.at(-1)!.at + last.duration!, velocity: peak,
            expression: targets.flatMap((point, i) => i === 0 ? [point] : [
                { ...targets[i - 1]!, at: point.at - slide }, point,
            ]),
        };
    });
    return { ...foley, notes: [...foley.notes.filter(n => n.track !== 'bow'), ...strokes] };
}
film.audio(foley);
film.production({ shots: [
    { id: 'crossing', scene: 'passage', panels: [
        { id: 'near-wing', range: [0, 96], witness: ['crane@40'], purpose: '辨认掠过镜头的鹤。', composition: '剪影横穿暖色山谷。',
            sound: '独听 wings，再静音同一轨。三次掠翼是否像一只鹤从左至右飞过？' },
    ] },
    { id: 'eclipse', scene: 'contact', panels: [
        { id: 'closing', range: [0, 60], witness: ['disk'], purpose: '看清亮面被逐渐遮住。', composition: '镜头从日缘拉回整个圆盘。',
            sound: '独听 score，检查三个弓弦声部是否逐渐收紧。' },
        { id: 'last-light', range: [60, 96], witness: ['flare'], purpose: '最后一道光熄灭。', composition: '亮点从右侧日缘消失。',
            sound: '比较干声与混音。尾响有没有盖住 7 秒附近的停顿？' },
    ] },
    { id: 'reopening', scene: 'return', panels: [
        { id: 'first-breath', range: [0, 72], witness: ['returning-sun'], purpose: '视线从日轮退回山谷。', composition: '星光隐入晨色。',
            sound: '风已先于铜钟回来。关掉 air，比较空间是否变窄。' },
        { id: 'far-flock', range: [72, 192], witness: ['flock@108'], purpose: '借旅人与远鸟交代山谷的尺度。', composition: '近崖轮廓对照远山和水面。',
            sound: '独听 wings，与开头近翼对照。远处的鸟群应当退到乐句后方。' },
    ] },
] });
export default film;
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const baseline = process.argv.includes('--original');
    if (baseline) film.audio(original);
    else if (process.argv.includes('--arrangement')) film.audio(arrangement);
    else if (process.argv.includes('--dry')) film.audio(performance);
    else if (process.argv.includes('--mix')) film.audio(mix);
    else if (process.argv.includes('--wind')) film.audio(windBridge);
    else if (process.argv.includes('--legato')) film.audio(bowTake(0.055));
    else if (process.argv.includes('--flyby')) film.audio(flightTake(true));
    if (process.argv.includes('--flight')) {
        const base = process.argv[2] ?? 'flight';
        for (const [name, take] of Object.entries({ fixed: foley, moving: flightTake(false), receding: flightTake(true) })) {
            const range = { startFrame: 0, endFrame: 96 };
            film.audio(take).renderAudio(base + '-' + name + '.wav', { ...range, loudnessTargetLufs: -18, limiterCeilingDb: -1.5 });
            film.renderAudio(base + '-' + name + '-solo.wav', { ...range, solo: ['wings'], dry: true });
        }
    } else if (process.argv.includes('--bows')) {
        const base = process.argv[2] ?? 'bow';
        for (const [name, take] of Object.entries({ attacks: foley, connected: bowTake(0.055), portamento: bowTake(0.24) })) {
            film.audio(take).renderAudio(base + '-' + name + '.wav', { loudnessTargetLufs: -18, limiterCeilingDb: -1.5 });
            film.renderAudio(base + '-' + name + '-solo.wav', { solo: ['bow'], dry: true });
        }
    } else if (process.argv.includes('--compare')) {
        const base = process.argv[2] ?? 'breath';
        const excerpt = { startFrame: 96, endFrame: 288, loudnessTargetLufs: -19, limiterCeilingDb: -1.5 };
        film.audio(foley).renderAudio(base + '-E.wav', excerpt);
        film.renderAudio(base + '-no-shadow.wav', { ...excerpt, mute: ['shadow'] });
        film.renderAudio(base + '-score.wav', { ...excerpt, mute: effects });
        film.audio(windBridge).renderAudio(base + '-wind.wav', excerpt);
    } else if (process.argv.includes('--stems')) {
        const base = process.argv[2] ?? 'umbra.mp4';
        film.renderAudio(base + '.mix.wav');
        film.renderAudio(base + '.dry.wav', { dry: true });
        film.renderAudio(base + '.no-fx.wav', { mute: baseline ? ['sfx'] : effects });
        if (!baseline) film.renderAudio(base + '.no-shadow.wav', { mute: ['shadow'] });
        for (const track of baseline ? ['notes', 'sfx'] : ['score', 'wings', 'air', 'shadow']) {
            film.renderAudio(base + '.' + track + '.wav', { solo: [track], dry: true });
        }
        film.renderAudio(base + '.excerpt.wav', { startFrame: 96, endFrame: 288, loudnessTargetLufs: -17, limiterCeilingDb: -1.5 });
    } else {
        const result = film.render(process.argv[2] ?? 'umbra.mp4', { audioCodec: 'aac', loudnessTargetLufs: -17, limiterCeilingDb: -1.5 });
        console.log(result.out, result.frames, result.seconds);
    }
}
