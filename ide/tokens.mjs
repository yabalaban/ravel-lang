// Shared by completion and highlighting, including incomplete editor input.
// A parenthesis inside a call must not resume the surrounding string.
export function* tokens(source, interpolate = true) {
    const ordinary = /\/\/[^\r\n]*|'(?:\\[^\r\n]|[^'\\\r\n])*'?|\$\d+|#?\w+|\|>|\?\?|=>|->|--|==|!=|<=|>=|\+=|-=|\.\.|[^\s]/g;
    const segment = interpolate ? /(?:\\[^\r\n(]|[^"\\\r\n])*(?:(\\\()|(")|\\?)/y
        : /(?:\\[^\r\n]|[^"\\\r\n])*(")?/y;
    let depth = 0;
    const resume = [];
    function text(at, opening) {
        segment.lastIndex = at + Number(opening);
        const match = segment.exec(source);
        const interpolation = interpolate && match[1];
        const end = match[interpolate ? 2 : 1];
        // Leave the opening parenthesis for the ordinary expression scanner.
        if (interpolation) resume.push(depth);
        ordinary.lastIndex = segment.lastIndex - Number(!!interpolation);
        return {at, text:source.slice(at, ordinary.lastIndex), quoted:true, closed:!!end};
    }
    let match;
    while ((match = ordinary.exec(source))) {
        const token = match[0];
        if (token === '"') {
            yield text(match.index, true);
            continue;
        }
        const opening = token === '(' && depth === resume.at(-1);
        if (token === '(') depth++;
        if (token === ')' && depth) depth--;
        const closing = token === ')' && depth === resume.at(-1);
        yield {at:match.index, text:token, interpolation:opening || closing};
        if (closing) {
            resume.pop();
            yield text(ordinary.lastIndex, false);
        }
    }
}
