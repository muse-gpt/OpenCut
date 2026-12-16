/**
 * Scene IR types mirrored from the Rust core (`crates/core/src/scene.rs`).
 * The Rust field names are the source of truth; these shapes must follow.
 */

export type Align = 'left' | 'center' | 'right';
export type Ease =
    | 'linear'
    | 'in-out-cubic'
    | 'out-cubic'
    | 'out-quint'
    | 'in-out-sine'
    | 'out-expo'
    | 'in-expo'
    | 'in-out-quart'
    | 'out-back';
export type ShapeKind = 'rect' | 'circle' | 'ring' | 'line';
/** How imported media is mapped into its layout box. */
export type Fit = 'contain' | 'cover' | 'stretch';

export type Background =
    | { kind: 'solid'; color: string }
    | { kind: 'v-gradient'; colors: string[] }
    | { kind: 'radial'; center: string; edge: string }
    | { kind: 'starfield'; base: string[]; stars?: number; tint?: string; drift?: number; twinkle?: number };

export interface CodeTheme {
    panel?: string | null;
    plain?: string;
    keyword?: string;
    string?: string;
    comment?: string;
    number?: string;
    function?: string;
}

/** One key of a property track, positioned by local frame. */
export interface Keyframe<T> {
    at: number;
    value: T;
    ease?: Ease;
    /** Custom cubic-bezier `[x1, y1, x2, y2]` that replaces `ease` for this
     *  key; x control points must be within 0..=1, y may overshoot. */
    curve?: [number, number, number, number];
}

/** One property over time. */
export interface Track<T> {
    keys: Keyframe<T>[];
    /** Hold the end values outside the keyed range (default true). */
    clamp?: boolean;
}

/** A path a node travels along; `progress` times the travel. */
export interface Follow {
    points: Array<[number, number]>;
    smooth?: boolean;
    closed?: boolean;
}

/**
 * Motion declared on a node. Tracks are evaluated in the node's local frames,
 * so they share the clock of the item's own `at`/`dur`.
 */
export interface Animated {
    x?: Track<number>;
    y?: Track<number>;
    opacity?: Track<number>;
    progress?: Track<number>;
    /** Distance along `follow`, independent of content progress. */
    travel?: Track<number>;
    scale?: Track<number>;
    rotate?: Track<number>;
    blur?: Track<number>;
    /** Animated crop left/top edges in normalized source coordinates. */
    cropX?: Track<number>;
    cropY?: Track<number>;
    follow?: Follow;
}

/** Fields every node carries on top of its item kind. */
export interface NodeFields {
    /** Stable identity a revision, lock or note can point at. */
    id?: string;
    /** Motion evaluated in this node's local frames. */
    anim?: Animated;
}

export type Item = NodeFields & ItemBody;

export type ItemBody =
    | {
          kind: 'text';
          at: number;
          dur: number;
          content: string;
          sub?: string | null;
          size: number;
          bold?: boolean;
          color: string;
          subColor?: string | null;
          subSize?: number | null;
          x: number;
          y: number;
          align?: Align;
          fadeIn?: number;
          fadeOut?: number;
          driftY?: number;
          maxWidth?: number | null;
          lineHeight?: number | null;
          typing?: number | null;
          glow?: string | null;
          /** Extra letter spacing in design pixels. */
          tracking?: number;
          /** Styled character ranges; indices count Unicode scalar values. */
          spans?: TextSpan[];
          /** Timed character ranges for progressive lyric highlighting. */
          karaoke?: { color: string; segments: Array<{ start: number; end: number; atFrame: number }> };
      }
    | {
          kind: 'code';
          at: number;
          dur: number;
          lines: string[];
          x: number;
          y: number;
          size: number;
          theme?: Partial<CodeTheme>;
          fadeIn?: number;
          fadeOut?: number;
          typing?: number | null;
          lineHeight?: number | null;
      }
    | {
          kind: 'counter';
          at: number;
          dur: number;
          from: number;
          to: number;
          x: number;
          y: number;
          size: number;
          color: string;
          prefix?: string | null;
          suffix?: string | null;
          decimals?: number;
          ease?: Ease;
          /** Duration of the count-up in frames. */
          countDur?: number;
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'card';
          at: number;
          dur: number;
          x: number;
          y: number;
          w: number;
          h: number;
          title: string;
          body?: string | null;
          accent?: string | null;
          panel?: string | null;
          fadeIn?: number;
          fadeOut?: number;
          driftY?: number;
      }
    | {
          kind: 'shape';
          at: number;
          dur: number;
          shape: ShapeKind;
          x: number;
          y: number;
          w: number;
          h: number;
          color: string;
          radius?: number;
          stroke?: number | null;
          opacity?: number;
          blend?: 'normal' | 'add';
          /** Surface material shaded by the project key light. */
          material?: { roughness?: number; metallic?: number; emissive?: number; grain?: number; scale?: number };
          fadeIn?: number;
          fadeOut?: number;
      }
    | { kind: 'footnote'; at: number; dur: number; text: string; size?: number; x: number; y: number; align?: Align; color?: string; fadeIn?: number; fadeOut?: number }
    | {
          kind: 'image';
          at: number;
          dur: number;
          src: string;
          x: number;
          y: number;
          w: number;
          h: number;
          fit?: Fit;
          opacity?: number;
          radius?: number;
          fadeIn?: number;
          fadeOut?: number;
          /** Required sources must decode; `false` marks a documented empty slot. */
          required?: boolean;
          /** Normalized source rectangle applied before `fit`. */
          crop?: { x: number; y: number; w: number; h: number };
      }
    | {
          kind: 'video';
          at: number;
          dur: number;
          src: string;
          /** Source playback offset in seconds. */
          srcIn?: number;
          /** Playback multiplier; omitted or `1` is original speed. */
          speed?: number;
          x: number;
          y: number;
          w: number;
          h: number;
          fit?: Fit;
          opacity?: number;
          radius?: number;
          fadeIn?: number;
          fadeOut?: number;
          required?: boolean;
          /** Embedded-audio contract; omitted keeps legacy silent video. */
          audio?: AudioRoute & { volume?: number; fadeIn?: number; fadeOut?: number };
          /** Normalized source rectangle applied before `fit`. */
          crop?: { x: number; y: number; w: number; h: number };
      }
    | { kind: 'progress'; at: number; dur: number; track?: string | null; fill?: string | null; y?: number | null }
    | {
          kind: 'chart';
          at: number;
          dur: number;
          /** Plot box center. */
          x: number;
          y: number;
          w: number;
          h: number;
          fadeIn?: number;
          fadeOut?: number;
          /** Value range mapped onto the box height. */
          domain?: [number, number];
          bars?: BarSeries[];
          lines?: LineSeries[];
          axis?: string | null;
          grid?: string | null;
          yTicks?: YTick[];
          xLabels?: string[];
          labelSize?: number;
          /** Paint each bar's value above it. */
          valueLabels?: boolean;
          /** Fixed decimals for value labels; omit to trim trailing zeros. */
          valueDecimals?: number;
          /** Reveal fraction along the category axis, 0..=1. */
          progress?: number;
      }
    | {
          kind: 'callout';
          at: number;
          dur: number;
          /** Anchor point the leader starts from, normalized. */
          ax: number;
          ay: number;
          /** Label box center, normalized. */
          x: number;
          y: number;
          text: string;
          note?: string | null;
          size?: number;
          /** Leader, dot and default text color. */
          color?: string | null;
          /** Label text color; defaults to `color`, then a neutral ink. */
          textColor?: string | null;
          /** Label background panel; omit to paint bare text. */
          panel?: string | null;
          /** `true` bends the leader with an elbow, `false` draws it straight. */
          elbow?: boolean;
          progress?: number;
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'path';
          at: number;
          dur: number;
          points: Array<[number, number]>;
          smooth?: boolean;
          closed?: boolean;
          fill?: string | null;
          color: string;
          stroke?: number | null;
          progress?: number;
          rotate?: number;
          scale?: number;
          blend?: 'normal' | 'add';
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'morph';
          at: number;
          dur: number;
          /** Starting outline in normalized frame coordinates. */
          from: Array<[number, number]>;
          /** Target outline; its point count may differ from `from`. */
          to: Array<[number, number]>;
          smooth?: boolean;
          closed?: boolean;
          fill?: string | null;
          color: string;
          stroke?: number | null;
          /** Morph amount 0..1; animate it to move between the outlines. */
          progress?: number;
          rotate?: number;
          scale?: number;
          blend?: 'normal' | 'add';
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'layer';
          at: number;
          dur: number;
          /** Zoom range in which this group is visible. */
          zoomFrom: number;
          zoomTo: number;
          /** Zoom width of the cross-fade outside the window. */
          edge?: number;
          items: Item[];
      }
    | {
          kind: 'matte';
          at: number;
          dur: number;
          /** Content painted into the isolated group. */
          items: Item[];
          /** Local alpha matte, painted separately in the same time and space. */
          matte: Item;
          /** Keep what the matte excludes instead of what it covers. */
          inverted?: boolean;
      }
    | {
          kind: 'glow';
          at: number;
          dur: number;
          x: number;
          y: number;
          /** Radius as a fraction of the frame width. */
          radius: number;
          color?: string;
          intensity?: number;
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'bands';
          at: number;
          dur: number;
          /** Number of drifting diagonal bands. */
          count?: number;
          /** Band tilt in degrees. */
          angle?: number;
          /** Vertical drift in pixels per second. */
          speed?: number;
          color: string;
          /** Peak opacity of each band. */
          alpha?: number;
          /** Band width in design pixels. */
          thickness?: number;
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'grain';
          at: number;
          dur: number;
          /** Noise amplitude, `0.0..=1.0`. */
          strength?: number;
          /** Noise points per frame. */
          density?: number;
          fadeIn?: number;
          fadeOut?: number;
      }
    | {
          kind: 'instance';
          at: number;
          dur: number;
          /** Id of a `components` entry. */
          component: string;
          /** Absolute project frame at which the component content starts. */
          projectOrigin?: number;
          x: number;
          y: number;
          w: number;
          h: number;
          fit?: Fit;
          opacity?: number;
          fadeIn?: number;
          fadeOut?: number;
          required?: boolean;
          /** Per-placement changes to nodes of the referenced component. */
          overrides?: InstanceOverride[];
      };

/** One bar series of a chart item. */
export interface BarSeries {
    /** Values in category order; negative values grow below the baseline. */
    values: number[];
    color: string;
}

/** One polyline series of a chart item. */
export interface LineSeries {
    /** Values in category order. */
    points: number[];
    color: string;
    stroke?: number;
}

/** One labeled tick on a chart's value axis. */
export interface YTick {
    value: number;
    label: string;
}

/** A reusable element that instances place by id. */
export interface Component {
    id: string;
    items: Item[];
}

/** One change an instance makes to a node of its component. */
export interface InstanceOverride {
    /** Node id declared by the component. */
    node: string;
    /** Replacement text for a `text` node. */
    content?: string;
    /** Primary colour of this node in this placement only; design roles are
     *  already resolved, so pass a concrete colour. */
    color?: string;
    /** Hide the node in this placement only. */
    hidden?: boolean;
}

export interface TextSpan {
    start: number;
    end: number;
    color?: string;
    bold?: boolean;
}

/** Stable authoring identity. Unlabelled sources use their family name. */
export interface AudioRoute {
    track?: string;
    group?: string;
}

export interface BgmSpec extends AudioRoute {
    volume?: number;
    mood?: 'pad';
}

export interface NarrationSpec extends AudioRoute {
    wav: string;
    delayFrames?: number;
    volume?: number;
}

/** Synthesized effects and Foley from the shared sound core. */
export type SfxFamily = 'whoosh' | 'impact' | 'riser' | 'tick' | 'glitch' | 'sub' | 'ambience' | 'sparkle'
    | 'wing' | 'flock' | 'valley-wind' | 'stylus';

/** Contact surface shading a Foley hit, from the shared capability table.
 *  Only `impact` and `tick` accept a material; the core rejects others. */
export type SfxMaterial = 'neutral' | 'wood' | 'metal' | 'glass' | 'stone' | 'cloth' | 'water' | 'paper';

/**
 * One synthesized effect placed at `at` frames. Name either `kind` (a family)
 * or `preset` (a catalogue name) — never both — and any optional parameter
 * overrides the resolved base spec.
 */
export interface SfxSpec extends AudioRoute {
    /** Listener-space trajectory. Starts at zero seconds, overrides pan,
     *  interpolates between positions, then holds. Distance is in metres. */
    path?: Array<{ at: number; pan: number; distance: number }>;
    /** Stylus-only gains (0–1). Omitted components are at unity. */
    layers?: { contact?: number; rebound?: number; surface?: number };
    /** Room the source stands in. Omitted keeps the legacy direct-plus-fixed
     *  reflection waveform; declared, early reflections follow the geometry. */
    room?: { size?: number; damp?: number };
    /** Contact surface of a Foley hit. Only `impact` and `tick` accept it. */
    material?: SfxMaterial;
    /** Performed start in seconds. May precede the first frame. */
    onset?: number;
    at: number;
    volume?: number;
    kind?: SfxFamily;
    preset?: string;
    duration?: number;
    pitch?: number;
    brightness?: number;
    intensity?: number;
    pan?: number;
    seed?: number;
}

/** The five contracted vowels of the singing voice. */
export type Vowel = 'a' | 'e' | 'i' | 'o' | 'u';

/** Syllable-onset consonant classes (fricative, plosive, nasal, glide). */
export type Onset = 's' | 't' | 'n' | 'r' | 'w' | 'y' | 'f';

/** Nasal coda classes closing a syllable. */
export type Coda = 'n' | 'm' | 'ng';

export interface Syllable {
    onset?: Onset;
    vowel: Vowel;
    /** Nasal coda; omitted ends the syllable on the open vowel. */
    coda?: Coda;
    /** Fundamental frequency in Hz, 40..1200. */
    pitch: number;
    /** Duration in beats at the song tempo, 0.05..8. */
    beats: number;
}

/** The `media.voice` song contract, unchanged by the film IR. */
export interface VoiceSpec {
    syllables: Syllable[];
    /** Tempo in beats per minute, 20..400. */
    tempoBpm?: number;
    vibrato?: { rateHz: number; depth: number; delayS: number };
    breath?: number;
    volume?: number;
    seed?: number;
}

/** One synthesized song placed at `at` frames. */
export interface VoicePlacementSpec extends AudioRoute {
    at: number;
    volume?: number;
    song: VoiceSpec;
}

/** Every playable instrument of the shared synthesis core. */
export type InstrumentName =
    | 'kick'
    | 'snare'
    | 'clap'
    | 'hat-closed'
    | 'hat-open'
    | 'tom'
    | 'rim'
    | 'shaker'
    | 'crash'
    | 'bass'
    | 'pluck'
    | 'pad'
    | 'lead'
    | 'bell'
    | 'marimba'
    | 'keys'
    | 'strings'
    | 'bowed-section'
    | 'bronze-bell'
    | 'membrane-kick'
    | 'glide-bass'
    | 'finger-pluck'
    | 'brass-section'
    | 'reed-pipe'
    | 'fm-bell';

/** One instrument hit placed at `at` frames (`note` is a MIDI number). */
export interface NoteSpec extends AudioRoute {
    /** A single bowed-section or glide-bass stroke. Times are seconds from
     *  onset. Pitch (MIDI) and pressure (0–1, default 1) interpolate linearly,
     *  then hold. A target at zero overrides the initial pitch and pressure. */
    expression?: Array<{ at: number; note: number; pressure?: number }>;
    /** Performed start in seconds. Omit for the original frame clock. */
    onset?: number;
    at: number;
    instrument: InstrumentName;
    note?: number;
    duration?: number;
    velocity?: number;
    tone?: number;
    decay?: number;
    pan?: number;
    seed?: number;
}

/** One custom groove track: step velocities, 0 is a rest. */
export interface PatternTrackSpec {
    instrument: InstrumentName;
    note?: number;
    steps: number[];
    tone?: number;
    decay?: number;
    pan?: number;
}

/** How a phrase note starts inside a phrase. The first note must retrigger. */
export type Articulation = 'retrigger' | 'legato' | 'bow-change';

/** One note of a phrase; times are seconds from the phrase start. */
export interface PhraseNote {
    at: number;
    /** Sounding length in seconds; the release tail is added on top. */
    duration: number;
    /** MIDI note number. */
    note: number;
    /** Strike gain 0–1, also drives brightness. */
    velocity?: number;
    articulation?: Articulation;
    /** Glide-in seconds, applied by the legato classes only. */
    glide?: number;
}

/** One performed phrase placed on the bed (`at` in frames). */
export interface PhraseSpec extends AudioRoute {
    at: number;
    instrument: InstrumentName;
    /** Deterministic noise seed, default 1. */
    seed?: number;
    notes: PhraseNote[];
    /** Track gain on top of each note's velocity. */
    volume?: number;
}

/**
 * One drum groove: a shipped preset or custom tracks, never neither. The
 * union is what turns "forgot to say which groove" into a compile error
 * instead of a render-time rejection.
 */
export type PatternSpec = AudioRoute & {
    at: number;
    bpm?: number;
    bars?: number;
    volume?: number;
} & ({ preset: string; tracks?: never } | { tracks: PatternTrackSpec[]; preset?: never });

/** Note input in the authoring surface (`at` in seconds). */
export type NoteInput = NoteSpec;
/** Groove input in the authoring surface (`at` in seconds). */
export type PatternInput = PatternSpec;
/** Effect input in the authoring surface (`at` in seconds). */
export type SfxInput = SfxSpec;
/** Voice input in the authoring surface (`at` in seconds). */
export type VoiceInput = VoicePlacementSpec;
/** Phrase input in the authoring surface (placement `at` in seconds). */
export type PhraseInput = PhraseSpec;

export interface AudioClipSpec extends AudioRoute {
    src: string;
    at: number;
    dur?: number | null;
    offsetFrames?: number;
    volume?: number;
    /** Fade-in duration in frames. */
    fadeIn?: number;
    /** Fade-out duration in frames. */
    fadeOut?: number;
    /** Imported audio must decode unless the author declares it optional. */
    required?: boolean;
}

export interface AudioSpec {
    /** One shared room. Duck uses a dry detector track and a maximum reduction in dB. */
    mix?: {
        size: number;
        tail: number;
        tracks: Array<{
            track: string;
            gain?: number;
            /** Stereo balance, from -1 (left) to 1 (right), without crossfeed. */
            pan?: number;
            /** Absolute values keyed by project frame; linearly interpolated. */
            gainPoints?: Array<[frame: number, gain: number]>;
            panPoints?: Array<[frame: number, balance: number]>;
            send?: number;
            /** Send the balanced stem before fader gain and ducking. */
            preFader?: boolean;
            duck?: [key: string, depthDb: number];
            /** Target bus name; defaults to `master`. */
            bus?: string;
            /** Two shelf gains in dB (low shelf 220 Hz, high shelf 4 kHz), within ±24. */
            eq?: [lowShelfDb: number, highShelfDb: number];
            /** Delay compensation in milliseconds, aligning close-mic and parallel paths. */
            delayMs?: number;
        }>;
        /** Intermediate buses, each optionally with its own room return. */
        buses?: Array<{
            name: string;
            /** Parent bus; `master` is the root. */
            parent?: string;
            gain?: number;
            /** This bus's own room send. */
            send?: number;
            size?: number;
            tail?: number;
        }>;
    };
    bgm?: BgmSpec | null;
    narration?: NarrationSpec | null;
    sfx?: SfxSpec[];
    /** Synthesized songs mixed into the bed. */
    voice?: VoicePlacementSpec[];
    /** One-shot instruments mixed into the bed. */
    notes?: NoteSpec[];
    /** Performed phrases mixed into the bed. */
    phrases?: PhraseSpec[];
    /** Drum grooves mixed into the bed. */
    patterns?: PatternSpec[];
    /** Imported audio placed on the timeline. */
    clips?: AudioClipSpec[];
}

export type TransitionKind = 'crossfade' | 'iris-wipe' | 'slices-wipe' | 'flash';

export interface SceneTransition {
    kind: TransitionKind;
    frames: number;
    ease?: Ease;
}

export interface Scene {
    id?: string;
    start: number;
    duration: number;
    transition?: SceneTransition;
    background?: Background;
    items?: Item[];
    camera?: Camera | null;
    /** Scene-level design overrides applied on top of the project card. */
    design?: DesignSpec;
}

/** One semantic color declared once and referenced as `$role`. */
export interface ColorEntry {
    role: string;
    value: string;
    /** A locked project role cannot be overridden by a scene card. */
    locked?: boolean;
}

/** Semantic color card shared by the project and scene layers. */
export interface DesignSpec {
    colors?: ColorEntry[];
}

export interface Camera {
    /** Shot-local keyframe track; when present it replaces the endpoint move. */
    keys?: CameraKey[];
    zoomFrom?: number;
    zoomTo?: number;
    focusFrom?: [number, number];
    focusTo?: [number, number];
    ease?: Ease;
    rotateTo?: number;
}

/** A key on the film-wide camera curve, positioned by frame. */
export interface CameraKey {
    at: number;
    zoom: number;
    focus?: [number, number];
    rotate?: number;
    ease?: Ease;
}

export interface Adjustments {
    exposure: number;
    brightness: number;
    contrast: number;
    saturation: number;
    temperature: number;
    blur: number;
}

export type EffectSpec =
    | { kind: 'blur'; amount: number }
    | { kind: 'bloom'; threshold?: number; intensity?: number }
    | { kind: 'chroma'; amount: number }
    | { kind: 'displace'; amount: number; frequency: number; speed: number }
    | { kind: 'sweep'; angle: number; speed: number; width: number; color: string; strength: number }
    | { kind: 'grain'; strength: number; density: number }
    | {
          kind: 'particles';
          count: number;
          seed: number;
          color: string;
          size: number;
          speed: number;
          drift: number;
          twinkle: number;
      }
    | {
          kind: 'beams';
          count: number;
          seed: number;
          color: string;
          origin?: [number, number];
          strength?: number;
          sway?: number;
      };

export type GradeMap =
    | { kind: 'identity' }
    | { kind: 'stops'; stops: Array<{ at: number; color: string }> }
    | { kind: 'strip'; src: string };

export interface GradeSpec {
    map?: GradeMap;
    mix?: number;
    adjustments?: Partial<Adjustments>;
}

/** Film-level visual controls. An omitted effect is off, not a house default. */
export interface PostSpec {
    /** Corner darkening 0..=1; omit for none. */
    vignette?: number;
    stack?: { effects: EffectSpec[] };
    grade?: GradeSpec;
    scope?: 'world' | 'output';
}

/** Explicit font files, one per face. */
export interface FontsSpec {
    regular: string;
    bold: string;
    mono: string;
}

export interface Project {
    width: number;
    height: number;
    fps: number;
    /** Exact rational frames per second `[numerator, denominator]` (NTSC: `[30000, 1001]`). */
    rationalFps?: [number, number];
    /** Whole-film compositing color space. */
    compositing?: 'stored' | 'linear-srgb';
    /** Project-level key light for material shading. */
    light?: { azimuth?: number; elevation: number; intensity?: number } | null;
    durationFrames: number;
    scenes: Scene[];
    /** Reusable element definitions referenced by `instance` items. */
    components?: Component[];
    audio?: AudioSpec | null;
    /** One continuous camera move for the whole film. */
    camera?: CameraKey[];
    post?: PostSpec;
    fonts?: FontsSpec | null;
    /** Semantic color card; color fields may reference `$role`. */
    design?: DesignSpec;
    /** Extra raster resolution rendered before downsampling, `1..=2`. */
    supersample?: number;
}
