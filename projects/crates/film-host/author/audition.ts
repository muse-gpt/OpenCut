/** Track and group names share one selection space. Mute wins over solo. */
export interface AudioSelection {
    /** Bypass the console. Use this for linear, summable source stems. */
    dry?: boolean;
    solo?: readonly string[];
    mute?: readonly string[];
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
