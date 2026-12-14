import type { AudioRoute, Project } from './types.js';

/** Track and group names share one selection space. Mute wins over solo. */
export interface AudioSelection {
    /** Bypass the console. Use this for linear, summable source stems. */
    dry?: boolean;
    solo?: readonly string[];
    mute?: readonly string[];
}

/** Only edit a fresh compilation. A solo must never change the saved score. */
export function audition(project: Project, selection: AudioSelection): Project {
    const { solo = [], mute = [] } = selection;
    const seen = new Set<string>();
    const tracks = new Map<string, string | undefined>();
    const groups = new Set<string>();
    const active = new Set<string>();
    function audible(route: AudioRoute, family: string): boolean {
        const { track = family, group } = route;
        if (!track.trim() || (group !== undefined && !group.trim())) throw new Error('Empty audio track or group');
        if (tracks.has(track) && tracks.get(track) !== group) throw new Error(`Conflicting groups for audio track ${track}`);
        tracks.set(track, group);
        seen.add(track);
        if (group !== undefined) {
            groups.add(group);
            seen.add(group);
        }
        const matches = (name: string) => name === track || name === group;
        const include = (!solo.length || solo.some(matches)) && !mute.some(matches);
        if (include) active.add(track);
        return include;
    }
    const audio = project.audio;
    if (audio) {
        project.audio = {
            bgm: audio.bgm && audible(audio.bgm, 'bgm') ? audio.bgm : null,
            narration: audio.narration && audible(audio.narration, 'narration') ? audio.narration : null,
            sfx: audio.sfx?.filter(s => audible(s, 'sfx')),
            clips: audio.clips?.filter(s => audible(s, 'clips')),
            notes: audio.notes?.filter(s => audible(s, 'notes')),
            voice: audio.voice?.filter(s => audible(s, 'voice')),
            patterns: audio.patterns?.filter(s => audible(s, 'patterns')),
        };
    }
    for (const scene of project.scenes) {
        for (const item of scene.items ?? []) {
            if (item.kind === 'video' && item.audio && !audible(item.audio, 'video')) {
                delete item.audio;
                project.audio ??= {};
            }
        }
    }
    for (const group of groups) if (tracks.has(group)) throw new Error(`Ambiguous audio track and group: ${group}`);
    for (const name of [...solo, ...mute]) if (!seen.has(name)) throw new Error(`Unknown audio track or group: ${name}`);
    if (audio?.mix && project.audio && !selection.dry) {
        // Prove routing before filtering. An intentionally muted key releases
        // its target, while an unknown key is always an authoring error.
        const ids = new Set<string>();
        for (const s of audio.mix.tracks) {
            if (!tracks.has(s.track) || ids.has(s.track)) throw new Error(`Invalid or duplicate mix track: ${s.track}`);
            if (s.duck && (!tracks.has(s.duck[0]) || s.duck[0] === s.track)) throw new Error(`Invalid sidechain: ${s.duck[0]}`);
            ids.add(s.track);
        }
        project.audio.mix = {
            ...audio.mix,
            tracks: audio.mix.tracks.filter(s => active.has(s.track)).map(s =>
                s.duck && !active.has(s.duck[0]) ? { ...s, duck: undefined } : s),
        };
    }
    return project;
}
