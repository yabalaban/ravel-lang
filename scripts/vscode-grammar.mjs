// Materialize TextMate's static regexes from the exports bundled in the same VSIX.
import {readFile, writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {fragmentTargets, libraryCompletions} from '../ide/completion.mjs';
import {highlightVocabulary} from '../site/highlight.mjs';
import {readLibrary} from './stdlib.mjs';

export async function vscodeGrammar(library) {
    const template = JSON.parse(await readFile(new URL('../editors/vscode/ravel.tmLanguage.json', import.meta.url), 'utf8'));
    const items = libraryCompletions(library);
    const forms = items.filter(i => ['syntax','receiverSyntax'].includes(i.kind));
    const alternation = names => [...new Set(names)].sort().join('|') || '(?!)';
    const starters = forms.filter(f => f.starters.length).map(f => ({
        begin: `\\b(${f.name})([ \\t]*\\{)`,
        beginCaptures:{1:{name:'support.function.ravel'}},
        end: `\\b(${alternation(f.starters)})\\b|(?=\\S)`,
        endCaptures:{1:{name:'keyword.other.clause.ravel'}},
    }));
    const vocabulary = highlightVocabulary(items, fragmentTargets(items));
    const substitutions = {
        '$PATTERN_FORMS': alternation([...vocabulary.patternForms]),
        '$SUBJECT_FORMS': alternation([...vocabulary.subjectForms]),
        '$RECEIVER_FORMS': alternation(forms.filter(f => f.kind === 'receiverSyntax').map(f => f.name)),
        '$FORMS': alternation(forms.map(f => f.name)),
        '$FUNCTIONS': alternation(items.filter(i => i.kind === 'function' && i.name !== '|>').map(i => i.name)),
    };
    template.patterns = template.patterns.flatMap(rule => rule.include === '$STARTERS' ? starters : [rule]);
    return JSON.parse(JSON.stringify(template, (_, value) =>
        typeof value === 'string' ? value.replace(/\$(?:FORMS|FUNCTIONS|PATTERN_FORMS|SUBJECT_FORMS|RECEIVER_FORMS)/g, key => substitutions[key]) : value));
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    await writeFile(process.argv[2], JSON.stringify(await vscodeGrammar(await readLibrary()), null, 2) + '\n');
}
