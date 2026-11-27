/** List the Markdown links and images that point at a local file that does not exist.
 * Usage: node scripts/check-doc-links.cjs
 * Reads every .md file of the repository except those under node_modules, target, .git and .claude.
 * Links with a scheme (https:, mailto:, file:) and pure #anchor links are not checked, and neither are
 * anchors inside a file. Names are compared with their exact letter case, as GitHub and Linux do.
 * Exits with 1 when a target is missing. Needs Node only.
 */
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const skippedFolders = new Set(['node_modules', 'target', '.git', '.claude']);

function markdownFiles(folder, found = []) {
    for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
        const file = path.join(folder, entry.name);
        if (entry.isDirectory()) {
            if (!skippedFolders.has(entry.name)) markdownFiles(file, found);
        } else if (entry.name.toLowerCase().endsWith('.md')) {
            found.push(file);
        }
    }
    return found;
}

/** True when every segment of the path below the repository exists with this exact spelling. */
function exists(file) {
    const relative = path.relative(root, file);
    if (relative.startsWith('..')) return fs.existsSync(file);
    let current = root;
    for (const segment of relative.split(path.sep).filter(Boolean)) {
        if (segment === '..') {
            current = path.dirname(current);
            continue;
        }
        if (!fs.existsSync(current) || !fs.readdirSync(current).includes(segment)) return false;
        current = path.join(current, segment);
    }
    return true;
}

function targets(line) {
    const found = [];
    const text = line.replace(/`[^`]*`/g, (code) => ' '.repeat(code.length));
    const inline = /!?\[[^\]]*\]\(\s*(<[^>]*>|[^)\s]+)(?:\s+"[^"]*")?\s*\)/g;
    for (let match = inline.exec(text); match; match = inline.exec(text)) found.push(match[1]);
    const definition = /^\s{0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)/.exec(text);
    if (definition) found.push(definition[1]);
    return found.map((target) => target.replace(/^<|>$/g, ''));
}

let missing = 0;
let checked = 0;
for (const file of markdownFiles(root)) {
    let fenced = false;
    fs.readFileSync(file, 'utf8').split(/\r?\n/).forEach((line, index) => {
        if (/^\s*(```|~~~)/.test(line)) {
            fenced = !fenced;
            return;
        }
        if (fenced) return;
        for (const target of targets(line)) {
            if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith('#')) continue;
            let local = target.split('#')[0];
            try {
                local = decodeURIComponent(local);
            } catch {
                // Keep the text as written when it is not valid percent-encoding.
            }
            const resolved = local.startsWith('/') ? path.join(root, local) : path.resolve(path.dirname(file), local);
            checked++;
            if (!exists(resolved)) {
                missing++;
                const where = path.relative(root, file).split(path.sep).join('/');
                console.log(`${where}:${index + 1}: missing ${target}`);
            }
        }
    });
}
console.log(`${checked} local links checked, ${missing} missing.`);
process.exit(missing === 0 ? 0 : 1);
