// SPDX-License-Identifier: Apache-2.0
// Builds the portal with every warning denied. It runs `docusaurus build`, then
// checks the built site against the list of pages that `for-agents.js` leaves:
// each page's Markdown is byte for byte its source, at its source's path under
// `docs/`, and its relative `.md` links lead to other pages' Markdown; every page
// of the site has one; `llms.txt` links to each and to nothing that is not a
// file of the site; and `llms-full.txt` holds each source whole. Usage: `node build.mjs [out-dir]`
// (default `build`); exit 0 when clean, 1 otherwise, each fault on a line. When
// the generator itself fails, its cause is the last line of standard error, which
// opens with `error`, as the stage `site` shows a failed tool's last words.
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { fromMarkdown } from 'mdast-util-from-markdown';

const outDir = path.resolve(process.argv[2] ?? 'build');
const listFile = path.resolve('.docusaurus/for-agents/pages.json');
/** The site's own pages, which no document is the source of: the generated home, the search, the 404. */
const notDocuments = new Set(['index.html', 'search/index.html', '404.html']);
/** A warning, of Docusaurus (`[WARNING]`), of Node (`ExperimentalWarning:`) or of any tool. */
const warning = /warning(\]|:)/i;
/** How many of the generator's last lines of each stream are kept to find its cause in. */
const KEPT = 60;
/** How many frames of each error's stack that name a package are told. */
const FRAMES = 3;
/** A line that opens an error: Docusaurus's `[ERROR]`, a cause of a chain, an error's name, or Node's code. */
const errorLine = /^(\[ERROR\] |\[cause\]: |[A-Z]\w*Error\b|Error\b|code: ')/;
/** A path into a package: pnpm's folder with its version where there is one, the package, the file and its line. */
const packagePath = /node_modules\/(?:\.pnpm\/([^/]+)\/node_modules\/)?((?:@[^/]+\/)?[^/]+)\/([^:()\s]+)(?::(\d+))?/;
// Docusaurus's renderer copies every global, and on Node 26 reading `localStorage`
// warns; a page rendered at build time has no browser storage, so it is turned off.
const NODE_OPTIONS = [process.env.NODE_OPTIONS, '--no-experimental-webstorage'].filter(Boolean).join(' ');

rmSync(listFile, { force: true });
const build = spawn('docusaurus', ['build', '--out-dir', outDir], {
  stdio: ['ignore', 'pipe', 'pipe'],
  env: { ...process.env, NODE_OPTIONS },
});
let warnings = 0;
/** The generator's last lines of standard error, then of standard output. */
const kept = { stderr: [], stdout: [] };
for (const [lines, stream, sink] of [
  [kept.stdout, build.stdout, process.stdout],
  [kept.stderr, build.stderr, process.stderr],
]) {
  createInterface({ input: stream }).on('line', (line) => {
    if (warning.test(line)) warnings += 1;
    sink.write(`${line}\n`);
    lines.push(line);
    if (lines.length > KEPT) lines.shift();
  });
}
const code = await new Promise((resolve) => build.on('close', resolve));
if (code !== 0) {
  console.error(cause(code, [...kept.stderr, ...kept.stdout]));
  process.exit(1);
}

/** Where a line names a file of a package: the package, at its version where pnpm's folder gives it, and the file and line. */
function inPackage(line) {
  const found = packagePath.exec(line);
  if (!found) return undefined;
  const [, folder, name, file, at] = found;
  const version = folder?.split('_')[0].replace(/\+/g, '/');
  return `${version ?? name} ${file}${at ? `:${at}` : ''}`;
}

/**
 * Why the generator failed, in one line that opens with `error`: each error
 * line among its last `lines` (its message, each cause of a chain, Node's
 * code), once, each with the first frames of its stack that name a file of a
 * package. A line with neither says so, and the output above is the whole.
 */
function cause(code, lines) {
  const parts = [];
  let frames = FRAMES;
  for (const line of lines.map((text) => text.trim())) {
    if (errorLine.test(line)) {
      parts.push(line);
      frames = 0;
    } else if (frames < FRAMES && inPackage(line)) {
      parts.push(`at ${inPackage(line)}`);
      frames += 1;
    }
  }
  const ended = code === null ? 'a signal' : `code ${code}`;
  const said = parts.length > 0 ? [...new Set(parts)].join(' | ') : 'it printed no error line, and its output above is all it said';
  return `error: \`docusaurus build\` ended with ${ended}: ${said}`;
}

const faults = [];
if (warnings > 0) faults.push(`The build printed ${warnings} warning(s), and warnings are denied.`);
if (!existsSync(listFile)) {
  console.error(`[ERROR] The build left no list of pages at ${listFile}, so \`for-agents.js\` did not run.`);
  process.exit(1);
}
const { prefix, docs, pages } = JSON.parse(readFileSync(listFile, 'utf8'));
const isFile = (file) => existsSync(file) && statSync(file).isFile();
const read = (file) => (isFile(file) ? readFileSync(file) : Buffer.alloc(0));
const listed = new Set(pages.map((page) => page.markdown));

/**
 * The destinations of a page's links and link definitions, as a CommonMark
 * parser reads them, so that code spans, code blocks and escapes hold none. The
 * generator reads a `.md` page as CommonMark too (`markdown.format: 'detect'`);
 * if a page ever needs a syntax the generator turns on beyond it, this parser
 * needs the same extension, or it may read a link the generator does not. A raw
 * HTML anchor (`<a href="x.md">`) is no link to the parser, so this check does
 * not reach it; the generator's check of the built pages does. `llms.txt`, which
 * `for-agents.js` writes, is read the same way.
 */
function linkTargets(markdown) {
  const walk = (node) => [
    ...(node.type === 'link' || node.type === 'definition' ? [node.url] : []),
    ...(node.children ?? []).flatMap(walk),
  ];
  return walk(fromMarkdown(markdown));
}
/** A destination with its percent-escapes undone, or as written if they are malformed. */
function decoded(destination) {
  try {
    return decodeURI(destination);
  } catch {
    return destination;
  }
}

for (const page of pages) {
  const built = path.join(outDir, page.markdown);
  const where = path.relative(docs, page.source).split(path.sep).join('/');
  if (!isFile(built)) faults.push(`The page ${page.address} has no Markdown at ${page.markdown}.`);
  else if (!read(built).equals(read(page.source)))
    faults.push(`The page ${page.address} has Markdown at ${page.markdown} that is not byte for byte its source, ${page.source}.`);
  if (page.markdown !== where)
    faults.push(
      `The page ${page.address} has its Markdown at ${page.markdown}, not at ${where}, where its source is under docs/, ` +
        `so the relative links in its Markdown do not lead to the other pages' Markdown. Give the page the address of its file: ` +
        `no \`slug\` or \`id\` in its front matter, no number prefix on its name, and for a folder's page \`index.md\`, ` +
        `not \`README.md\` nor a file named like the folder.`,
    );
  // Every relative link to a `.md` file, inline or as a definition, leads to a page's Markdown.
  for (const target of linkTargets(read(built).toString('utf8'))) {
    const file = target.split('#')[0];
    if (!file.endsWith('.md') || /^[a-z][a-z0-9+.-]*:|^\//i.test(file)) continue;
    if (!listed.has(path.posix.normalize(path.posix.join(path.posix.dirname(page.markdown), decoded(file)))))
      faults.push(`The Markdown of the page ${page.address}, ${page.markdown}, links to ${target}, which is no Markdown of the site.`);
  }
}

/** Every HTML file under `dir`, relative to `outDir`, with `/` separators. */
function htmlFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return htmlFiles(full);
    return entry.name.endsWith('.html') ? [path.relative(outDir, full).split(path.sep).join('/')] : [];
  });
}
// The generator writes `x/index.html` for a page at `/x` and for a folder's page
// at `/x/` alike, so the file's name cannot tell where its Markdown is: each
// HTML file is looked up in the list, which records the file written for each page.
const written = new Set(pages.map((page) => page.html));
for (const html of htmlFiles(outDir)) {
  if (!notDocuments.has(html) && !written.has(html))
    faults.push(`The page ${html} is not in the list of pages, so it has no Markdown.`);
}

const llms = read(path.join(outDir, 'llms.txt')).toString('utf8');
const links = linkTargets(llms);
for (const link of links) {
  if (!link.startsWith(prefix) || !isFile(path.join(outDir, decoded(link.slice(prefix.length)))))
    faults.push(`llms.txt links to ${link}, which is no file of the site.`);
}
const full = read(path.join(outDir, 'llms-full.txt'));
for (const page of pages) {
  if (!links.includes(page.url)) faults.push(`llms.txt has no link to the page ${page.address} at ${page.url}.`);
  if (!full.includes(read(page.source)))
    faults.push(`llms-full.txt does not hold the source of the page ${page.address}, ${page.source}, byte for byte.`);
}

for (const fault of faults) console.error(`[ERROR] ${fault}`);
process.exit(faults.length > 0 ? 1 : 0);
