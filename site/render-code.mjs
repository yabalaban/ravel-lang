// Input and output are JSON arrays, so snippet text is never interpreted as code.
import {readFileSync} from 'node:fs';
import {highlight, highlightVocabulary} from './highlight.mjs';
import {fragmentTargets, libraryCompletions} from '../ide/completion.mjs';
import {readLibrary} from '../scripts/stdlib.mjs';
const library = libraryCompletions(await readLibrary());
const vocabulary = highlightVocabulary(library, fragmentTargets(library));

const snippets = JSON.parse(readFileSync(0, 'utf8'));
process.stdout.write(JSON.stringify(snippets.map(([language, source]) => highlight(source, language, vocabulary))));
