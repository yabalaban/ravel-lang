const vscode = require('vscode');
const {readFile} = require('node:fs/promises');
const {join, posix} = require('node:path');

const kinds = vscode.CompletionItemKind;
const itemKind = {
    binding: kinds.Variable, import: kinds.Reference, keyword: kinds.Keyword,
    type: kinds.Class, constructor: kinds.Constructor, field: kinds.Field,
    function: kinds.Function, method: kinds.Method, pattern: kinds.Function,
    syntax: kinds.Keyword, receiverSyntax: kinds.Method, label: kinds.Field, resource: kinds.File,
};

function asItem(option, range) {
    const item = new vscode.CompletionItem(option.label, itemKind[option.kind]);
    item.filterText = option.kind === 'resource' ? option.insert : option.name;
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
    const {completions, libraryCompletions} = await import('./completion.mjs');
    const sources = JSON.parse(await readFile(join(__dirname, 'stdlib.json'), 'utf8'));
    const library = libraryCompletions(sources);
    const provider = vscode.languages.registerCompletionItemProvider('ravel', {
        async provideCompletionItems(document, position, token, trigger) {
            const source = document.getText();
            const caret = document.offsetAt(position);
            const folder = vscode.workspace.getWorkspaceFolder(document.uri);
            const path = folder ? posix.relative(folder.uri.path, document.uri.path) : document.uri.path;
            const resources = Object.create(null);
            if (folder && /#resource\s*\(\s*"(?:\\[^\r\n]|[^"\\\r\n])*$/.test(source.slice(0, caret))) {
                const files = await vscode.workspace.findFiles(new vscode.RelativePattern(folder, '**/*'),
                    '**/{.git,node_modules,target,_site}/**', undefined, token);
                if (token.isCancellationRequested) return;
                for (const file of files) {
                    if (!file.path.endsWith('.rl')) resources[posix.relative(folder.uri.path, file.path)] = true;
                }
            }
            const explicit = trigger.triggerKind === vscode.CompletionTriggerKind.Invoke;
            const result = completions({source, caret, path, resources, library, explicit});
            if (!result) return;
            const range = new vscode.Range(document.positionAt(result.from), document.positionAt(result.to));
            return result.items.map(option => asItem(option, range));
        },
    }, '.', '#', '"', '/');
    context.subscriptions.push(provider);
}

module.exports = {activate};
