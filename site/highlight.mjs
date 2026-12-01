// Used by the live editor and by the static documentation build.
const keywords = new Set(
    'import from export type constraint let var fn extension part return if else while for case in break continue yield collect match pattern syntax expect and or not div where count any all graph digraph default'.split(' ')
);
const primitives = new Set('int ident hspace rest chars parse scan many line lines section sections words sep'.split(' '));
const tokens = /\/\/[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"?|'(?:\\[^\r\n]|[^'\\\r\n])*'?|#resource\b|[A-Za-z_][A-Za-z0-9_]*|\d[\d_]*|=>|->|--|\.\.|==|!=|<=|>=|\+=|-=|[=+*%!<>|\-]/g;
const escape = text => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
const beforeCall = /[ \t]*\(/y;
const beforeDefinition = /[ \t]*=/y;

function category(word, source, end, language) {
    if (word.startsWith('//')) return 'comment';
    if (word[0] === '"' || word[0] === "'") return 'string';
    if (/^\d/.test(word)) return 'number';
    if (word[0] === '#') return 'directive';
    if (!/^[A-Za-z_]/.test(word)) return 'operator';
    if (language === 'ebnf') {
        beforeDefinition.lastIndex = end;
        return beforeDefinition.test(source) ? 'function' : '';
    }
    if (word === 'true' || word === 'false') return 'literal';
    if (keywords.has(word)) return 'keyword';
    if (primitives.has(word)) return 'builtin';
    if (/^[A-Z]/.test(word)) return 'type';
    beforeCall.lastIndex = end;
    return beforeCall.test(source) ? 'function' : '';
}

export function highlight(source, language = 'rl') {
    let cursor = 0;
    let result = '';
    for (const match of source.matchAll(tokens)) {
        const word = match[0];
        const end = match.index + word.length;
        const kind = category(word, source, end, language);
        result += escape(source.slice(cursor, match.index));
        const text = escape(word);
        result += kind ? `<span class="tok-${kind}">${text}</span>` : text;
        cursor = end;
    }
    return result + escape(source.slice(cursor));
}
