/**
 * `@wae/open-cut` — code-first video editing.
 *
 * The public authoring surface is the DSL; the native binding is re-exported
 * for hosts that want the raw IR path.
 */
export * from './film/index.js';
export { native, inspectNative } from './native.js';
export type { BindingReport } from './film/contract.js';
export type { BuildInfo, GuiOpenOptions } from './native.js';

import { native } from './native.js';
import type { BuildInfo } from './native.js';

/** Native library version reported by the Rust core binding. */
export function nativeVersion(): string {
    return native.version();
}

/** Source revision and profile this native binary was built from. */
export function nativeBuild(): BuildInfo {
    return native.build();
}
