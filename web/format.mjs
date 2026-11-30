export function display(value) {
    const [type, item] = Object.entries(value)[0];
    switch (type) {
        case 'Unit': return '()';
        case 'Int': case 'Bool': case 'Char': case 'Text': return String(item);
        case 'List': case 'Set': return '[' + item.map(display).join(', ') + ']';
        case 'Tuple': return '(' + item.map(display).join(', ') + ')';
        case 'Grid': return item.map(row => row.map(display).join(' ')).join('\n');
        case 'Record': return (item.type?.split('::').pop() ?? '') + '{' +
            Object.entries(item.fields).map(([k,v]) => k + ': ' + display(v)).join(', ') + '}';
        case 'Map': return '{' + item.map(([k,v]) => display(k) + ': ' + display(v)).join(', ') + '}';
        case 'Range': return item.join('..');
        case 'Variant': return item.tag + (item.args.length ? '(' + item.args.map(display).join(', ') + ')' : '');
        default: return JSON.stringify(value);
    }
}

export function diagnostic({source, data, phase, code, message}) {
    const location = s => s.path + ':' + s.start.join(':');
    let text = `${location(source)}  [${phase}/${code}] ${message}`;
    if (data) {
        const indent = Math.max(0, data.start[1] - 1);
        const sameLine = data.end[0] === data.start[0];
        const width = sameLine ? Math.max(1, data.end[1] - data.start[1]) : 1;
        text += `\n${location(data)}\n${data.excerpt}\n${' '.repeat(indent)}${'^'.repeat(width)}`;
    }
    return text;
}
