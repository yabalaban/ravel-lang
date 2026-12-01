import {readFile, readdir, writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';

export async function readLibrary(dir = 'std') {
    const files = {};
    for (const child of await readdir(dir, {withFileTypes:true})) {
        const path = dir + '/' + child.name;
        if (child.isDirectory()) Object.assign(files, await readLibrary(path));
        else if (child.name.endsWith('.rl')) files[path] = await readFile(path, 'utf8');
    }
    return files;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    await writeFile(process.argv[2], JSON.stringify(await readLibrary()));
}
