import test from 'node:test';
import assert from 'node:assert/strict';

import { capabilities } from '../dist/index.js';

test('capabilities report honest build, codec, GPU and GUI facts', () => {
    const caps = capabilities();
    assert.match(caps.version, /^\d+\.\d+\.\d+/, 'the native version is reported');
    assert.ok(['windows', 'linux', 'macos'].includes(caps.platform), `unexpected platform ${caps.platform}`);
    assert.ok(caps.arch.length > 0, 'the architecture is reported');
    assert.ok(['debug', 'release'].includes(caps.profile), caps.profile);
    assert.equal(caps.codec.portableEncode, true, 'the portable muxer is always present');
    for (const key of ['imageDecode', 'videoDecode', 'audioDecode', 'h264Encode', 'aacEncode'] as const) {
        assert.equal(typeof caps.codec[key], 'boolean', `${key} must be a boolean`);
    }
    assert.ok(['available', 'unavailable', 'disabled'].includes(caps.gpu.status), caps.gpu.status);
    assert.ok(['gpu', 'cpu'].includes(caps.gpu.preferred), caps.gpu.preferred);
    assert.equal(typeof caps.gui, 'boolean');
    assert.equal(caps.gui, process.platform === 'win32', 'the WebView workbench ships with the Windows host');
    assert.equal(caps.fonts, 'system');
    assert.equal(caps.features.production, true);
    assert.equal(caps.features.subtitles, true);
    assert.equal(typeof caps.features.archive, 'boolean');
});
