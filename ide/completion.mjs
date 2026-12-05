import {tokens as scan} from './tokens.mjs';
// Lightweight completion for half-written source. The compiler remains authoritative for types.
const keywords = '#resource import from export local type concept let var fn extension readonly part return if else while for case in break continue yield collect syntax expect and or not div mod where count any all default true false'.split(' ');
export const coreTypes = ['Unit', 'Bool', 'Int', 'Char', 'Array', 'OrderedMap'];
const declarationNames = 'let var fn extension type concept syntax'.split(' ');
const patternNames = 'int ident hspace rest chars'.split(' ');
const word = /^[A-Za-z_]\w*$/;
const entry = (name, kind, params) => ({name, kind, params});

function lex(source) {
    return [...scan(source)];
}

// Returns top-level pieces of a balanced comma-separated parameter or name list.
function group(tokens, open) {
    const pieces = [];
    let start = open + 1, depth = 0;
    for (let i = start; i < tokens.length; i++) {
        const t = tokens[i].text;
        if ([')', '}', ']'].includes(t) && depth === 0) {
            if (i > start) pieces.push(tokens.slice(start, i));
            return {end: i, pieces};
        }
        if (t === ',' && depth === 0) {
            pieces.push(tokens.slice(start, i));
            start = i + 1;
        } else if (['(', '{', '[', '<'].includes(t)) depth++;
        else if ([')', '}', ']', '>'].includes(t)) depth--;
    }
    return null;
}

function functionAt(tokens, i, kind) {
    const name = tokens[i + 1]?.text;
    if ((!word.test(name ?? '') && name !== '|>') || tokens[i + 2]?.text !== '(') return null;
    const args = group(tokens, i + 2);
    if (!args) return null;
    const bindings = [];
    const params = args.pieces.map((piece, index) => {
        const receiver = kind === 'method' && index === 0;
        const words = [];
        let depth = 0;
        for (const {text} of piece) {
            if (!depth && (text === ':' || text === '=')) break;
            if (receiver && !words.length && text === 'var') continue;
            if (['(', '[', '{'].includes(text)) depth++;
            if ([')', ']', '}'].includes(text)) depth--;
            words.push(text);
        }
        const names = words.filter((t, i) => /^[a-z_]\w*$/.test(t) &&
            !['_', 'true', 'false'].includes(t) && words[i + 1] !== ':');
        bindings.push(...names);
        return words.length === 1 && names.length ? names[0] + ':' : words.join('');
    });
    return {item: entry(name, kind, kind === 'method' ? params.slice(1) : params), end: args.end, bindings};
}

function inFragmentAlias(tokens) {
    let end = tokens.length;
    const operator = tokens[end - 1]?.text === '(' && ['contents','clauses'].includes(tokens[end - 2]?.text) ? tokens[end - 2].text : null;
    if (operator) end -= 2;
    if (tokens[end - 1]?.text === '=' && word.test(tokens[end - 2]?.text ?? '') &&
        tokens[end - 3]?.text === 'fragment' && tokens[end - 4]?.text === 'syntax') {
        return {name: tokens[end - 2].text, operator};
    }
    return null;
}

function syntaxItem(tokens, i) {
    const name = tokens[i + 1].text;
    if (name === 'fragment' && word.test(tokens[i + 2]?.text ?? '') && tokens[i + 3]?.text === '=') {
        const operator = ['contents','clauses'].includes(tokens[i + 4]?.text) && tokens[i + 5]?.text === '(' ? tokens[i + 4].text : null;
        return {...entry(tokens[i + 2].text, 'fragment'), target: tokens[i + (operator ? 6 : 4)]?.text, operator};
    }
    const receiver = tokens[i + 2]?.text === '(';
    const subject = tokens[i + 2]?.text === '[';
    const body = receiver || subject ? (group(tokens, i + 2)?.end ?? tokens.length) + 1 : i + 2;
    const starters = [], captures = [], rowTokens = [];
    if (tokens[body]?.text === '{') {
        let depth = 1, first = true, rows = false;
        for (let j = body + 1; depth && j < tokens.length; j++) {
            const t = tokens[j].text;
            if (first && /^"[A-Za-z_]\w*"$/.test(t)) starters.push(t.slice(1, -1));
            if (first && word.test(t) && tokens[j+1]?.text === '=' && word.test(tokens[j+2]?.text ?? '')) {
                captures.push(tokens[j+2].text);
            }
            if (depth === 2 && rows && /^"[A-Za-z_]\w*"$/.test(t)) rowTokens.push(t.slice(1, -1));
            if (t === '{') {
                if (depth === 1) rows = tokens[j - 2]?.text === '=';
                depth++;
            }
            if (t === '}') depth--;
            first = depth === 1 && t === ';';
        }
    }
    const passthrough = tokens[body + 2]?.text === '=' && tokens[body + 4]?.text === '=>' &&
        tokens[body + 1]?.text === tokens[body + 5]?.text && tokens[body + 6]?.text === ';' && tokens[body + 7]?.text === '}';
    return {...entry(name, receiver ? 'receiverSyntax' : 'syntax'), starters, captures, passthrough, subject, rowTokens};
}

// Filenames can contain a quote or a Unicode scalar escape in Ravel source.
function importPath(token) {
    if (!token || !/^"(?:[^"\\\r\n]|\\(?:["\\nrt]|u\{[a-fA-F0-9]{1,6}\}))*"$/.test(token)) return null;
    let valid = true;
    const path = token.slice(1, -1).replace(/\\(u\{([a-fA-F0-9]+)\}|.)/g, (_, escape, hex) => {
        if (!hex) return {n:'\n', r:'\r', t:'\t'}[escape] ?? escape;
        const scalar = parseInt(hex, 16);
        if (scalar <= 0x10ffff && (scalar < 0xd800 || scalar > 0xdfff)) return String.fromCodePoint(scalar);
        valid = false;
        return '';
    });
    return valid ? path : null;
}

// Read imports without evaluating a project; only their explicitly selected exports enter scope.
export function moduleImports(source) {
    const imports = [];
    const tokens = lex(source).filter(t => !t.text.startsWith('//'));
    for (let i = 0; i < tokens.length;) {
        if (tokens[i]?.text === 'export') i++;
        if (tokens[i]?.text !== 'import' || tokens[i + 1]?.text !== '{') break;
        const names = group(tokens, i + 1);
        const file = names && tokens[names.end + 2]?.text;
        const path = importPath(file);
        if (tokens[names?.end + 1]?.text !== 'from' || !path) break;
        imports.push({path, names: names.pieces.filter(piece => piece.length).map(piece => piece[0].text)});
        i = names.end + 3;
        if (tokens[i]?.text === ';') i++;
    }
    return imports;
}

export function resolveImport(module, path) {
    if (path.startsWith('std/')) return path;
    const parts = module.split('/').slice(0, -1);
    for (const segment of path.split('/')) {
        if (segment === '.') continue;
        if (segment === '..') {
            if (!parts.length) return null;
            parts.pop();
        } else if (!segment || segment.includes('\\')) return null;
        else parts.push(segment);
    }
    return parts.join('/');
}

// '=' in a type declaration can share its token with a closing generic bracket.
function typeHeader(tokens, i) {
    if (tokens[i]?.text !== 'type' || !/^[A-Z]/.test(tokens[i + 1]?.text ?? '')) return null;
    let j = i + 2;
    const params = [];
    if (tokens[j]?.text === '<') {
        do {
            const name = tokens[++j]?.text;
            if (!/^[A-Z]/.test(name ?? '')) return null;
            params.push(name);
        } while (tokens[++j]?.text === ',');
        if (tokens[j]?.text === '>') j++;
        else if (tokens[j]?.text !== '>=') return null;
    }
    return ['=', '>='].includes(tokens[j]?.text) ? {equals: j, params} : null;
}

function variantConstructors(tokens, header, owner) {
    const items = [];
    if (!header) return items;
    for (let i = header.equals + 1; /^[A-Z]/.test(tokens[i]?.text ?? ''); i += 2) {
        // Alias targets follow lowercase 'alias'; a bare uppercase name starts a variant.
        // An applied type in this position is an incomplete or invalid declaration.
        if (tokens[i + 1]?.text === '<') break;
        items.push({...entry(tokens[i].text, 'constructor'), owner});
        if (tokens[i + 1]?.text === '(') {
            const payload = group(tokens, i + 1);
            if (!payload) break;
            i = payload.end;
        }
        if (tokens[i + 1]?.text !== '|') break;
    }
    return items;
}

export function libraryCompletions(library, entryPath = 'std/prelude.rl') {
    const modules = new Map();
    function published(path) {
        if (modules.has(path)) return modules.get(path);
        const items = [];
        modules.set(path, items);
        const source = library[path] ?? '';
        const methods = new Map(), owners = new Set(), localFragments = [], localForms = [];
        const tokens = lex(source).filter(t => !t.text.startsWith('//'));
        let depth = 0;
        for (let i = 0; i < tokens.length; i++) {
            if (['{', '(', '['].includes(tokens[i].text)) depth++;
            if (['}', ')', ']'].includes(tokens[i].text)) depth--;
            if (depth === 0 && tokens[i].text === 'syntax' && tokens[i + 1]?.text === 'fragment') {
                const declaration = syntaxItem(tokens, i);
                if (declaration.kind === 'fragment') localFragments.push(declaration);
            }
            if (depth !== 0) continue;
            if (tokens[i].text === 'export' && tokens[i + 1]?.text === 'import') {
                const names = group(tokens, i + 2);
                const target = names && tokens[names.end + 2]?.text;
                const file = importPath(target);
                if (!file) continue;
                const resolved = resolveImport(path, file);
                if (!resolved) continue;
                const selected = new Set(names.pieces.map(piece => piece[0]?.text));
                items.push(...published(resolved).filter(item => selected.has(item.name) || selected.has(item.owner)));
                continue;
            }
            if (tokens[i - 1]?.text === 'local' || tokens[i - 1]?.text === 'extension') continue;
            const ext = tokens[i].text === 'extension';
            const k = i + (ext ? 1 : 0);
            if (tokens[k]?.text === 'fn') {
                const declaration = functionAt(tokens, k, ext ? 'method' : 'function');
                if (!declaration) continue;
                const item = declaration.item;
                const receiver = ext && group(tokens, k + 2)?.pieces[0];
                const annotation = receiver ? receiver.findIndex(t => t.text === ':') : -1;
                const owner = annotation >= 0 ? receiver[annotation + 1]?.text : undefined;
                const key = (owner ?? '') + '/' + item.name;
                const canonical = ext && methods.get(key);
                if (canonical) {
                    canonical.signatures.push(item.params);
                    for (const param of canonical.params) {
                        if (!item.params.includes(param)) canonical.optional.add(param);
                    }
                } else {
                    if (ext) {
                        item.optional = new Set();
                        item.signatures = [item.params];
                        if (owner) item.owner = owner;
                        methods.set(key, item);
                    }
                    items.push(item);
                }
            } else if (tokens[k]?.text === 'syntax' && tokens[k + 1]) {
                const item = syntaxItem(tokens, k);
                items.push(item);
                localForms.push(item);
            } else if (['let', 'var'].includes(tokens[k]?.text)) {
                const first = tokens[k + 1]?.text;
                const open = /^[A-Z]/.test(first ?? '') ? k + 2 : k + 1;
                const pattern = ['(', '{', '['].includes(tokens[open]?.text) ? group(tokens, open) : null;
                const names = pattern ? pattern.pieces.flat().map(t => t.text) : [first];
                for (const name of names) {
                    if (/^[a-z_]\w*$/.test(name ?? '') && name !== '_' && !keywords.includes(name)) items.push(entry(name, 'binding'));
                }
            } else if (['type', 'concept'].includes(tokens[k]?.text) && tokens[k + 1]) {
                const name = tokens[k + 1].text;
                items.push({...entry(name, 'type'), concept: tokens[k].text === 'concept'});
                if (tokens[k].text === 'type') {
                    const header = typeHeader(tokens, k);
                    if (header && tokens[header.equals + 1]?.text !== 'alias') owners.add(name);
                    items.push(...variantConstructors(tokens, header, name));
                }
            }
        }
        // Only a nominal type declared in this module carries its own methods.
        for (const item of methods.values()) if (!owners.has(item.owner)) delete item.owner;
        // An exported form can use private or imported fragment aliases. Resolve them
        // in its defining module, even if the prelude re-exports only the form.
        if (localForms.length) {
            const imported = moduleImports(source).flatMap(({path: file, names}) => {
                const dependency = resolveImport(path, file);
                return dependency ? published(dependency).filter(f => f.kind === 'fragment' && names.includes(f.name)) : [];
            });
            const target = fragmentTargets([...imported, ...localFragments]);
            for (const item of localForms) {
                if (item.kind === 'fragment') item.resolved = target(item.name);
                else item.captureKinds = item.captures.map(target);
            }
        }
        return items;
    }
    return published(entryPath);
}

// A fragment may alias a fragment in another module. Resolve the public aliases
// against the vocabulary in the same bundle, including user-defined aliases.
export function fragmentTargets(items) {
    const fragments = new Map(items.filter(i => i.kind === 'fragment').map(f => [f.name, f]));
    function resolve(name, seen = new Set()) {
        const item = fragments.get(name);
        if (!item || seen.has(name)) return name;
        if (item.resolved) return item.resolved;
        seen.add(name);
        const target = resolve(item.target, seen);
        return item.operator ? item.operator + '(' + target + ')' : target;
    }
    return name => resolve(name);
}

function recordFields(tokens, open) {
    const fields = group(tokens, open)?.pieces;
    if (fields?.length && fields.every(part => word.test(part[0]?.text ?? '') && part[1]?.text === ':')) {
        return fields.map(part => part[0].text);
    }
}

// Only claim a capture record for a single rule with direct, named captures and no projection.
function captureFields(tokens, open) {
    const result = [];
    for (let i = open + 1; i < tokens.length; i++) {
        const t = tokens[i].text;
        if (t === ';') return tokens[i + 1]?.text === '}' && result.length ? result : undefined;
        if (word.test(t) && tokens[i + 1]?.text === '=') {
            result.push(t);
            i++;
        } else if (t.startsWith('"')) continue;
        else if (!(word.test(t) && tokens[i - 1]?.text === '=')) return undefined;
    }
}

function bindingFields(tokens, i, lookup, directPattern) {
    const at = n => tokens[n]?.text;
    // An explicit record annotation or literal has usable fields even while the RHS is incomplete.
    if (at(i + 2) === ':') return at(i + 3) === '{' ? recordFields(tokens, i + 3) : lookup(at(i + 3))?.fields;
    if (at(i + 2) !== '=') return;
    const rhs = i + 3;
    if (directPattern) return captureFields(tokens, rhs + 1);
    if (at(rhs) === '{') return recordFields(tokens, rhs);
    if (/^[A-Z]/.test(at(rhs) ?? '') && at(rhs + 1) === '{') return recordFields(tokens, rhs + 1);
    // The common direct parse of a text literal, a resource, or a local text binding.
    let dot = rhs + 1;
    if (at(rhs) === '#resource' && at(rhs + 1) === '(') dot = (group(tokens, rhs + 1)?.end ?? -1) + 1;
    if (at(dot) === '.' && at(dot + 1) === 'parse' && at(dot + 2) === '{' && at(dot + 4) === '}') {
        const tail = at(dot + 5);
        if (['.', '[', '(', '!', '+', '-', '*', '==', '!=', 'and', 'or'].includes(tail)) return;
        const parser = lookup(at(dot + 3));
        if (parser?.kind === 'pattern') return parser.fields;
    }
}

function arrowBindings(tokens, arrow, scope, lookup) {
    if ((scope.pattern || scope.clause) && !scope.projection) {
        const rule = tokens.slice(scope.armStart, arrow);
        return rule.filter((t, i) => word.test(t.text) && rule[i + 1]?.text === '=').map(t => entry(t.text, 'binding'));
    }
    const end = arrow - 1, close = tokens[end]?.text;
    if (word.test(close ?? '') && close !== '_') return [entry(close, 'binding')];
    if (close !== ')' && close !== ']') return [];
    const open = close === ')' ? '(' : '[';
    let start = end, depth = 1;
    while (start > 0 && depth) {
        const t = tokens[--start].text;
        if (t === open) depth--;
        else if (t === close) depth++;
    }
    const pattern = tokens.slice(start + 1, end);
    const fields = pattern.length === 1 ? lookup(tokens[start - 1]?.text)?.fields : undefined;
    return pattern.filter((t, i) => /^[a-z]\w*$/.test(t.text) && pattern[i + 1]?.text !== '(' && !keywords.includes(t.text))
        .map(t => ({...entry(t.text, 'binding'), fields}));
}

function scopeAt(tokens, source, caret, path, sources, library) {
    const scope = (pattern = false, armStart = 0) => ({names: new Map(), pattern, armStart, depth: 0, projection: false});
    const stack = [scope()], bodyNames = new Map(), clauseBodies = new Set();
    const forms = new Map(library.filter(item => item.captures).map(item => [item.name, item]));
    const fragments = library.filter(item => item.kind === 'fragment');
    let fragmentTarget = fragmentTargets(fragments);
    const register = item => {
        if (item.kind === 'fragment') {
            fragments.push(item);
            fragmentTarget = fragmentTargets(fragments);
        } else if (item.captures) forms.set(item.name, item);
    };
    const captureKinds = name => {
        const form = forms.get(name);
        return (form?.captureKinds ?? form?.captures ?? []).map(fragmentTarget);
    };
    const lookup = name => {
        for (let i = stack.length - 1; i >= 0; i--) {
            if (stack[i].names.has(name)) return stack[i].names.get(name);
        }
    };
    for (let i = 0; i < tokens.length; i++) {
        const current = stack.at(-1), text = tokens[i].text, next = tokens[i + 1]?.text;
        const prev = tokens[i - 1];
        if (current.expression && current.expression.depth === current.depth &&
            ([',', ')', ']', ';'].includes(text) ||
             (prev?.text !== '=>' && source.slice(prev.at + prev.text.length, tokens[i].at).includes('\n')))) {
            current.expression = null;
        }
        if (text === '(' || text === '[') current.depth++;
        else if (text === ')' || text === ']') current.depth--;
        const add = (name, kind, fields) => {
            if (word.test(name ?? '') && name !== '_') current.names.set(name, {...entry(name, kind), fields});
        };
        if (text === 'import' && next === '{') {
            const names = group(tokens, i + 1);
            if (names) {
                const target = tokens[names.end + 2]?.text;
                const file = importPath(target);
                const module = file && resolveImport(path, file);
                if (module === 'std/core/intrinsics.rl' && !path.startsWith('std/core/')) {
                    i = names.end;
                    continue;
                }
                const exports = module && sources[module] ? libraryCompletions(sources, module) : [];
                for (const list of names.pieces) {
                    const name = list[0]?.text;
                    const known = exports.filter(item => item.name === name || item.owner === name);
                    if (known.length) {
                        for (const item of known) {
                            current.names.set(item.kind + '/' + item.name, item);
                            register(item);
                        }
                    } else if (!sources[module] && !library.some(item => item.kind === 'fragment' && item.name === name)) {
                        add(name, 'import');
                    }
                }
                i = names.end;
            }
        } else if (text === 'let' || text === 'var' || text === 'expect') {
            if (['(', '{', '['].includes(next)) {
                const pattern = group(tokens, i + 1);
                for (const piece of pattern?.pieces ?? []) {
                    for (const t of piece) if (/^[a-z_]\w*$/.test(t.text)) add(t.text, 'binding');
                }
            } else {
                const form = forms.get(tokens[i + 3]?.text);
                const pattern = tokens[i + 2]?.text === '=' && tokens[i + 4]?.text === '{' &&
                    form?.passthrough && captureKinds(form.name).includes('clauses(__pattern)');
                add(next, pattern ? 'pattern' : 'binding', bindingFields(tokens, i, lookup, pattern));
            }
        } else if (text === 'concept') {
            if (word.test(next ?? '')) current.names.set(next, {...entry(next, 'type'), concept:true});
        } else if (text === 'syntax' && word.test(next ?? '')) {
            const form = syntaxItem(tokens, i);
            current.names.set((form.kind === 'fragment' ? '@fragment/' : '@syntax/') + form.name, form);
            register(form);
            if (form.kind !== 'fragment') {
                const body = ['(', '['].includes(tokens[i + 2]?.text) ? (group(tokens, i + 2)?.end ?? tokens.length) + 1 : i + 2;
                clauseBodies.add(body);
                if (form.kind === 'receiverSyntax' && word.test(tokens[i + 3]?.text ?? '')) {
                    bodyNames.set(body, [entry(tokens[i + 3].text, 'binding')]);
                }
            }
        } else if (text === 'type') {
            const header = typeHeader(tokens, i);
            let target = header ? header.equals + 1 : -1;
            const alias = tokens[target]?.text === 'alias';
            if (alias) target++;
            const targetName = tokens[target]?.text;
            const fields = targetName === '{' ? recordFields(tokens, target) :
                alias && !header.params.includes(targetName) ? lookup(targetName)?.fields : undefined;
            add(next, 'type', fields);
            for (const item of variantConstructors(tokens, header, next)) current.names.set('constructor/' + item.name, item);
        } else if (text === 'fn') {
            const fn = functionAt(tokens, i, prev?.text === 'extension' ? 'method' : 'function');
            if (!fn) continue;
            current.names.set(fn.item.kind === 'method' ? '.' + fn.item.name : fn.item.name, fn.item);
            let body = fn.end + 1;
            while (body < tokens.length && tokens[body].text !== '{') body++;
            bodyNames.set(body, fn.bindings.map(name => entry(name, 'binding')));
            // Parameters (including var self) belong to the body, never the outer scope.
            i = fn.end;
        } else if (text === 'for' || (['if', 'while'].includes(text) && next === 'case')) {
            const bindings = [];
            let j = i + 1;
            if (next === 'case') j++;
            const delimiter = text === 'for' ? 'in' : '=';
            while (j < tokens.length && tokens[j].text !== delimiter) {
                const term = tokens[j].text;
                if (/^[a-z_]\w*$/.test(term) && !keywords.includes(term) && tokens[j + 1]?.text !== '(') bindings.push(term);
                if ([';', 'let', 'var', 'part', 'else'].includes(term)) break;
                j++;
            }
            if (tokens[j]?.text === delimiter) {
                let depth = 0;
                for (j++; j < tokens.length; j++) {
                    const token = tokens[j].text;
                    if (['(', '['].includes(token)) { depth++; continue; }
                    if ([')', ']'].includes(token)) { depth--; continue; }
                    if (depth > 0) continue;
                    if (token === '{') {
                        // A record literal in the subject precedes the branch scope.
                        if (tokens[j + 2]?.text === ':') {
                            const close = group(tokens, j);
                            if (!close) break;
                            j = close.end;
                            continue;
                        }
                        bodyNames.set(j, bindings.map(name => entry(name, 'binding')));
                        break;
                    }
                    if (['}', ';', 'let', 'var', 'part', 'where'].includes(token)) break;
                }
            }
        } else if (text === '{') {
            const pattern = !clauseBodies.has(i) && (captureKinds(prev?.text).some(target =>
                target === '__pattern' || target === 'clauses(__pattern)') || (current.pattern && !current.projection));
            const inner = scope(pattern, i + 1);
            inner.closure = !forms.has(prev?.text) && (['=', '(', '[', ',', ':', '=>', 'yield', 'return'].includes(prev?.text)
                || (tokens[i - 2]?.text === '.' && word.test(prev?.text ?? '')));
            inner.clause = clauseBodies.has(i) || (current.clause && !current.projection && tokens[i - 2]?.text === '=');

            for (const item of bodyNames.get(i) ?? []) if (item.name !== '_') inner.names.set(item.name, item);
            stack.push(inner);
        } else if (text === '}' && stack.length > 1) stack.pop();
        else if (text === 'where' && current.depth === 0 && !current.pattern &&
                 stack.length > 1 && tokens.slice(current.armStart, i).every(t =>
                     word.test(t.text) ? !keywords.includes(t.text) : ['(', ')', '[', ']', '{', '}', ',', '..', '-'].includes(t.text))) {
            const names = arrowBindings(tokens, i, current, lookup);
            current.guard = names;
            current.expression = {names, depth: current.depth};
        } else if (text === '=>') {
            const names = (current.depth === 0 && current.guard) || arrowBindings(tokens, i, current, lookup);
            if (current.depth === 0) current.guard = null;
            const head = tokens[current.armStart]?.text === '('
                ? group(tokens, current.armStart)?.end === i - 1
                : i === current.armStart + 1 && word.test(tokens[current.armStart]?.text ?? '');
            if (current.closure && head) {
                for (const item of names) current.names.set(item.name, item);
            } else if (next === '{') bodyNames.set(i + 1, names);
            else current.expression = {names, depth: current.depth};
            if (current.pattern || current.clause) current.projection = true;
        } else if (text === ';') {
            current.projection = false;
            current.guard = null;
            current.armStart = i + 1;
        }
    }
    const inner = stack.at(-1);
    const last = tokens.at(-1);
    if (last && last.text !== '=>' && source.slice(last.at + last.text.length, caret).includes('\n')) inner.expression = null;
    return {moduleLevel: stack.length === 1 && inner.depth === 0, names: stack.reverse().flatMap(s => [...(s.expression?.names ?? []), ...s.names.values()]),
            pattern: inner.pattern && !inner.projection, clause: inner.clause && !inner.projection};
}

function relativePath(module, resource) {
    const base = module.split('/').slice(0, -1);
    const target = resource.split('/');
    let shared = 0;
    while (shared < base.length && shared < target.length - 1 && base[shared] === target[shared]) shared++;
    return '../'.repeat(base.length - shared) + target.slice(shared).join('/');
}

function pathOptions(source, caret, token, path, files, kind) {
    const from = token.at + 1;
    const escaped = source.slice(from, caret);
    const relative = escaped.startsWith('./');
    const prefix = relative ? escaped.slice(2) : escaped;
    const right = source.slice(caret);
    const quotedTail = right.match(/^(?:\\[^\r\n]|[^"\\\r\n])*"/)?.[0];
    const tail = quotedTail ? quotedTail.slice(0, -1) : right.match(/^[\w./-]*/)[0];
    const to = caret + tail.length;
    const items = [];
    for (const file of files.sort()) {
        const absolute = kind === 'module' && file.startsWith('std/');
        const name = absolute ? file : relativePath(path, file);
        if (relative && kind === 'module' && (absolute || name.startsWith('../'))) continue;
        const quoted = JSON.stringify(name).slice(1, -1);
        if (!quoted.startsWith(prefix)) continue;
        const needsDot = kind === 'module' && !absolute && name.startsWith('std/');
        let insert = (relative || needsDot ? './' : '') + quoted;
        if (!quotedTail) {
            insert += '"';
            if (kind === 'resource' && !/^\s*\)/.test(source.slice(to))) insert += ')';
        }
        items.push({...entry(name, kind), insert, cursor: insert.length, label: name});
    }
    return {from, to, items};
}

// The path comes after the name list, so include text to the right of the caret.
// A selective import inserts just the symbol, even for methods and syntax forms.
function importOptions(before, source, path, sources, prefix, from, to) {
    const open = before.findLastIndex(t => t.text === '{' || t.text === '}');
    if (open < 1 || before[open].text !== '{' || before[open - 1].text !== 'import') return null;
    const right = lex(source.slice(to)).filter(t => !t.text.startsWith('//'));
    const close = right.findIndex(t => t.text === '}');
    if (close < 0 || right[close + 1]?.text !== 'from') return null;
    const target = importPath(right[close + 2]?.text);
    const file = target && resolveImport(path, target);
    const items = [];
    if (file && Object.hasOwn(sources, file) &&
        (file !== 'std/core/intrinsics.rl' || path.startsWith('std/core/'))) {
        const used = new Set([...before.slice(open + 1), ...right.slice(0, close)].map(t => t.text));
        for (const {name, kind} of libraryCompletions(sources, file)) {
            if (!name.startsWith(prefix) || used.has(name)) continue;
            used.add(name);
            items.push({name, kind, label:name, insert:name, cursor:name.length});
        }
    }
    return {from, to, items};
}

function interpolationOptions(caret) {
    const items = ['\\()', '\\(debug: )'].map(insert => {
        const label = insert.slice(0, -1) + 'value)';
        return {name:label, label, kind:'snippet', insert, cursor:insert.length - 1};
    });
    return {from:caret - 1, to:caret, items};
}

// Only offer an argument label at the start of an argument in a known call.
function argumentLabels(tokens, locals, library) {
    if (!['(', ','].includes(tokens.at(-1)?.text)) return [];
    const separators = [];
    let depth = 0;
    for (let i = tokens.length - 1; i >= 0; i--) {
        const t = tokens[i].text;
        if ([')', ']', '}'].includes(t)) depth++;
        else if (['(', '[', '{'].includes(t)) {
            if (depth) { depth--; continue; }
            if (t !== '(') break;
            const name = tokens[i - 1]?.text;
            const kind = tokens[i - 2]?.text === '.' ? 'method' : 'function';
            const fn = [...locals, ...library].find(item => item.name === name &&
                (kind === 'method' ? item.kind === 'method' : !['method', 'receiverSyntax'].includes(item.kind)));
            if (fn?.kind !== kind) break;
            const completed = [i, ...separators.reverse()].slice(0, -1).map(start =>
                tokens[start + 2]?.text === ':' ? tokens[start + 1].text + ':' : null);
            const signatures = fn.signatures ?? [fn.params];
            return signatures.flatMap(params => {
                const bound = new Set();
                let positional = 0, named = false;
                for (const arg of completed) {
                    if (arg) {
                        named = true;
                        const slot = params.indexOf(arg);
                        if (slot < 0 || bound.has(slot)) return [];
                        bound.add(slot);
                    } else {
                        if (named || positional >= params.length) return [];
                        bound.add(positional++);
                    }
                }
                return params.flatMap((p, slot) => p.endsWith(':') && !bound.has(slot)
                    ? [entry(p.slice(0, -1), 'label')] : []);
            });
        } else if (!depth && t === ',') {
            separators.push(i);
        }
    }
    return [];
}

function insertion(item, following) {
    const {name, params} = item;
    if (name === '|>' || name === '??') {
        const insert = /^\s/.test(following) ? name : name + ' ';
        return {...item, kind:'operator', label:name, insert, cursor:insert.length};
    }
    const label = params ? name + '(' + params.map(p => item.optional?.has(p) ? (p.endsWith(':') ? p.slice(0, -1) + '?:' : p + '?') : p).join(', ') + ')' : name;
    let insert = name, cursor = name.length;
    if (item.kind === 'label' && !/^\s*:/.test(following)) {
        insert += ': ';
        cursor = insert.length;
    } else if (item.fragmentOperator && !/^\s*\(/.test(following)) {
        insert += '()';
        cursor++;
    } else if (item.kind === 'method' && !/^\s*[({]/.test(following)) {
        insert += '()';
        cursor += params.length ? 1 : 2;
    } else if (['syntax', 'receiverSyntax'].includes(item.kind) && !/^\s*\{/.test(following)) {
        insert += ' {  }';
        cursor += 3;
    }
    return {...item, insert, cursor, label: item.kind === 'label' ? name + ':' : label};
}

export function completions({source, caret, path, resources, sources = {}, modulePaths, library, explicit = false}) {
    const left = source.slice(0, caret);
    const tokens = lex(left);
    const last = tokens.at(-1);
    if (last && last.at + last.text.length === caret) {
        if (last.text.startsWith('//')) return null;
        if (last.quoted || /^["']/.test(last.text)) {
            const closed = last.closed ?? /^"(?:\\.|[^"\\])*"$|^'(?:\\.|[^'\\])*'$/.test(last.text);
            if (!closed && last.text[0] === '"' && tokens.at(-2)?.text === '(' && tokens.at(-3)?.text === '#resource') {
                return pathOptions(source, caret, last, path, Object.keys(resources), 'resource');
            }
            if (!closed && last.text[0] === '"' && tokens.at(-2)?.text === 'from' && tokens.at(-3)?.text === '}') {
                const paths = modulePaths ?? Object.keys(sources);
                const files = paths.filter(file => file.endsWith('.rl') && file !== path &&
                    (file !== 'std/core/intrinsics.rl' || path.startsWith('std/core/')));
                return pathOptions(source, caret, last, path, files, 'module');
            }
            if (!closed && last.quoted && source[caret] !== '(' &&
                (last.text.match(/\\+$/)?.[0].length ?? 0) % 2 === 1) {
                return interpolationOptions(caret);
            }
            if (!closed) return null;
        }
    }
    if (last?.text === '?' && last.at + 1 === caret) {
        const to = caret + Number(source[caret] === '?');
        return {from:last.at, to, items:[insertion(entry('??', 'operator'), source.slice(to))]};
    }
    const pipe = last?.text === '|' && last.at + 1 === caret;
    if (pipe && /\btype\s+[A-Z][^\n;]*$/.test(left.slice(left.lastIndexOf('\n') + 1))) return null;
    const prefix = pipe ? '|' : left.match(/#?[A-Za-z_]\w*$|#$/)?.[0] ?? '';
    const from = caret - prefix.length;
    const to = caret + (pipe ? Number(source[caret] === '>') : source.slice(caret).match(/^\w*/)[0].length);
    const before = tokens.filter(t => t.at < from && !t.text.startsWith('//'));
    const member = before.at(-1)?.text === '.';
    if (!explicit && !member && !pipe && prefix.length < 2 && prefix !== '#') return null;
    const imports = importOptions(before, source, path, sources, prefix, from, to);
    if (imports) return imports;
    const context = scopeAt(before, source, from, path, sources, library);
    const declaration = inFragmentAlias(before);
    const capture = context.clause && before.at(-1)?.text === '=';
    const subjectSlot = before.at(-1)?.text === '[' && before.at(-3)?.text === 'syntax';
    const tail = before.at(-1)?.text;
    const typeStart = ['=', '>=', 'alias'].includes(tail) ? before.findLastIndex(t => t.text === 'type') : -1;
    const header = typeStart >= 0 && typeHeader(before, typeStart);
    let candidates;
    if (context.moduleLevel && ['local', 'export', 'extension'].includes(tail)) {
        const allowed = tail === 'extension' ? ['fn'] :
            tail === 'local' ? declarationNames : ['import', ...declarationNames];
        candidates = allowed.map(name => entry(name, 'keyword'));
    } else if (header && header.equals === before.length - 1) {
        candidates = ['alias', 'opaque'].map(name => entry(name, 'keyword'));
    } else if (header && tail === 'alias' && header.equals === before.length - 2) {
        const self = before[typeStart + 1].text;
        candidates = [...header.params.map(name => entry(name, 'type')),
            ...[...context.names, ...library].filter(i => i.kind === 'type' && !i.concept && i.name !== self),
            ...coreTypes.map(name => entry(name, 'type')), entry('fn', 'keyword')];
    } else if (capture || declaration || subjectSlot) {
        const fragments = [...context.names, ...library].filter(item => item.kind === 'fragment' && item.name !== declaration?.name);
        const target = fragmentTargets(fragments);
        if (declaration?.operator === 'contents') candidates = fragments.filter(f => target(f.name) === '__block');
        else if (declaration?.operator === 'clauses') candidates = fragments.filter(f => ['__arm','__pattern'].includes(target(f.name)));
        else if (subjectSlot) candidates = fragments.filter(f => target(f.name) === '__expr');
        else if (declaration) candidates = [...fragments, ...['clauses','contents'].map(name =>
            ({...entry(name, 'keyword'), fragmentOperator:true}))];
        else candidates = fragments;
    } else if (member) {
        const receiver = before.at(-3)?.text === '.' ? null : context.names.find(n => n.name === before.at(-2)?.text);
        const fields = receiver?.kind === 'binding' ? (receiver.fields ?? []).map(name => entry(name, 'field')) : [];
        candidates = fields.length && !explicit ? fields : [
            ...fields, ...context.names.filter(item => ['method', 'receiverSyntax'].includes(item.kind)),
            ...library.filter(item => ['method', 'receiverSyntax'].includes(item.kind)),
        ];
    } else {
        const pattern = patternNames.map(n => entry(n, 'pattern'));
        candidates = context.pattern ?
            [...context.names.filter(n => ['pattern', 'import', 'binding', 'syntax', 'receiverSyntax'].includes(n.kind)), ...library.filter(n => ['syntax', 'receiverSyntax'].includes(n.kind)), ...pattern] :
            [...argumentLabels(before, context.names, library), ...context.names.filter(n => !['method', 'receiverSyntax', 'fragment'].includes(n.kind)), ...library.filter(n => !['method', 'receiverSyntax', 'fragment'].includes(n.kind)), ...keywords.filter(n => context.moduleLevel || !['import', 'export', 'local', 'extension', 'part'].includes(n))
                 .map(n => entry(n, 'keyword')),
             ...coreTypes.map(n => entry(n, 'type'))];
    }
    if (!member && !capture && !declaration) {
        const forms = [...context.names, ...library].filter(item => ['syntax', 'receiverSyntax'].includes(item.kind));
        let closes = 0;
        for (let i = before.length - 1; i >= 0; i--) {
            if (before[i].text === '}') closes++;
            if (before[i].text !== '{') continue;
            if (closes > 0) { closes--; continue; }
            const nearest = forms.find(item => item.name === before[i - 1]?.text &&
                (item.kind !== 'receiverSyntax' || before[i - 2]?.text === '.'));
            let headed;
            for (let j = i - 2; !nearest && j >= 0; j--) {
                const token = before[j];
                if ([';', '=', '{', '}'].includes(token.text) ||
                    source.slice(token.at + token.text.length, before[j + 1].at).includes('\n')) break;
                headed = forms.find(item => item.subject && item.name === token.text);
                if (headed) break;
            }
            const form = nearest ?? headed;
            if (form) {
                const keywords = i === before.length - 1 ? form.starters : (form.rowTokens ?? []);
                candidates = [...keywords.map(name => entry(name, 'keyword')), ...candidates];
            }
            break;
        }
    }
    if (tail === '(' && before.at(-1).interpolation) candidates.unshift(entry('debug', 'label'));
    const seen = new Set(), items = [];
    for (const candidate of candidates) {
        const key = ['syntax', 'label'].includes(candidate.kind) ? candidate.kind + ' ' + candidate.name : candidate.name;
        if (seen.has(key) || !candidate.name.startsWith(prefix)) continue;
        seen.add(key);
        const following = source.slice(to);
        if (candidate.subject) {
            const brace = /^\s*\{/.test(following);
            const subject = /^[ \t]*(?:[\w#"'(!-]|\[)/.test(following);
            if (!brace) {
                const insert = subject ? candidate.name : candidate.name + '  {  }';
                items.push({...candidate, label: candidate.name + ' value { … }', insert, cursor: candidate.name.length + (subject ? 0 : 1)});
            }
            if (!subject) items.push({...insertion(candidate, following), label: candidate.name + ' { … }'});
        } else if (!member && context.pattern && candidate.kind === 'receiverSyntax' && !/^\s*\(/.test(following)) {
            items.push({...candidate, label: candidate.name, insert: candidate.name + '() {  }', cursor: candidate.name.length + 1});
        } else {
            items.push(insertion(candidate, following));
        }
    }
    return {from, to, items};
}
