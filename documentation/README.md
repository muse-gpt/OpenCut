# OpenCut 开发者手册

## Layout

| Path | Contents |
|---|---|
| `crates/napi` | Node-API surface (`renderProject`, `previewFrame`, `build`) over the pinned media core |
| `packages/open-cut` | TypeScript DSL authoring surface and the `open-cut` CLI |
| `packages/open-cut-<platform>-<arch>` | Staged `.node` addon per host (win32/linux/darwin × x64/arm64) |
| `films` | Reference films written against the DSL |

The scene IR, motion evaluation, raster, text, audio synthesis, codecs and the encoder all live in the shared neutral media tree and are pinned by a full 40-character revision in `Cargo.toml`. This repository owns the authoring surface and the binding, not a second renderer.

## Authoring surface ownership

| Stage | Owner |
|---|---|
| Authoring | TypeScript DSL (`Film`, `text`, `code`, `counter`, `card`, `shape`, `footnote`, `image`, `video`, `progress`, `bands`, `glow`, `grain`, `path`, `chart`, `callout`, `layer`, `instance`); seconds in, frames out |
| IR | neutral `media.scene` — one serializable `Project`; no other input shape exists |
| Motion | neutral `media.motion` — `id`, `anim` keys, `follow`, time windows |
| Import | neutral `media.codec` — images through WIC, video frames and audio through a Media Foundation source reader, cached per path |
| Raster / text | neutral `media.raster` + `media.text` — real font rasterization, CJK/Latin wrapping, per-glyph fallback |
| Audio | neutral `media.audio` + `media.synthesis` + `media.voice` — synthesized BGM/effects/instruments/grooves/singing plus imported clips |
| Encode | neutral `media.codec` — H.264 video plus audio through the Windows Media Foundation sink writer |

Audio codec is negotiated: AAC is preferred and the encoder falls back to FLAC when the host image has no AAC encoder MFT registered.

## Design tokens

```ts
import { Film, colorToken, text } from '@wae/open-cut';

const ink = colorToken('ink');

const film = new Film({ width: 1280, height: 720 })
    .design({
        colors: [
            { role: 'ink', value: '#e9f0fb' },
            { role: 'accent', value: '#7aa2ff', locked: true },
        ],
    });

film.scene({
    duration: 3,
    design: { colors: [{ role: 'ink', value: '#ffd9a0' }] }, // scene override
    items: [text({ at: 0, dur: 3, content: 'theme tokens', color: ink })],
});
```

- Project and scene cards are the same shape; scene cards override project roles.
- A project role marked `locked` cannot be overridden by a scene card with a different value: that is an explicit `invalid_scene`, never a silent priority.
- Unknown roles, duplicate roles and non-color values fail with the structural path.
- `films/design-tokens.ts` is the reference film.

## Media import and explicit failure

```ts
film.scene({
    duration: 8,
    items: [
        image({ src: 'poster.png', x: 0.27, y: 0.44, w: 0.3, h: 0.46, fit: 'contain', radius: 16 }),
        video({ src: 'loop.mp4', srcIn: 1.5, speed: 0.5, x: 0.73, y: 0.44, w: 0.3, h: 0.46, fit: 'cover', crop: { x: 0.1, y: 0, w: 0.8, h: 1 }, audio: { volume: 0.4, fadeIn: 0.2, fadeOut: 0.3 } }),
    ],
});
film.audio({ clips: [{ src: 'beat.wav', at: 21, volume: 0.9 }] });
```

- `fit` is `contain`, `cover` or `stretch`; `radius` clips to rounded corners.
- `crop` is an optional normalized source rectangle `{ x, y, w, h }` applied before `fit`. Coordinates start at the top-left; the rectangle must stay inside `0..1`. This is useful for reframing landscape footage into a vertical shot without scaling the whole scene.
- `anim.cropX` and `anim.cropY` keyframe the crop's left/top edge in normalized source coordinates. They require a static `crop` with `w`/`h`; key values must keep that rectangle inside the source. Key times follow the node clock in seconds.
- `srcIn` is the source offset in **seconds** (compiled to frames for the IR), so a clip can start mid-file.
- `speed` is a positive playback multiplier (default `1`): `0.5` stretches the source to half speed and `2` consumes it twice as fast. Embedded audio uses the same source clock and is resampled with the picture; this is tape-style speed change, so pitch shifts with speed. The output `dur` remains the timeline duration.
- `audio` opts into the container's first audio stream with `volume` (0..1) and `fadeIn`/`fadeOut` authored in seconds; omitted means the video stays silent. Its placement uses the scene-global timeline and its audible interval ends at the scene edge. Embedded audio is currently accepted only on top-level scene video, not inside layers or components.
- `karaoke` progressively highlights Unicode scalar ranges. `color` accepts a design token and each segment supplies `{ start, end, atFrame }`, with activation on the **global project frame clock**. This is useful for lyric/word timings supplied by an LRC importer; it does not change the text content.
- Required sources are preflighted before the encoder opens: a missing or undecodable asset aborts the run with a located error instead of producing a silently incomplete film. Declare `required: false` for an intentional empty slot.
- Relative paths are resolved against the process working directory; Media Foundation needs absolute paths and the core converts them.

## Narration is a slot, not a generator

The pipeline reserves a narration track and mixes a PCM16 WAV you supply at a given frame offset. Narration itself is never synthesized — but singing is.

```ts
film.audio({ bgm: { volume: 0.17 }, narration: { wav: 'voice.wav', delay: 0.5 }, sfx: [] });
```

## Synthesized sound

```ts
film.audio({
    patterns: [{ at: 0, preset: 'four-on-floor', bpm: 120, bars: 2, volume: 0.8 }],
    notes: [{ at: 0, instrument: 'bass', note: 36, duration: 0.6, velocity: 0.7 }],
    voice: [{ at: 2.6, song: { tempoBpm: 100, syllables: [{ onset: 'r', vowel: 'a', pitch: 392, beats: 1 }] } }],
});
```

- Instruments: `kick`, `snare`, `clap`, `hat-closed`, `hat-open`, `tom`, `rim`, `shaker`, `crash`, `bass`, `pluck`, `pad`, `lead`, `bell`, `marimba`, `keys`, `strings`. `note` is a MIDI number (A4 = 69).
- Grooves: `four-on-floor`, `breakbeat`, `trap`, `rock`, `half-time`, `bossa`, `lofi`, `dnb` — or `tracks` with 16 step velocities per bar.
- A song uses five vowels (`a e i o u`), onset classes (`s t n r w y f`), pitch in Hz and duration in beats; the same song and `seed` render byte-identically.
- `kind` and `preset` are mutually exclusive; unknown names and out-of-range parameters are explicit errors, never silent substitutions.

## Reproducible runs

- `open-cut build` prints the native version, the exact source revision and whether the tree was dirty, so a file can be traced back to its binary.
- `RenderStats` reports the frame range, fonts actually loaded, a project hash and optional slots left empty.
- `--from/--to` export an interval renumbered from zero; `--cancel-file` stops between frames and keeps the previous output.

## Quick start

```bash
pnpm install
pnpm run build                       # native binding + TypeScript
node --experimental-strip-types films/demo.ts dist/demo.mp4
node --experimental-strip-types films/design-tokens.ts dist/tokens.mp4

# CLI
node packages/open-cut/dist/cli.js render films/demo.ts --out dist/demo.mp4
node packages/open-cut/dist/cli.js preview films/demo.ts --frame 90 --out dist/frame.png
node packages/open-cut/dist/cli.js build
```

## Platform notes

Prebuilt natives resolve automatically for Windows x64, Linux x64/arm64 and macOS x64/arm64. MP4 encoding runs through Media Foundation (Windows only; N/KN editions need the Media Feature Pack).
