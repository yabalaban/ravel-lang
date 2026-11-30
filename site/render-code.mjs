// Input and output are JSON arrays, so snippet text is never interpreted as code.
import {readFileSync} from 'node:fs';
import {highlight} from './highlight.mjs';

const snippets = JSON.parse(readFileSync(0, 'utf8'));
process.stdout.write(JSON.stringify(snippets.map(([language, source]) => highlight(source, language))));
