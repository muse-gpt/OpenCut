# OpenCut

**Code-first 视频编辑器** — 一段视频就是一个 TypeScript 数据结构，渲染是一个 compile step。不用 Adobe Premiere，不用 FFmpeg shell。

## ✂️ 核心能力

- **DSL 作者面** — `Film` / `Scene` / `text` / `code` / `counter` / `shape` / `image` / `video` / `chart` / `callout` / `path` / `layer` / `instance`，秒级编写
- **时间化动画** — `x/y/scale/rotate/blur/opacity/progress` 轨道、`follow` 路径、负关键帧与显式可见窗口，运动评估在 `media.motion` 核心里
- **镜头与转场** — 项目相机与场景相机组合，支持 `crossfade`、`iris-wipe`、`slices-wipe`、`flash` 的真实重叠
- **后期与文字** — 有序效果链、梯度映射、曝光/对比/饱和/色温、字距与字符区间样式
- **交付复检** — 重新解码成片测量 integrated loudness 和 oversampled true peak，可对最终文件设置 LUFS/TP 门禁
- **程序合成声音** — effect 八家族（whoosh/impact/riser/tick/glitch/sub/ambience/sparkle），17 种乐器（9 鼓 8 音），8 种鼓 groove，歌声合成（5 元音 × onset class）
- **设计令牌** — 声明 `$role` 语义颜色，project/scene override + locked 防覆盖
- **素材预检** — 缺失/不可解码素材 preflight 拒绝，不会悄悄产出半成品
- **确定性输出** — 同 spec + seed = byte-identical MP4

## 🚀 快速上手

CLI:

```bash
open-cut render films/demo.ts -o dist/demo.mp4
open-cut preview films/demo.ts --frame 90 -o frame.png
open-cut build                          # 看 native 版本和 source revision
```

库调用:

```ts
import { Film, colorToken, text, image } from '@wae/open-cut';

const film = new Film({ width: 1280, height: 720 })
    .design({ colors: [{ role: 'ink', value: '#e9f0fb' }] })
    .scene({
        duration: 3,
        items: [text({ at: 0, dur: 3, content: 'Hello', color: colorToken('ink') })],
    });
```

参考示例：`films/demo.ts`、`films/design-tokens.ts`、`films/voice-sfx.ts`、`films/groove.ts`。

## 🏗️ 作者面管线

```mermaid
flowchart TD
    A[TypeScript DSL] --> B[media.scene IR]
    B --> C[media.motion 时间评估]
    B --> D[media.codec 素材预检]
    D --> E[media.raster + media.text 渲染]
    C --> E
    B --> F[media.audio + media.synthesis + media.voice 声音合成]
    E --> G[media.codec H.264/AAC 编码]
    F --> G
    G --> H[MP4 输出]
```

场景 IR、motion、raster、text、audio synthesis、codec 全在共享中立 `media.*` tree。本仓库只保留作者面和 N-API binding，**不**有第二个 renderer。

## 🖥️ 平台说明

全平台原生包（Windows x64 / Linux x64 / Linux arm64 / macOS x64 / macOS arm64）。**MP4 编码走 Windows Media Foundation**，完整渲染链需要 Windows。Media Foundation 在所有主流 Windows 版本都有，N/KN 版需要 Media Feature Pack。

## ❌ 边界与暂不支持

- 任意视频轨与独立时间范围的多轨 NLE；当前是场景列表、场景内按顺序绘制 items，以及相邻两镜头重叠转场
- 通用遮罩、抠像与任意 CSS/HTML 富文本；当前提供矩形/文字 clip、圆角和字符区间样式
- 语音旁白合成（歌声合成与远端 readaloud 适配在其他产品面，旁白在 OpenCut 中是可替换 WAV/音频素材槽）
- 任意对象属性曲线；当前支持上述 transform、opacity 与内容 progress
- WASM / 浏览器执行
- 内建 BGM 仅有 `mood: 'pad'`；其他 mood 在渲染准备阶段显式拒绝。`patterns.bars` 的 `1..=32` 是单段节奏型的小节数，不是影片长度上限
