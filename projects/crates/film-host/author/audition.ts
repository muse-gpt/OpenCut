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

export interface AudioAuditionSession {
    readonly sampleRate: number;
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
