/** Track and group names share one selection space. Mute wins over solo. */
export interface AudioSelection {
    /** Bypass the console. Use this for linear, summable source stems. */
    dry?: boolean;
    solo?: readonly string[];
    mute?: readonly string[];
}

/** Stateful auditions use the project mix console. Use renderAudio for dry stems. */
export type AudioAuditionSelection = Omit<AudioSelection, 'dry'> & { dry?: false };

export interface AudioAuditionRange {
    /** Inclusive project frame. */
    startFrame: number;
    /** Exclusive project frame. */
    endFrame: number;
    /** Cancel if this file exists before or during rendering. */
    cancelFile?: string;
}

export interface AudioAuditionRead {
    preview: AudioPreview;
    /** Inclusive sample frame on the project clock at which mixing started. */
    processedStart: number;
    /** Exclusive sample frame at which mixing stopped. */
    processedEnd: number;
    /** Largest mixer block in sample frames for this read. */
    maxBlockFrames: number;
}

export interface AudioAuditionSeekOptions {
    /** Checkpoint spacing in audio sample frames, not project frames. */
    strideFrames: number;
    /** Cancel preparation from another thread or process via this file. */
    cancelFile?: string;
}

export interface AudioAuditionSeekReport {
    /** Retained DSP states, excluding the implicit state at zero. */
    checkpoints: number;
    /** Sample frames mixed while preparing the index. Excludes source work. */
    processedFrames: number;
    /** Maximum additional history mixed before a read's start. */
    maxHistoryFrames: number;
}

export interface AudioAuditionSession {
    readonly sampleRate: number;
    /** Synchronously prepare checkpoints. Cancellation preserves the previous index. */
    prepareSeekIndex(options: AudioAuditionSeekOptions): AudioAuditionSeekReport;
    /** Write a stereo float WAV before mastering. Throws after close. */
    read(outPath: string, range: AudioAuditionRange): AudioAuditionRead;
    /** Release the session and cached assets. Safe to call more than once. */
    close(): void;
}

export interface MonitorTrack {
    track: string;
    group: string | null;
    placements: number;
}

/** Stereo sample peaks, measured on the exported interval after processing. */
export interface AudioPreview {
    samples: number;
    sampleRate: number;
    startFrame: number;
    endFrame: number;
    peaks: number[];
    /** Offset in samples per channel, relative to the excerpt. Null for silence. */
    peakSample: number | null;
}
