/**
 * Native binding loader for `@wae/open-cut`.
 *
 * The N-API module is the only implementation path: CLI and authoring
 * surface both call these functions. Platform packages are optional
 * dependencies; a missing binary produces an actionable error instead of a
 * silent fallback.
 */
import { createRequire } from 'node:module';
import os from 'node:os';
import type { FilmBinding } from './film/native.js';

const require = createRequire(import.meta.url);
export const compositorVariable = 'OPENCUT_COMPOSITOR';

/** GPU compositor facts from the native probe (ADR 0005). */
export interface GpuStatus {
    status: 'available' | 'unavailable' | 'disabled';
    preferred: 'gpu' | 'cpu';
    adapterName: string | null;
    backend: string | null;
    deviceType: string | null;
    message: string;
}

export interface BuildInfo {
    version: string;
    sourceRev: string;
    dirty: boolean;
    /** Revision of the `media` package Cargo actually compiled. */
    mediaRev: string;
    /** Git source or local path overlay used for that package. */
    mediaSource: string;
    profile: string;
}

/** What the GUI host shows on mount. Owned by the Node side, opaque to native. */
export interface GuiOpenOptions {
    /** Staged VMZ static directory mapped to `https://app.local/`. */
    contentDir: string;
    /** Project-local cache root for interval previews. */
    cacheDir?: string;
    /** Window title. */
    title?: string;
    /** Compiled project JSON used for preview renders. */
    project: string;
    /** Session snapshot JSON the page reads on mount. */
    session: string;
}

export interface NativeBinding extends FilmBinding {
    version(): string;
    build(): BuildInfo;
    gpuStatus(): GpuStatus;
    /** WGSL bundles for the GPU compositor operators, as a JSON string. */
    gpuShaderBundles(): string;
    openGui(options: GuiOpenOptions): { opened: boolean; reason?: string; title?: string };
    pumpEvents(): boolean;
    closeGui(): void;
    isGuiOpen(): boolean;
}

const PLATFORM_KEY = `${process.platform}-${process.arch}`;
const PLATFORM_PACKAGE = `@wae/open-cut-${PLATFORM_KEY}`;

/**
 * Specifiers to try: optional env override, then the platform package. The
 * platform package is resolved by the module loader, never guessed from the
 * checkout layout, so pnpm/npm hoisting stays free to change.
 */
export function nativeCandidates(): string[] {
    const override = process.env.OPEN_CUT_NATIVE;
    const packages = [PLATFORM_PACKAGE];
    return override ? [override, ...packages] : packages;
}

function load(): NativeBinding {
    const errors: string[] = [];
    for (const candidate of nativeCandidates()) {
        try {
            return require(candidate) as NativeBinding;
        }
        catch (error) {
            errors.push(`${candidate}: ${error instanceof Error ? error.message : String(error)}`);
        }
    }
    throw new Error(
        `OpenCut native binding is not available for ${os.platform()}-${os.arch()}.\n` +
            `Set OPEN_CUT_NATIVE to a built .node file, or install ${PLATFORM_PACKAGE}.\n` +
            `Tried:\n${errors.map((line) => `  - ${line}`).join('\n')}`,
    );
}

export const native = load();
