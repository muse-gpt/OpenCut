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
- `sfx({ room: { size, damp } })` 把声源放进一个有尺度与吸收的房间：三条早期反射按镜像行程差延时，房间越大越晚、声源越远越贴近直达声，吸收越高反射越轻越暗。不声明 `room` 时波形与旧版逐字节一致。

## 实测词界的字幕与卡拉 OK

语音引擎给出的词边界（毫秒）是唯一的对齐依据，字幕断句和高亮都不再靠字数猜。

```ts
const words = [
    { text: '蓄水', startMs: 0, endMs: 400 },
    { text: '到达', startMs: 420, endMs: 700 },
    { text: '阈值', startMs: 760, endMs: 1000 },
];

// 一次编排：旁白、字幕与高亮共用同一组已放置词范围。
const take = film.narration({ src: 'voice.wav', words });

// 绝对工程帧；写回生产册时减去场景起点。
const cues = film.cuesFromWords(take.words, { gapMs: 200, maxChars: 18, minFrames: 12 });
film.production({ cues: cues.map((cue, index) => ({ id: `c${index}`, shot: 's1', range: cue.range, text: cue.text, timing: { kind: 'measured', source: 'tts' } })) });

// 直接给 text({ karaoke }) 用。
const highlight = film.karaokeFromWords('蓄水到达阈值。', take.words, '#7aa2ff');
film.scene({ duration: 1, items: [text({ at: 0, dur: 1, content: '蓄水到达阈值。', size: 10, y: 0.5, karaoke: highlight })] });
```

- 断句只依据两件实测事实：词间停顿达到 `gapMs`，或者再加一个词会超过 `maxChars`；词本身从不被切开。
- 换行、阅读速度与最短时长复用导出和烧录用的同一套规则，读不过来的行报错并指出第几条，不悄悄改时间轴。
- 中文词之间不补空格，两侧都是拉丁字母或数字时才补一个。
- 高亮区间以 `content` 的 Unicode 标量索引给出，词间与结尾的标点并入前一个词；词表里出现 `content` 找不到的词直接报错。
- 时钟取工程的精确时基，`30000/1001` 下 `1001 ms` 正好是 30 帧。

## 可编辑的运动曲线

```ts
film.scene({
    duration: 2,
    items: [shape({
        shape: 'rect', at: 0, dur: 2, x: 0.5, y: 0.5, w: 0.12, h: 0.2,
        anim: anim({ x: { keys: [
            { at: 0, value: 0.2, ease: 'in-out-cubic' },
            // 预览式加速：先慢、冲过头、再回到目标。
            { at: 2, value: 0.8, curve: [0.3, 1.6, 0.7, 1.0] },
        ] } }),
    })],
});
```

- `curve` 是 `[x1, y1, x2, y2]` 的三次贝塞尔，语义与 CSS `cubic-bezier` 一致：两个 x 控制点必须在 `0..=1`，y 可以超出，所以能表达预判、回弹与自定义加/减速。
- 声明 `curve` 的键不再使用 `ease`；未声明的键继续走命名曲线。端点始终精确命中键值，动画不会因为曲线求解精度停在中途。
- x 超出合同或分量不是有限数会在绘制前报错并指出第几个键。

## Reproducible runs

- `open-cut build` prints the native version, the exact source revision and whether the tree was dirty, so a file can be traced back to its binary.
- `RenderStats` reports the frame range, fonts actually loaded, a project hash and optional slots left empty.
- `--from/--to` export an interval renumbered from zero; `--cancel-file` stops between frames and keeps the previous output.

## 工程与审看会话

- 工程是目录：可选 `opencut.project.json`、一个影片入口模块，以及入口读取的文件。描述文件（`open-cut.project/v0`）只声明入口，不是第二份工程：

  ```json
  {
    "schema": "open-cut.project/v0",
    "name": "Astra",
    "entry": "film.ts",
    "output": "dist",
    "assets": "assets"
  }
  ```

- 发现顺序：显式影片模块 → 目录内 `opencut.project.json` → 目录内唯一的 `film.ts`/`film.mts`/`film.mjs`/`film.js` → `project_entry_missing`；同时存在多个候选时报 `project_entry_ambiguous`。显式给出模块时以模块为准，既有的 `open-cut render films/x.ts` 不需要迁移。
- `entry`/`output`/`assets` 必须是工程根内的相对路径；绝对路径和 `..` 逃逸按 `project_path_escape` 拒绝。
- `open-cut session <目录|影片>` 生成 `open-cut.session/v0` 快照并写入 `<工程根>/.opencut/sessions/<revision>.json`：编译后的工程事实、生产册计数与按绝对帧解析的镜头/面板/cue、校验报告、任务计划、native 构建来源与宿主能力。
- `revision` 由工程、生产册与素材摘要算出；素材按 id 排序参与哈希，声明顺序不改变同一作品的身份。`sourceDigest` 单独记录入口与描述文件，用来区分“源码改了但结果没变”。
- 快照是缓存而不是真相：同一 revision 重写得到相同字节，删掉目录只丢缓存。`open-cut gui` 打开工程时先写快照，再把快照交给原生窗口。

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
