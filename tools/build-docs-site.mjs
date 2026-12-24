#!/usr/bin/env node
/**
 * Static documentation site generator (P5-1).
 *
 * Renders every Markdown page under `docs/` plus README/CHANGELOG with marked,
 * rewrites relative links to the generated pages (falling back to GitHub for
 * non-document files), and adds data-driven pages for the capability matrix,
 * demo manifest and API surface.
 *
 * Output: `dist-docs/` (open `dist-docs/index.html` through the repo server).
 */

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const docsDir = path.join(repoRoot, 'docs');
const outDir = path.join(repoRoot, 'dist-docs');
const jsRoot = path.join(repoRoot, 'js');
const REPO = 'https://github.com/boxuniverse/BoxUniverse-RustWASM';
const BLOB = `${REPO}/blob/main`;
const RAW = `https://raw.githubusercontent.com/boxuniverse/BoxUniverse-RustWASM/main`;

const requireFromJs = createRequire(path.join(jsRoot, 'package.json'));
const markedEntry = requireFromJs.resolve('marked');
const { marked } = await import(pathToFileURL(markedEntry).href);

const posix = (value) => value.split(path.sep).join('/');
const relPath = (from, to) => posix(path.relative(path.dirname(from), to)) || path.posix.basename(to);

function walk(dir, extension) {
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) return walk(full, extension);
      return entry.isFile() && entry.name.toLowerCase().endsWith(extension) ? [full] : [];
    })
    .sort();
}

function escapeHtml(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

function stripTags(value) {
  return value
    .replace(/<[^>]*>/g, '')
    .replace(/&[a-z#0-9]+;/gi, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function slugify(value) {
  return (
    stripTags(value)
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, '-')
      .replace(/^-+|-+$/g, '') || 'section'
  );
}

function humanTitle(source) {
  const base = path.posix.basename(source, '.md');
  return base.replace(/[-_]+/g, ' ').replace(/^\d+\s*/, '');
}

function collectPages() {
  const pages = [
    { source: 'README.md', out: 'index.html', title: 'BoxEngine', group: 'Overview' },
  ];
  const changelog = path.join(repoRoot, 'CHANGELOG.md');
  if (fs.existsSync(changelog)) {
    pages.push({
      source: 'CHANGELOG.md',
      out: 'CHANGELOG.html',
      title: 'Changelog',
      group: 'Project',
    });
  }
  for (const file of walk(docsDir, '.md')) {
    const source = posix(path.relative(repoRoot, file));
    const group = source.startsWith('docs/adr/')
      ? 'ADRs'
      : source.startsWith('docs/plan/')
        ? 'Plans'
        : source.startsWith('docs/analysis/')
          ? 'Analysis'
          : source.startsWith('docs/spikes/')
            ? 'Spikes'
            : 'Guides';
    pages.push({
      source,
      out: source.replace(/\.md$/i, '.html'),
      title: humanTitle(source),
      group,
    });
  }
  return pages;
}

const pages = collectPages();
const sourceToOut = new Map(pages.map((page) => [page.source, page.out]));

function rewriteUrl(url, sourceRel, outRel, mode) {
  const value = url.trim();
  if (!value || value.startsWith('#') || value.startsWith('//') || value.startsWith('/')) return url;
  if (/^[a-z][a-z0-9+.-]*:/i.test(value)) return url;

  const [pathPart, hash = ''] = value.split('#', 2);
  if (!pathPart) return value;
  let decoded = pathPart;
  try {
    decoded = decodeURIComponent(pathPart);
  } catch {
    // keep the raw path
  }
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(sourceRel), decoded));
  const known = sourceToOut.get(resolved);
  if (known) {
    const relative = relPath(outRel, known);
    return hash ? `${relative}#${hash}` : relative;
  }
  const disk = path.join(repoRoot, resolved);
  if (fs.existsSync(disk)) {
    const suffix = hash ? `#${hash}` : '';
    if (mode === 'src' || !resolved.toLowerCase().endsWith('.md')) {
      return `${RAW}/${resolved}${suffix}`;
    }
    return `${BLOB}/${resolved}${suffix}`;
  }
  // Unknown relative link: point at the repository so it is at least browsable.
  return `${BLOB}/${resolved}${hash ? `#${hash}` : ''}`;
}

function renderMarkdown(page, sourceSet) {
  const text = fs.readFileSync(path.join(repoRoot, page.source), 'utf8');
  let html = marked.parse(text, { gfm: true });
  const headings = [];
  const used = new Map();
  html = html.replace(/<h([1-4])>([\s\S]*?)<\/h\1>/g, (_match, level, inner) => {
    const base = slugify(inner);
    const count = used.get(base) ?? 0;
    used.set(base, count + 1);
    const id = count === 0 ? base : `${base}-${count + 1}`;
    headings.push({ level: Number(level), id, text: stripTags(inner) });
    return `<h${level} id="${id}">${inner}</h${level}>`;
  });

  html = html.replace(/(href|src)=(["'])(.*?)\2/g, (_match, attribute, quote, url) => {
    return `${attribute}=${quote}${rewriteUrl(url, page.source, page.out, attribute)}${quote}`;
  });

  const firstHeading = headings.find((heading) => heading.level === 1);
  if (firstHeading) page.title = firstHeading.text;
  return { html, headings };
}

function tocHtml(headings) {
  const items = headings.filter((heading) => heading.level === 2 || heading.level === 3);
  if (items.length === 0) return '';
  return `<aside class="toc"><strong>On this page</strong><ul>${items
    .map(
      (heading) =>
        `<li class="toc-${heading.level}"><a href="#${heading.id}">${escapeHtml(heading.text)}</a></li>`,
    )
    .join('')}</ul></aside>`;
}

const GENERATED_LINKS = new Set(['matrix.html', 'api-surface.html', 'demos.html', 'docs-index.html']);
const TOP_LINKS = [
  ['index.html', 'Overview'],
  ['docs/QUICKSTART.html', 'Quickstart'],
  ['docs/TUTORIAL.html', 'Tutorial'],
  ['docs/API.html', 'API'],
  ['docs/BOXSCENE.html', 'Scene format'],
  ['docs/CAPABILITIES.html', 'Capabilities'],
  ['matrix.html', 'Capability matrix'],
  ['api-surface.html', 'API surface'],
  ['demos.html', 'Demos'],
  ['docs-index.html', 'All docs'],
  ['CHANGELOG.html', 'Changelog'],
].filter(([out]) => {
  if (out === 'CHANGELOG.html') return fs.existsSync(path.join(repoRoot, 'CHANGELOG.md'));
  if (GENERATED_LINKS.has(out)) return true;
  return pages.some((page) => page.out === out);
});

function shell(page, article, headings = []) {
  const css = `${relPath(page.out, 'assets/docs.css')}`;
  const js = `${relPath(page.out, 'assets/docs.js')}`;
  const home = relPath(page.out, 'index.html');
  const nav = TOP_LINKS.map(([out, label]) => {
    const active = out === page.out ? ' class="active"' : '';
    return `<a href="${relPath(page.out, out)}"${active}>${escapeHtml(label)}</a>`;
  }).join('\n        ');
  const breadcrumb =
    page.out === 'index.html'
      ? ''
      : `<div class="breadcrumb"><a href="${home}">Docs</a><span>/</span><span>${escapeHtml(page.source)}</span></div>`;
  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${escapeHtml(page.title)} · BoxEngine Docs</title>
<link rel="icon" href="data:," />
<link rel="stylesheet" href="${css}" />
</head>
<body>
<header class="topbar">
  <a class="brand" href="${home}">BoxEngine <span>Docs</span></a>
  <input id="nav-search" type="search" placeholder="Filter navigation…" aria-label="Filter navigation" />
  <a class="github" href="${REPO}">GitHub</a>
</header>
<div class="layout">
  <nav id="nav" aria-label="Documentation navigation">
        ${nav}
  </nav>
  <main class="content">
    ${breadcrumb}
    <article>
${article}
    </article>
    <footer>Generated from the repository Markdown by <code>tools/build-docs-site.mjs</code>.</footer>
  </main>
  ${tocHtml(headings)}
</div>
<script src="${js}"></script>
</body>
</html>
`;
}

function badge(status) {
  return `<span class="badge ${escapeHtml(status)}">${escapeHtml(status)}</span>`;
}

function evidenceLinks(evidence = []) {
  return evidence
    .map((item) => {
      const ref = String(item.ref ?? '');
      const href = ref.startsWith('examples/') ? `../${ref}` : `${BLOB}/${ref}`;
      return `<a class="evidence" href="${href}">${escapeHtml(item.type)}: ${escapeHtml(ref)}</a>`;
    })
    .join('<br />');
}

function matrixPage() {
  const matrix = JSON.parse(fs.readFileSync(path.join(repoRoot, 'capability-matrix.json'), 'utf8'));
  const total = matrix.capabilities.length;
  const real = matrix.capabilities.filter((entry) => entry.status === 'real').length;
  const rows = matrix.capabilities
    .slice()
    .sort((a, b) => a.id.localeCompare(b.id))
    .map(
      (entry) => `<tr data-status="${escapeHtml(entry.status)}" data-search="${escapeHtml(
        `${entry.id} ${entry.title}`.toLowerCase(),
      )}">
<td><code>${escapeHtml(entry.id)}</code></td>
<td>${escapeHtml(entry.title)}</td>
<td>${badge(entry.status)}</td>
<td>${evidenceLinks(entry.evidence)}</td>
</tr>`,
    )
    .join('\n');
  const page = { source: 'capability-matrix.json', out: 'matrix.html', title: 'Capability matrix', group: 'Project' };
  return {
    page,
    html: shell(
      page,
      `<h1>Capability matrix</h1>
<p>${total} capabilities · <strong>${real}</strong> real · generated from <code>capability-matrix.json</code>.</p>
<div class="filters">
  <input id="filter" type="search" placeholder="Filter capabilities…" />
  <select id="status"><option value="">All statuses</option><option>real</option><option>partial</option><option>none</option></select>
</div>
<table class="filterable"><thead><tr><th>ID</th><th>Capability</th><th>Status</th><th>Evidence</th></tr></thead><tbody>
${rows}
</tbody></table>`,
    ),
  };
}

function demosPage() {
  const manifest = JSON.parse(fs.readFileSync(path.join(repoRoot, 'demo-manifest.json'), 'utf8'));
  const rows = manifest.pages
    .map(
      (entry) => `<tr data-status="${escapeHtml(entry.status)}" data-search="${escapeHtml(
        `${entry.path} ${entry.renderer} ${entry.status}`.toLowerCase(),
      )}">
<td><a href="../${escapeHtml(entry.path)}">${escapeHtml(entry.path)}</a></td>
<td>${badge(entry.status)}</td>
<td>${escapeHtml(entry.renderer)}</td>
<td>${(entry.bytes / 1024).toFixed(1)} KB</td>
</tr>`,
    )
    .join('\n');
  const page = { source: 'demo-manifest.json', out: 'demos.html', title: 'Demos', group: 'Project' };
  return {
    page,
    html: shell(
      page,
      `<h1>Demos</h1>
<p>${manifest.totals.pages} pages · ${manifest.totals.demos} demos · ${manifest.totals.real} verified real. Links open the repository demo pages.</p>
<div class="filters">
  <input id="filter" type="search" placeholder="Filter demos…" />
  <select id="status"><option value="">All statuses</option><option>real</option><option>partial</option><option>canvas2d</option><option>broken</option><option>ui-mock</option><option>legacy</option></select>
</div>
<table class="filterable"><thead><tr><th>Page</th><th>Status</th><th>Renderer</th><th>Size</th></tr></thead><tbody>
${rows}
</tbody></table>`,
    ),
  };
}

function signature(entry) {
  if (Array.isArray(entry.params) && entry.params.length > 0) {
    const params = entry.params
      .map((param) => (typeof param === 'string' ? param : `${param.name}: ${param.type}`))
      .join(', ');
    return `${entry.name}(${params})${entry.returns ? ` → ${entry.returns}` : ''}`;
  }
  if (typeof entry.signature === 'string' && entry.signature.length > 0) return entry.signature;
  return entry.name;
}

function apiRows(entries) {
  return entries
    .map(
      (entry) => `<tr data-search="${escapeHtml(
        `${entry.name} ${entry.jsName ?? ''} ${entry.kind ?? ''} ${entry.file ?? ''}`.toLowerCase(),
      )}">
<td><code>${escapeHtml(
        `${entry.class ? `${entry.class}::` : ''}${entry.jsName ?? entry.name}`,
      )}</code></td>
<td>${escapeHtml(entry.kind ?? '')}</td>
<td><code>${escapeHtml(signature(entry))}</code></td>
<td><a href="${BLOB}/${escapeHtml(entry.file ?? '')}#L${entry.line ?? 1}">${escapeHtml(
        entry.file ?? '',
      )}:${entry.line ?? ''}</a></td>
</tr>`,
    )
    .join('\n');
}

function apiSurfacePage() {
  const surface = JSON.parse(fs.readFileSync(path.join(repoRoot, 'api-surface.json'), 'utf8'));
  const totals = surface.totals;
  const wasmTypes = surface.surfaces.wasm.types
    .map(
      (type) => `<h3 id="${slugify(type.name)}">${escapeHtml(type.name)}</h3>
<p>${escapeHtml(type.doc ?? '')} · <a href="${BLOB}/${escapeHtml(type.file)}#L${type.line}">${escapeHtml(
        type.file,
      )}:${type.line}</a></p>
<table class="filterable"><thead><tr><th>Name</th><th>Kind</th><th>Signature</th><th>Source</th></tr></thead><tbody>
${apiRows(type.members ?? [])}
</tbody></table>`,
    )
    .join('\n');
  const gameplayTypes = surface.surfaces.gameplay.types
    .map(
      (type) => `<h3 id="${slugify(type.name)}">${escapeHtml(type.name)}</h3>
<p>${escapeHtml(type.doc ?? '')}</p>
<table class="filterable"><thead><tr><th>Name</th><th>Kind</th><th>Signature</th><th>Source</th></tr></thead><tbody>
${apiRows(type.members ?? [])}
</tbody></table>`,
    )
    .join('\n');
  const flat = (entries) =>
    `<table class="filterable"><thead><tr><th>Name</th><th>Kind</th><th>Signature</th><th>Source</th></tr></thead><tbody>
${apiRows(entries)}
</tbody></table>`;
  const page = { source: 'api-surface.json', out: 'api-surface.html', title: 'API surface', group: 'Reference' };
  return {
    page,
    html: shell(
      page,
      `<h1>API surface</h1>
<p>Machine-readable inventory: <strong>${totals.wasmMembers}</strong> wasm members,
<strong>${totals.gameplayMembers}</strong> gameplay members, <strong>${totals.jsExports}</strong> JS exports,
<strong>${totals.nodeDeclarations}</strong> Node declarations, <strong>${totals.phpMethods}</strong> PHP methods.</p>
<p class="note">Presence here says nothing about verification; pair it with the capability matrix and demo manifest.</p>
<div class="filters"><input id="filter" type="search" placeholder="Filter the API…" /></div>
<h2 id="wasm">WASM core</h2>
${wasmTypes}
<h3 id="wasm-functions">Free functions</h3>
${flat(surface.surfaces.wasm.functions)}
<h2 id="gameplay">Gameplay package</h2>
${gameplayTypes}
<h3 id="gameplay-functions">Free functions</h3>
${flat(surface.surfaces.gameplay.functions)}
<h2 id="js">JS façade</h2>
${flat(surface.surfaces.js)}
<h2 id="node">Node SDK</h2>
${flat(surface.surfaces.node)}
<h2 id="php">PHP SDK</h2>
${flat(surface.surfaces.php)}`,
    ),
  };
}

function docsIndexPage(allPages) {
  const groups = new Map();
  for (const entry of allPages.filter((item) => item.out !== 'docs-index.html')) {
    const group = entry.group ?? 'Guides';
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(entry);
  }
  const sections = [...groups.entries()]
    .map(
      ([group, entries]) => `<h2>${escapeHtml(group)}</h2>
<ul class="page-list">
${entries
  .sort((a, b) => a.title.localeCompare(b.title))
  .map(
    (entry) =>
      `<li><a href="${relPath('docs-index.html', entry.out)}">${escapeHtml(entry.title)}</a> <code>${escapeHtml(
        entry.source,
      )}</code></li>`,
  )
  .join('\n')}
</ul>`,
    )
    .join('\n');
  const page = { source: 'docs index', out: 'docs-index.html', title: 'All documentation' };
  return { page, html: shell(page, `<h1>All documentation</h1>${sections}`) };
}

const rendered = [];
for (const page of pages) {
  const { html, headings } = renderMarkdown(page, new Set(sourceToOut.keys()));
  rendered.push({ page, html: shell(page, html, headings) });
}
const generated = [matrixPage(), demosPage(), apiSurfacePage()];
const allPageMeta = [...rendered.map((item) => item.page), ...generated.map((item) => item.page)];
const indexPage = docsIndexPage(allPageMeta);
rendered.push(...generated, indexPage);

fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(path.join(outDir, 'assets'), { recursive: true });

for (const { page, html } of rendered) {
  const target = path.join(outDir, page.out);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, html, 'utf8');
}

const CSS = `:root {
  color-scheme: dark;
  --bg: #070b12; --panel: #0d1522; --panel-2: #111b2c; --line: #21324d;
  --text: #d7e3f7; --muted: #8ba0bf; --accent: #6ea0ff; --good: #57d39c;
  --warn: #ffce6a; --bad: #ff7b7b; --code: #0a111d;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
body { margin: 0; background: var(--bg); color: var(--text);
  font: 15px/1.65 system-ui, -apple-system, "Segoe UI", sans-serif; }
a { color: var(--accent); text-decoration: none; }
a:hover { text-decoration: underline; }
code, pre { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
code { background: var(--code); border: 1px solid var(--line); border-radius: 4px;
  padding: .1em .35em; font-size: .92em; }
pre { background: var(--code); border: 1px solid var(--line); border-radius: 8px;
  padding: 14px 16px; overflow: auto; }
pre code { border: 0; padding: 0; background: none; }
.topbar { position: sticky; top: 0; z-index: 20; display: flex; align-items: center;
  gap: 18px; padding: 10px 20px; background: rgba(7,11,18,.92);
  border-bottom: 1px solid var(--line); backdrop-filter: blur(10px); }
.brand { color: var(--text); font-weight: 700; letter-spacing: .2px; }
.brand span { color: var(--muted); font-weight: 400; }
#nav-search { margin-left: auto; width: min(320px, 40vw); padding: 7px 10px;
  background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 7px; }
.github { color: var(--muted); }
.layout { display: grid; grid-template-columns: 230px minmax(0, 1fr) 210px;
  gap: 28px; max-width: 1500px; margin: 0 auto; padding: 24px 20px 60px; }
nav#nav { position: sticky; top: 62px; align-self: start; display: flex;
  flex-direction: column; gap: 2px; font-size: 14px; }
nav#nav a { color: var(--muted); padding: 6px 9px; border-radius: 6px; }
nav#nav a:hover { background: var(--panel); color: var(--text); text-decoration: none; }
nav#nav a.active { background: var(--panel-2); color: var(--text); }
.content { min-width: 0; }
.breadcrumb { color: var(--muted); font-size: 12px; margin-bottom: 10px;
  display: flex; gap: 6px; }
article h1 { font-size: 30px; line-height: 1.2; margin: 0 0 18px; }
article h2 { font-size: 22px; margin: 34px 0 12px; padding-top: 6px; border-top: 1px solid var(--line); }
article h3 { font-size: 17px; margin: 26px 0 10px; }
article h4 { font-size: 15px; margin: 20px 0 8px; }
article p, article li { color: #c4d3ea; }
article table { width: 100%; border-collapse: collapse; margin: 14px 0 20px;
  display: block; overflow-x: auto; }
article th, article td { border: 1px solid var(--line); padding: 7px 9px; text-align: left;
  vertical-align: top; font-size: 13.5px; }
article th { background: var(--panel-2); }
article blockquote { margin: 16px 0; padding: 8px 14px; border-left: 3px solid var(--accent);
  background: var(--panel); color: var(--muted); }
article img { max-width: 100%; }
aside.toc { position: sticky; top: 62px; align-self: start; font-size: 12.5px; color: var(--muted); }
aside.toc ul { list-style: none; padding: 0; margin: 8px 0; }
aside.toc li { margin: 4px 0; }
aside.toc .toc-3 { padding-left: 12px; }
aside.toc a { color: var(--muted); }
.badge { display: inline-block; padding: 1px 7px; border-radius: 999px; font-size: 11px;
  border: 1px solid var(--line); white-space: nowrap; }
.badge.real { color: var(--good); border-color: #276b52; }
.badge.partial { color: var(--warn); border-color: #6d5a25; }
.badge.none, .badge.broken { color: var(--bad); border-color: #6d2f2f; }
.badge.canvas2d { color: #9ec3ff; border-color: #2f4d78; }
.badge.ui-mock, .badge.legacy { color: var(--muted); }
.filters { display: flex; gap: 10px; flex-wrap: wrap; margin: 12px 0; }
.filters input, .filters select { padding: 7px 10px; background: var(--panel);
  color: var(--text); border: 1px solid var(--line); border-radius: 7px; }
.filters input { min-width: 260px; }
.evidence { font-size: 12px; }
.note { color: var(--muted); font-size: 13px; }
.page-list { columns: 2; gap: 24px; padding-left: 18px; }
.page-list code { font-size: 11px; color: var(--muted); }
footer { margin-top: 40px; color: var(--muted); font-size: 12px; border-top: 1px solid var(--line); padding-top: 14px; }
@media (max-width: 1100px) {
  .layout { grid-template-columns: 210px minmax(0, 1fr); }
  aside.toc { display: none; }
}
@media (max-width: 760px) {
  .layout { grid-template-columns: 1fr; padding: 16px 14px 50px; }
  nav#nav { position: static; flex-direction: row; flex-wrap: wrap; }
  .page-list { columns: 1; }
}
`;
const JS = `(() => {
  const navSearch = document.getElementById('nav-search');
  if (navSearch) {
    navSearch.addEventListener('input', () => {
      const query = navSearch.value.trim().toLowerCase();
      document.querySelectorAll('#nav a').forEach((link) => {
        link.hidden = query.length > 0 && !link.textContent.toLowerCase().includes(query);
      });
    });
  }
  const filter = document.getElementById('filter');
  const status = document.getElementById('status');
  if (!filter && !status) return;
  const rows = Array.from(document.querySelectorAll('tbody tr[data-search]'));
  const apply = () => {
    const query = (filter?.value ?? '').trim().toLowerCase();
    const wanted = status?.value ?? '';
    let visible = 0;
    for (const row of rows) {
      const okQuery = query.length === 0 || (row.dataset.search ?? '').includes(query);
      const okStatus = wanted.length === 0 || row.dataset.status === wanted;
      row.hidden = !(okQuery && okStatus);
      if (!row.hidden) visible += 1;
    }
    document.documentElement.dataset.visibleRows = String(visible);
  };
  filter?.addEventListener('input', apply);
  status?.addEventListener('change', apply);
  apply();
})();
`;
fs.writeFileSync(path.join(outDir, 'assets', 'docs.css'), CSS, 'utf8');
fs.writeFileSync(path.join(outDir, 'assets', 'docs.js'), JS, 'utf8');

console.log(
  `docs-site: ${rendered.length} pages -> ${path.relative(repoRoot, outDir)} ` +
    `(sources: ${pages.length}, generated: ${generated.length + 1})`,
);
