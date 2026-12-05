import {tokens} from '../ide/tokens.mjs';
// Used by the live editors and the static documentation build.
const keywords = new Set(
    'import from export local type concept let var fn extension readonly part return if else while for case in break continue yield collect syntax expect and or not div mod where count any all default'.split(' ')
);
const patternTerms = new Set('int ident hspace rest chars'.split(' '));
const escape = text => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
const beforeCall = /\s*\(/y, beforeBrace = /\s*\{/y;
const beforeColon = /[ \t]*:/y, beforeDefinition = /[ \t]*=/y;
const beforeSubject = /[ \t]*(?:[\w#"'(!-]|\[)[^;\r\n]*\{/y;

export function highlightVocabulary(items = [], target = name => name) {
    const forms = new Map(), functions = new Set(), patternForms = new Set(), subjectForms = new Set();
    for (const item of items) {
        if (item.kind === 'syntax' || item.kind === 'receiverSyntax') {
            forms.set(item.name, new Set(item.starters));
            if ((item.captureKinds ?? item.captures).map(target).some(c => c === '__pattern' || c === 'clauses(__pattern)')) patternForms.add(item.name);
            if (item.subject) subjectForms.add(item.name);
        }
        else if (item.kind === 'function') functions.add(item.name);
    }
    return {forms, functions, patternForms, subjectForms};
}
const empty = highlightVocabulary();

export function highlight(source, language = 'rl', vocabulary = empty) {
    let cursor = 0, result = '', prev, last, expectingBody;
    const scopes = [];
    let typeDeclaration = false, interpolationStart = false;
    for (const match of tokens(source, language === 'rl')) {
        const token = match.text, end = match.at + token.length;
        beforeSubject.lastIndex = beforeDefinition.lastIndex = beforeCall.lastIndex = beforeBrace.lastIndex = beforeColon.lastIndex = end;
        const scope = scopes.at(-1);
        let kind = '';
        if (match.interpolation) kind = 'interpolation';
        else if (match.quoted) kind = 'string';
        else if (token.startsWith('//')) kind = 'comment';
        else if (/^["']/.test(token)) kind = 'string';
        else if (/^\d/.test(token)) kind = 'number';
        else if (token[0] === '#') kind = 'directive';
        else if (token[0] === '$') kind = 'parameter';
        else if (/^[A-Za-z_]/.test(token)) {
            if (language === 'ebnf') kind = beforeDefinition.test(source) ? 'function' : '';
            else if (token === 'true' || token === 'false') kind = 'literal';
            else if (interpolationStart && token === 'debug' && beforeColon.test(source)) kind = 'keyword';
            else if (keywords.has(token) || (token === 'fragment' && last === 'syntax' && /^\s+[a-z_]\w*\s*=/.test(source.slice(end)))) kind = 'keyword';
            else if (last === 'syntax') kind = 'function';
            else if (expectingBody && last === '[') kind = 'builtin';
            else if ((token === 'opaque' || token === 'alias') && (last === '=' || last === '>=') && typeDeclaration) kind = 'keyword';
            else if (last === '{' && vocabulary.forms.get(prev)?.has(token)) kind = 'keyword';
            else if (last === '=' && scope?.clause && !scope.projection) kind = 'builtin';
            else if (patternTerms.has(token) && scope?.pattern && !scope.projection) kind = 'builtin';
            else if ((vocabulary.forms.has(token) && beforeBrace.test(source)) ||
                     (vocabulary.subjectForms.has(token) && beforeSubject.test(source)) ||
                     (scope?.pattern && vocabulary.forms.has(token) && beforeCall.test(source)) ||
                     (vocabulary.functions.has(token) && beforeCall.test(source))) kind = 'builtin';
            else if (beforeColon.test(source) && /^[a-z_]/.test(token)) kind = 'parameter';
            else if (/^[A-Z]/.test(token)) kind = 'type';
            else { beforeCall.lastIndex = end; if (beforeCall.test(source)) kind = 'function'; }
        } else if (!/^[\[\]{}();,.:]$/.test(token)) kind = 'operator';
        result += escape(source.slice(cursor, match.at)) + (kind ? `<span class="tok-${kind}">${escape(token)}</span>` : escape(token));
        cursor = end;
        if (kind === 'comment') continue;
        interpolationStart = match.interpolation && token === '(';
        if (last === '=' || last === '>=' || !/^(?:[A-Z]\w*|[<>,=]|>=)$/.test(token)) typeDeclaration = false;
        if (token === 'type') typeDeclaration = true;
        if (token === 'syntax') expectingBody = true;
        if (token === '=' && expectingBody) expectingBody = false;
        if (token === '{') {
            scopes.push({clause: expectingBody || (scope?.clause && !scope.projection && prev === '='),
                pattern: !expectingBody && (vocabulary.patternForms.has(last) || (scope?.pattern && !scope.projection)), projection:false});
            expectingBody = false;
        } else if (token === '}') scopes.pop();
        else if (scope && (token === '=>' || token === ';')) scope.projection = token === '=>';
        prev = last;
        last = token;
    }
    return result + escape(source.slice(cursor));
}
