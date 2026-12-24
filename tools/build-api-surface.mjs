#!/usr/bin/env node
/**
 * API surface: a machine-readable inventory of everything RustWASM exposes.
 *
 * Sources, in order of authority:
 *   wasm      — `#[wasm_bindgen]` items in crates/boxengine-wasm/src (the core pkg/)
 *   gameplay  — `#[wasm_bindgen]` items in crates/boxengine-gameplay-wasm/src
 *   js        — names re-exported by the JS facade entry points (js/src/index.ts,
 *               js/src/compat/index.ts, plus the React and Node-only CLI subpaths)
 *   node      — declarations in the Node SDK (js/src/sdk, js/src/node)
 *   php       — public methods of the PHP SDK (php/src)
 *
 * The output feeds `boxengine-mcp` (embedded with include_str!), which is why
 * every item carries `file` + `line`: the MCP can point an AI at the source.
 *
 * wasm-bindgen allows two styles: an attribute on every exported method (the
 * core crate) or a single attribute on the `impl` block with every `pub fn`
 * inside exported (the gameplay crate). Both are handled.
 *
 * The Rust parser is line-based and deliberately strict about coverage: every
 * `#[wasm_bindgen…]` attribute must be classified as a struct, an impl block or
 * a function, otherwise the script fails instead of shipping a partial surface.
 *
 * Usage: node tools/build-api-surface.mjs [--check]
 *   --check  exit 1 when api-surface.json would change (CI staleness gate)
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const outFile = path.join(repoRoot, 'api-surface.json');

const ATTR = /^\s*#\[wasm_bindgen(\((.*)\))?\]\s*$/;
const OTHER_ATTR = /^\s*#\[/;
const STRUCT = /^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)/;
const IMPL = /^\s*impl(?:<[^>]*>)?\s+([A-Za-z_][A-Za-z0-9_]*)\b[^{]*\{\s*$/;
const FN = /^\s*pub\s+(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/;
const EXPORT_TYPE = /^(?:default\s+)?(?:async\s+)?(function\*?|class|const|let|var|interface|type|enum)\s+([A-Za-z_$][A-Za-z0-9_$]*)/;

/** Split on `sep` only at bracket depth 0 (generic args, tuples, closures). */
function splitTopLevel(text, sep) {
  const parts = [];
  let depth = 0;
  let current = '';
  for (const ch of text) {
    if ('<([{'.includes(ch)) depth += 1;
    if ('>)]}'.includes(ch)) depth = Math.max(0, depth - 1);
    if (ch === sep && depth === 0) {
      parts.push(current);
      current = '';
    } else {
      current += ch;
    }
  }
  parts.push(current);
  return parts.map((part) => part.trim()).filter(Boolean);
}

function docAbove(lines, index) {
  const doc = [];
  for (let i = index - 1; i >= 0 && /^\s*\/\/\//.test(lines[i]); i -= 1) {
    doc.unshift(lines[i].replace(/^\s*\/\/\/\s?/, ''));
  }
  while (doc.length && !doc[0].trim()) doc.shift();
  while (doc.length && !doc[doc.length - 1].trim()) doc.pop();
  return doc.join('\n');
}

/** Join the signature lines from `start` until the body (`{`) or `;` opens. */
function readSignature(lines, start) {
  let text = '';
  for (let i = start; i < lines.length && i < start + 40; i += 1) {
    let line = lines[i];
    const cut = line.search(/\{\s*$|;\s*$/);
    if (cut >= 0) line = line.slice(0, cut);
    text += ` ${line.trim()}`;
    if (cut >= 0) break;
  }
  return text.replace(/\s+/g, ' ').trim();
}

function parseParams(signature) {
  const open = signature.indexOf('(');
  let depth = 0;
  let close = -1;
  for (let i = open + 1; i < signature.length; i += 1) {
    if (signature[i] === '(') depth += 1;
    if (signature[i] === ')') {
      if (depth === 0) {
        close = i;
        break;
      }
      depth -= 1;
    }
  }
  const inner = signature.slice(open + 1, close);
  const params = [];
  let takesSelf = false;
  for (const part of splitTopLevel(inner, ',')) {
    if (/^&(mut\s+)?(self|crate::Self)/.test(part)) {
      takesSelf = true;
      continue;
    }
    const match = part.match(/^(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+)$/);
    if (match) params.push({ name: match[1], type: match[2].trim() });
    else if (part) params.push({ name: part, type: '' });
  }
  const after = signature.slice(close + 1);
  let returns = '';
  const arrow = after.indexOf('->');
  if (arrow >= 0) returns = after.slice(arrow + 2).replace(/\bwhere\b[\s\S]*$/, '').trim();
  return { params, returns, takesSelf };
}

function attrFlags(attrText) {
  const flags = [];
  const jsName = attrText.match(/js_name\s*=\s*["']?([A-Za-z_][A-Za-z0-9_]*)/);
  for (const flag of ['constructor', 'getter', 'setter', 'start', 'catch_rejections']) {
    if (new RegExp(`(^|[,\\s])${flag}\\b`).test(attrText)) flags.push(flag);
  }
  return { jsName: jsName ? jsName[1] : null, flags };
}

function parseRustFile(text, relPath) {
  const lines = text.split(/\r?\n/);
  const types = new Map();
  const functions = [];
  let owner = null; // type of the #[wasm_bindgen] impl block we are inside
  // Bookkeeping for the coverage guard in parseWasm().
  const stats = { attrs: 0, structs: 0, impls: 0, starts: 0, explicitFns: 0, implicitFns: 0 };

  for (let i = 0; i < lines.length; i += 1) {
    const attr = lines[i].match(ATTR);
    if (!attr && owner && FN.test(lines[i])) {
      // `pub fn` inside an annotated impl block: exported without its own attribute.
      const name = lines[i].match(FN)[1];
      const { params, returns, takesSelf } = parseParams(readSignature(lines, i));
      types.get(owner).members.push({
        name,
        jsName: name,
        kind: takesSelf ? 'method' : 'static',
        params,
        returns,
        doc: docAbove(lines, i),
        file: relPath,
        line: i + 1,
      });
      stats.implicitFns += 1;
      continue;
    }
    if (attr) {
      stats.attrs += 1;
      const { jsName, flags } = attrFlags((attr[2] || '').trim());
      const { item, itemIndex } = nextItem(lines, i + 1);
      const structMatch = item.match(STRUCT);
      if (structMatch) {
        stats.structs += 1;
        owner = null;
        if (types.has(structMatch[1])) continue;
        types.set(structMatch[1], { name: structMatch[1], doc: docAbove(lines, i), file: relPath, line: itemIndex + 1, members: [] });
        i = itemIndex;
        continue;
      }
      const implMatch = item.match(IMPL);
      if (implMatch) {
        stats.impls += 1;
        owner = implMatch[1];
        if (!types.has(owner)) {
          types.set(owner, { name: owner, doc: docAbove(lines, i), file: relPath, line: itemIndex + 1, members: [] });
        }
        i = itemIndex;
        continue;
      }
      const fnMatch = item.match(FN);
      if (fnMatch) {
        if (flags.includes('start')) {
          stats.starts += 1; // #[wasm_bindgen(start)] lifecycle hook, not callable from JS
          continue;
        }
        stats.explicitFns += 1;
        const signature = readSignature(lines, itemIndex);
        const { params, returns, takesSelf } = parseParams(signature);
        const entry = {
          name: fnMatch[1],
          jsName: jsName || fnMatch[1],
          kind: flags.includes('constructor') ? 'constructor' : flags.includes('getter') ? 'getter' : flags.includes('setter') ? 'setter' : takesSelf ? 'method' : owner ? 'static' : 'function',
          params,
          returns,
          doc: docAbove(lines, i),
          file: relPath,
          line: itemIndex + 1,
        };
        if (owner && types.has(owner)) types.get(owner).members.push(entry);
        else functions.push(entry);
        i = itemIndex;
        continue;
      }
      throw new Error(`${relPath}:${i + 1}: unclassified #[wasm_bindgen] attribute before: ${item.trim().slice(0, 80)}`);
    }
    if (/^\}/.test(lines[i])) owner = null; // top-level `}` closes the impl block
  }
  return { types: [...types.values()], functions, stats };
}

/** First non-attribute, non-doc line at or after `from`. */
function nextItem(lines, from) {
  for (let i = from; i < lines.length; i += 1) {
    const line = lines[i];
    if (!line.trim() || OTHER_ATTR.test(line) || /^\s*\/\/\//.test(line)) continue;
    return { item: line, itemIndex: i };
  }
  return { item: '', itemIndex: from };
}

function rsFiles(dir) {
  return fs
    .readdirSync(dir)
    .filter((name) => name.endsWith('.rs'))
    .sort()
    .map((name) => path.join(dir, name));
}

function parseWasm(crateDir) {
  const types = [];
  const functions = [];
  const stats = { attrs: 0, structs: 0, impls: 0, starts: 0, explicitFns: 0, implicitFns: 0 };
  const files = rsFiles(path.join(repoRoot, crateDir, 'src'));
  for (const file of files) {
    const relPath = path.relative(repoRoot, file).split(path.sep).join('/');
    const parsed = parseRustFile(fs.readFileSync(file, 'utf8'), relPath);
    types.push(...parsed.types);
    functions.push(...parsed.functions);
    for (const key of Object.keys(stats)) stats[key] += parsed.stats[key];
  }
  // Coverage guard: every `#[wasm_bindgen…]` occurrence in the sources must be
  // accounted for, otherwise the surface would silently miss exports.
  const rawCount = files
    .map((file) => (fs.readFileSync(file, 'utf8').match(/#\[wasm_bindgen/g) || []).length)
    .reduce((a, b) => a + b, 0);
  if (rawCount !== stats.attrs) {
    throw new Error(`${crateDir}: found ${rawCount} #[wasm_bindgen…] occurrences but classified ${stats.attrs}`);
  }
  const accounted = stats.structs + stats.impls + stats.starts + stats.explicitFns;
  if (stats.attrs !== accounted) {
    throw new Error(`${crateDir}: ${stats.attrs} attributes but only ${accounted} accounted for (${JSON.stringify(stats)})`);
  }
  const members = types.reduce((n, t) => n + t.members.length, 0);
  if (members + functions.length !== stats.explicitFns + stats.implicitFns) {
    throw new Error(`${crateDir}: recorded ${members + functions.length} callables but parsed ${stats.explicitFns + stats.implicitFns}`);
  }
  return {
    source: `${crateDir}/src`,
    totals: {
      types: types.length,
      members,
      functions: functions.length,
      attributes: stats.attrs,
      startHooks: stats.starts,
    },
    types,
    functions,
  };
}

/** Names re-exported by an entry file (`export { A, B as C } from …`, `export * from`). */
function parseTsEntry(relPath) {
  const text = fs.readFileSync(path.join(repoRoot, relPath), 'utf8');
  const names = [];
  const body = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
  const re = /export\s+(type\s+)?\{([^}]*)\}\s*from\s*['"]([^'"]+)['"]/g;
  let match;
  while ((match = re.exec(body))) {
    const kind = match[1] ? 'type' : 'value';
    for (const part of match[2].split(',')) {
      const name = part.trim().split(/\s+as\s+/).pop().trim();
      if (name) names.push({ name, kind, exportedAs: part.trim().split(/\s+as\s+/)[0].trim(), from: match[3], file: relPath });
    }
  }
  const star = /export\s+\*\s*from\s*['"]([^'"]+)['"]/g;
  while ((match = star.exec(body))) names.push({ name: '*', kind: 're-export', from: match[1], file: relPath });
  // Locally declared exports (`export function/class/const/interface/type`).
  const local = /export\s+(?:(type|interface|function|class|const|let)\s+)([A-Za-z_$][\w$]*)/g;
  while ((match = local.exec(body))) {
    const declaration = match[1];
    names.push({
      name: match[2],
      kind: declaration === 'type' || declaration === 'interface' ? 'type' : 'value',
      exportedAs: match[2],
      from: relPath,
      file: relPath,
    });
  }
  return names;
}

function walk(dir) {
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => (entry.isDirectory() ? walk(path.join(dir, entry.name)) : [path.join(dir, entry.name)]));
}

function parseTsDeclarations(dirs) {
  const decls = [];
  for (const dir of dirs) {
    for (const file of walk(path.join(repoRoot, dir)).filter((f) => f.endsWith('.ts') && !f.endsWith('.d.ts')).sort()) {
      const relPath = path.relative(repoRoot, file).split(path.sep).join('/');
      const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
      for (let i = 0; i < lines.length; i += 1) {
        const match = lines[i].match(new RegExp(`^\\s*export\\s+${EXPORT_TYPE.source.slice(1)}`));
        if (!match) continue;
        let signature = lines[i].trim();
        if (!/[{;]\s*$/.test(signature) && i + 1 < lines.length) signature += ` ${lines[i + 1].trim()}`;
        decls.push({
          name: match[2],
          kind: match[1].replace('function*', 'generator-function'),
          signature: signature.replace(/\{\s*$/, '').replace(/;\s*$/, '').trim(),
          doc: docAbove(lines, i),
          file: relPath,
          line: i + 1,
        });
      }
    }
  }
  return decls;
}

function parsePhp() {
  const methods = [];
  const phpDir = path.join(repoRoot, 'php', 'src');
  for (const file of walk(phpDir).filter((f) => f.endsWith('.php')).sort()) {
    const relPath = path.relative(repoRoot, file).split(path.sep).join('/');
    const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
    let className = null;
    for (let i = 0; i < lines.length; i += 1) {
      const classMatch = lines[i].match(/^\s*(?:abstract\s+|final\s+)?class\s+([A-Za-z_][A-Za-z0-9_]*)/);
      if (classMatch) {
        className = classMatch[1];
        continue;
      }
      const fnMatch = lines[i].match(/^\s*public\s+(static\s+)?function\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)/);
      if (fnMatch) {
        const returns = (lines[i].match(/\)\s*:\s*([?A-Za-z\\|]+)\s*(?:\{|$)/) || [])[1] || '';
        methods.push({
          class: className,
          name: fnMatch[2],
          kind: fnMatch[1] ? 'static' : fnMatch[2] === '__construct' ? 'constructor' : 'method',
          params: fnMatch[3].split(',').map((p) => p.trim()).filter(Boolean),
          returns: returns.trim(),
          doc: docAbove(lines, i).replace(/^\s*\*\s?/gm, ''),
          file: relPath,
          line: i + 1,
        });
      }
    }
  }
  return methods;
}

function build() {
  const wasm = parseWasm('crates/boxengine-wasm');
  const gameplay = parseWasm('crates/boxengine-gameplay-wasm');
  const js = [
    'js/src/index.ts',
    'js/src/compat/index.ts',
    'js/src/game/index.ts',
    'js/src/react/index.ts',
    'js/src/vue/index.ts',
    'js/src/cli/index.ts',
  ].flatMap(parseTsEntry);
  const node = parseTsDeclarations(['js/src/sdk', 'js/src/node']);
  const php = parsePhp();
  return {
    schemaVersion: 1,
    generatedBy: 'tools/build-api-surface.mjs',
    note: 'Machine-readable inventory of what RustWASM exposes. Presence here says nothing about verification: pair it with capability-matrix.json (status) and demo-manifest.json (truth badge).',
    totals: {
      wasmMembers: wasm.totals.members,
      wasmFunctions: wasm.totals.functions,
      gameplayMembers: gameplay.totals.members,
      gameplayFunctions: gameplay.totals.functions,
      jsExports: js.length,
      nodeDeclarations: node.length,
      phpMethods: php.length,
    },
    surfaces: { wasm, gameplay, js, node, php },
  };
}

const surface = build();
const text = `${JSON.stringify(surface, null, 2)}\n`;
if (process.argv.includes('--check')) {
  const before = fs.existsSync(outFile) ? fs.readFileSync(outFile, 'utf8') : '';
  if (before !== text) {
    console.error('FAIL: api-surface.json is stale; run `node tools/build-api-surface.mjs` and commit it');
    process.exit(1);
  }
  console.log('OK: api-surface.json is up to date.');
} else {
  fs.writeFileSync(outFile, text);
}
console.log(
  `api-surface: wasm ${surface.totals.wasmMembers} members + ${surface.totals.wasmFunctions} functions, ` +
    `gameplay ${surface.totals.gameplayMembers} members + ${surface.totals.gameplayFunctions} functions, ` +
    `js ${surface.totals.jsExports} exports, node ${surface.totals.nodeDeclarations} declarations, php ${surface.totals.phpMethods} methods`,
);
