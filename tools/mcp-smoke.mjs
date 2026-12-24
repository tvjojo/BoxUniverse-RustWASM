#!/usr/bin/env node
/**
 * MCP 冒烟客户端：用真实子进程跑一遍 MCP 会话（initialize → tools/list → tools/call →
 * resources/read → prompts/get），断言关键字段后打印一行摘要。
 *
 * 用途：CI 与本地「注册进 ZCode 之前先确认 exe 能说话」。不依赖任何 SDK，
 * 只按 MCP 的 stdio 约定（一行一条 JSON-RPC 2.0）手写。
 *
 * 用法：
 *   node tools/mcp-smoke.mjs [--exe <path>] [--verbose]
 * 缺省在 target/release、target/debug 下找 boxengine-mcp（Windows 带 .exe）。
 */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

function findExe(explicit) {
  if (explicit) return explicit;
  const names = process.platform === 'win32' ? ['boxengine-mcp.exe'] : ['boxengine-mcp'];
  for (const profile of ['release', 'debug']) {
    for (const name of names) {
      const candidate = path.join(repoRoot, 'target', profile, name);
      if (fs.existsSync(candidate)) return candidate;
    }
  }
  throw new Error('找不到 boxengine-mcp：先运行 cargo build -p boxengine-mcp --release（或用 --exe 指定）');
}

class Client {
  constructor(exe) {
    this.child = spawn(exe, [], {
      cwd: repoRoot,
      env: { ...process.env, BOXENGINE_ROOT: repoRoot },
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    this.buffer = '';
    this.pending = new Map();
    this.stderr = '';
    this.nextId = 1;
    this.child.stdout.setEncoding('utf8');
    this.child.stdout.on('data', (chunk) => this.onData(chunk));
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', (chunk) => { this.stderr += chunk; });
  }

  onData(chunk) {
    this.buffer += chunk;
    let index;
    while ((index = this.buffer.indexOf('\n')) >= 0) {
      const line = this.buffer.slice(0, index).trim();
      this.buffer = this.buffer.slice(index + 1);
      if (!line) continue;
      let message;
      try {
        message = JSON.parse(line);
      } catch (error) {
        throw new Error(`stdout 出现了非 JSON 内容：${line.slice(0, 200)}（${error.message}）`);
      }
      const waiter = this.pending.get(message.id);
      if (waiter) {
        this.pending.delete(message.id);
        waiter(message);
      }
    }
  }

  request(method, params = {}) {
    const id = this.nextId++;
    const response = new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`超时：${method}`)), 20_000);
      this.pending.set(id, (message) => { clearTimeout(timer); resolve(message); });
    });
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    return response;
  }

  notify(method) {
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method })}\n`);
  }

  async close() {
    this.child.stdin.end();
    const code = await new Promise((resolve) => this.child.on('exit', resolve));
    if (code !== 0) throw new Error(`服务进程退出码 ${code}: ${this.stderr}`);
    return this.stderr;
  }
}

function expect(condition, message) {
  if (!condition) throw new Error(`断言失败：${message}`);
}

const args = process.argv.slice(2);
const option = (name) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : undefined;
};
const verbose = args.includes('--verbose');

const exe = findExe(option('--exe'));
const client = new Client(exe);
const started = Date.now();

const init = await client.request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'mcp-smoke', version: '0' } });
expect(init.result?.serverInfo?.name === 'boxengine-mcp', 'initialize 的 serverInfo.name');
expect(init.result.protocolVersion === '2025-06-18', '协议版本应回显客户端的 2025-06-18');
client.notify('notifications/initialized');

const tools = await client.request('tools/list');
expect(tools.result.tools.length === 15, `工具数应为 15，实际 ${tools.result.tools.length}`);
expect(tools.result.tools.every((t) => t.title && t.annotations?.readOnlyHint === true), '每个工具都要有 title 且标只读');

const overview = await client.request('tools/call', { name: 'engine_overview', arguments: {} });
const overviewPayload = JSON.parse(overview.result.content[0].text);
expect(overview.result.isError === false, 'engine_overview 不应报错');
expect(overviewPayload.data_source === 'live', `数据应来自 live（cwd=${repoRoot}）`);
const totals = overviewPayload.capabilities.totals;
expect(totals.real >= 100, `real 能力应 ≥ 100，实际 ${totals.real}`);

const recipe = await client.request('tools/call', { name: 'game_recipe', arguments: { goal: '第三人称收集 + 无人机巡逻' } });
const recipePayload = JSON.parse(recipe.result.content[0].text);
expect(Array.isArray(recipePayload.matched_recipes) && recipePayload.matched_recipes.length > 0, 'game_recipe 应命中配方');
expect(Array.isArray(recipePayload.not_available), 'game_recipe 应列出缺失项');

const scene = JSON.parse((await client.request('tools/call', { name: 'boxscene_schema', arguments: {} })).result.content[0].text).example;
const validated = await client.request('tools/call', { name: 'boxscene_validate', arguments: { scene } });
const validation = JSON.parse(validated.result.content[0].text);
expect(validation.ok === true && validation.error_count === 0, 'boxscene_schema 的示例应通过校验');

const ports = JSON.parse((await client.request('tools/call', { name: 'reference_ports', arguments: {} })).result.content[0].text);
expect(ports.ported.length >= 7, '移植登记应 ≥ 7 项');
expect(ports.ported.every((p) => ['verified', 'unavailable'].includes(p.upstream.status)), '未定位参考仓时不得声称已比对');

const resources = await client.request('resources/list');
expect(resources.result.resources.length === 11, '资源数应为 11');
const boundaries = await client.request('resources/read', { uri: 'boxengine://boundaries' });
expect(boundaries.result.contents[0].text.includes('玩法包的边界'), '边界资源应含玩法包边界');

const prompts = await client.request('prompts/list');
expect(prompts.result.prompts.length === 5, '提示词数应为 5');
const rendered = await client.request('prompts/get', { name: 'audit-claims', arguments: { claims: '导航网格可用' } });
expect(rendered.result.messages[0].content.text.includes('导航网格可用'), '提示词应带上参数');

const check = JSON.parse((await client.request('tools/call', { name: 'self_check', arguments: {} })).result.content[0].text);
expect(check.protocol_surface.tool_dictionary_complete === true, '工具目录必须覆盖全部工具');
expect(check.data.source === 'live', 'self_check 应报告 live');

const stderr = await client.close();
if (verbose) {
  console.log(JSON.stringify({ capabilities: totals, tools: tools.result.tools.map((t) => t.name), check }, null, 2));
}
if (stderr.trim()) console.log(`stderr: ${stderr.trim()}`);
console.log(
  `OK mcp-smoke: ${exe} — 15 tools / 11 resources / 5 prompts; ` +
    `${totals.real} real capabilities; ${Date.now() - started} ms`,
);