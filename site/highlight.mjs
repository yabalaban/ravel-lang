const tokens = /\/\/[^\n]*|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|#resource\b|\b(?:import|from|export|type|let|var|fn|extension|part|return|if|else|while|for|case|in|break|continue|yield|collect|match|grammar|expect|true|false|and|or|not|div|where)\b|\b\d(?:[\d_]*\d)?\b|\b[A-Z][a-zA-Z0-9_]*\b/g;
const safe = text => text.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');

export function highlight(source) {
    let cursor = 0, result = '';
    for (const match of source.matchAll(tokens)) {
        const word = match[0];
        const cls = word.startsWith('//') ? 'comment' : /^["']/.test(word) ? 'string' :
            /^\d/.test(word) ? 'number' : /^[A-Z]/.test(word) ? 'type' : 'keyword';
        result += safe(source.slice(cursor, match.index)) + `<span class="tok-${cls}">${safe(word)}</span>`;
        cursor = match.index + word.length;
    }
    return result + safe(source.slice(cursor));
}
for (const el of document.querySelectorAll('pre code.rl')) el.innerHTML = highlight(el.textContent);
