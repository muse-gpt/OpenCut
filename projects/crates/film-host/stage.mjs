// Ship the author sources beside the binding. Both use the same Cargo revision.
// The product supplies ../native.js (its platform loader and compositor policy).
import { copyFileSync, mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const source = fileURLToPath(new URL('./author/', import.meta.url));
const output = 'src/film';
mkdirSync(output, { recursive: true });
for (const file of readdirSync(source)) {
    if (file.endsWith('.ts')) copyFileSync(join(source, file), join(output, file));
}
