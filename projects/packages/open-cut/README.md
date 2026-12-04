# @wae/open-cut

Code-first video editing: write a film as TypeScript, render it to MP4.

```bash
npm install @wae/open-cut
```

```ts
import { Film, card, text } from '@wae/open-cut';

const film = new Film({ width: 1280, height: 720, fps: 30 })
    .scene(card({ title: 'Hello' }));

film.render('dist/hello.mp4');
```

## CLI

```bash
open-cut render  <film.ts> --out out.mp4 [--from s] [--to s] [--scene id] [--compositor auto|gpu|cpu] [--json]
open-cut verify  <film.ts> --out out.mp4 [--from s] [--to s] [--compositor auto|gpu|cpu] [--json]
open-cut preview <film.ts> --frame N --out frame.png [--json]
open-cut preview <film.ts> --at s --out frame.png [--json]
open-cut preview <film.ts> --from s --to s --out dir/ [--json]
open-cut inspect <file.mp4> [--probes N] [--expected seconds] [--expect-size 1920x1080] \
  [--lufs -14] [--lufs-tolerance 1] [--max-true-peak -1] [--strict] [--json]
open-cut build   [--json]
open-cut version
```

- `render` writes an MP4 and prints the frame range, duration, audio level and
  scene spans as JSON with `--json`.
- `verify` renders to a file and fails when the delivery facts disagree with the
  film: frame count, duration, clipping, audio presence and scene spans. Use
  `--from`/`--to` to gate a single scene instead of the whole film.
- `preview` writes one PNG, or a zero-padded `frame-0000.png` sequence when given
  an interval and a directory.
- `inspect` reopens the encoded file and reports decoded loudness and true peak.
  With `--lufs`, it also applies an acceptance gate to the delivered AAC track;
  `--strict` turns findings and gate violations into a non-zero exit. These are
  encoded-file measurements, not the renderer's pre-encode PCM statistics.

A film module must default-export a `Film` instance. Exit codes: `0` success,
`1` runtime failure, `2` usage error.

For exports, OpenCut uses the explicit `--compositor` flag or the TypeScript
`compositor` option first, then `OPENCUT_COMPOSITOR`, then `auto`. Use `gpu`
to require GPU rendering, `cpu` to force CPU, or `auto` to prefer GPU and report
any fallback to CPU. Vulkan and Direct3D 12 are backend names; read the actual
choice in the render result's `compositor` field.

## Delivery checks from code

`verifyRender(stats)` takes a render result and returns the same `RenderCheck[]`
the CLI gate prints, so a host can run the checks without the CLI:

```ts
import { verifyRender } from '@wae/open-cut';

const stats = film.render('dist/film.mp4');
const failed = verifyRender(stats).filter((check) => !check.ok);
```

## Platform support

Native prebuilt addons are published for Windows x64, Linux x64/arm64 and
macOS x64/arm64. MP4 encoding and media import run through Windows Media
Foundation, so the full render path needs Windows; the codec-free review tools
(validate, plan, frame lookup, subtitle export and revision) run on every
published host. The TypeScript DSL and the film scripts are platform
independent.

## License

Apache-2.0.
