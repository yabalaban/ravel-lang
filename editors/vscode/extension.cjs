const vscode = require('vscode');
const {readFile} = require('node:fs/promises');
const {join, posix} = require('node:path');

const kinds = vscode.CompletionItemKind;
const itemKind = {
    snippet: kinds.Snippet, binding: kinds.Variable, import: kinds.Reference, keyword: kinds.Keyword, operator: kinds.Operator,
    type: kinds.Class, constructor: kinds.Constructor, field: kinds.Field,
    function: kinds.Function, method: kinds.Method, pattern: kinds.Function,
    fragment: kinds.TypeParameter, syntax: kinds.Keyword, receiverSyntax: kinds.Method, label: kinds.Field, resource: kinds.File, module: kinds.Module,
};

function asItem(option, range) {
    const item = new vscode.CompletionItem(option.label, itemKind[option.kind]);
    item.filterText = ['resource', 'module'].includes(option.kind) ? option.insert : option.name;
    item.range = range;
    if (option.cursor === option.insert.length) {
        item.insertText = option.insert;
    } else {
        item.insertText = new vscode.SnippetString()
            .appendText(option.insert.slice(0, option.cursor))
            .appendTabstop(0)
            .appendText(option.insert.slice(option.cursor));
    }
    return item;
}

async function activate(context) {
    const {completions, libraryCompletions, moduleImports, resolveImport} = await import('./completion.mjs');
    const sources = JSON.parse(await readFile(join(__dirname, 'stdlib.json'), 'utf8'));
    const library = libraryCompletions(sources);
    const cache = new Map();
    async function moduleText(file, uri) {
        if (file.startsWith('std/')) return sources[file] ?? '';
        const open = vscode.workspace.textDocuments.find(doc => doc.uri.toString() === uri.toString());
        if (open) return open.getText();
        const key = uri.toString();
        if (!cache.has(key)) cache.set(key, Buffer.from(await vscode.workspace.fs.readFile(uri)).toString('utf8'));
        return cache.get(key);
    }
    const watcher = vscode.workspace.createFileSystemWatcher('**/*.rl');
    watcher.onDidChange(uri => cache.delete(uri.toString()));
    watcher.onDidCreate(uri => cache.delete(uri.toString()));
    watcher.onDidDelete(uri => cache.delete(uri.toString()));
    context.subscriptions.push(watcher);
    async function importedSources(folder, path, source, token) {
        const modules = Object.create(null);
        async function visit(module, text) {
            for (const dependency of moduleImports(text)) {
                const file = resolveImport(module, dependency.path);
                if (!file || !file.endsWith('.rl') || Object.hasOwn(modules, file) || token.isCancellationRequested) continue;
                modules[file] = '';
                try {
                    modules[file] = await moduleText(file, vscode.Uri.joinPath(folder.uri, file));
                } catch { continue; } // A partly written import may not have a file yet.
                await visit(file, modules[file]);
            }
        }
        await visit(path, source);
        return modules;
    }
    const provider = vscode.languages.registerCompletionItemProvider('ravel', {
        async provideCompletionItems(document, position, token, trigger) {
            const source = document.getText();
            const caret = document.offsetAt(position);
            const folder = vscode.workspace.getWorkspaceFolder(document.uri);
            const path = folder ? posix.relative(folder.uri.path, document.uri.path) : document.uri.path;
            const resources = Object.create(null);
            let modulePaths;
            if (/\bfrom\s*"(?:\\[^\r\n]|[^"\\\r\n])*$/.test(source.slice(0, caret))) {
                modulePaths = Object.keys(sources);
                if (folder) {
                    const files = await vscode.workspace.findFiles(new vscode.RelativePattern(folder, '**/*.rl'),
                        '**/{.git,node_modules,target,_site}/**', undefined, token);
                    if (token.isCancellationRequested) return;
                    for (const file of files) {
                        const name = posix.relative(folder.uri.path, file.path);
                        if (!name.startsWith('std/')) modulePaths.push(name);
                    }
                }
            }
            if (folder && /#resource\s*\(\s*"(?:\\[^\r\n]|[^"\\\r\n])*$/.test(source.slice(0, caret))) {
                const files = await vscode.workspace.findFiles(new vscode.RelativePattern(folder, '**/*'),
                    '**/{.git,node_modules,target,_site}/**', undefined, token);
                if (token.isCancellationRequested) return;
                for (const file of files) {
                    if (!file.path.endsWith('.rl')) resources[posix.relative(folder.uri.path, file.path)] = true;
                }
            }
            const explicit = trigger.triggerKind === vscode.CompletionTriggerKind.Invoke;
            const modules = folder ? await importedSources(folder, path, source, token) : {};
            if (token.isCancellationRequested) return;
            const result = completions({source, caret, path, resources, sources:{...sources, ...modules}, modulePaths, library, explicit});
            if (!result) return;
            const range = new vscode.Range(document.positionAt(result.from), document.positionAt(result.to));
            return result.items.map(option => asItem(option, range));
        },
    }, '.', '#', '"', '/', '\\', '|', '?');
    context.subscriptions.push(provider);
}

module.exports = {activate};
