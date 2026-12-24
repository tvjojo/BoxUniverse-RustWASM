<?php

declare(strict_types=1);

/**
 * PHP SDK sample gallery. Generates `examples/php/index.html`, which links to
 * every committed PHP-generated sample page and documents how to start the
 * PHP built-in server.
 *
 * Regenerates:
 *
 *   - examples/php/index.html
 *
 * Usage:
 *   php php/examples/gallery.php
 */

require_once __DIR__ . '/../autoload.php';
require_once __DIR__ . '/basic.php';
require_once __DIR__ . '/boxscene.php';
require_once __DIR__ . '/showcase.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

/**
 * Metadata for every PHP sample page.
 *
 * @return list<array{id: string, title: string, page: string, route: string, source: string, description: string, nodes: int, lights: int, cameras: int}>
 */
function php_sample_catalog(): array
{
    $samples = [
        [
            'id' => 'basic',
            'title' => '基础场景',
            'page' => 'basic.html',
            'route' => '/basic',
            'source' => 'php/examples/basic.php',
            'description' => '地面、台座、立方体、球体、圆柱与两盏灯的基础 .boxscene 场景。',
            'builder' => basic_demo_builder(),
        ],
        [
            'id' => 'boxscene',
            'title' => '完整 .boxscene 样例',
            'page' => 'boxscene.html',
            'route' => '/boxscene',
            'source' => 'php/examples/boxscene.php',
            'description' => '与 Node SDK 完全一致的跨语言基准场景：Group 层级、PBR 材质、阴影与三盏灯。',
            'builder' => boxscene_demo_builder(),
        ],
        [
            'id' => 'showcase',
            'title' => 'Showcase 旋转展台',
            'page' => 'showcase.html',
            'route' => '/showcase',
            'source' => 'php/examples/showcase.php',
            'description' => '全部六种图元、PBR 材质、三盏灯，以及 PHP 注入的内联旋转动画脚本。',
            'builder' => showcase_demo_builder(),
        ],
    ];

    return array_map(static function (array $sample): array {
        /** @var SceneBuilder $builder */
        $builder = $sample['builder'];
        $document = $builder->buildValidated();
        unset($sample['builder']);
        $sample['nodes'] = count($document['scene']['nodes']);
        $sample['lights'] = count($document['scene']['lights']);
        $sample['cameras'] = count($document['scene']['cameras']);
        return $sample;
    }, $samples);
}

function php_gallery_html(): string
{
    $samples = php_sample_catalog();
    $cards = '';
    foreach ($samples as $sample) {
        $title = htmlspecialchars($sample['title'], ENT_QUOTES);
        $page = htmlspecialchars($sample['page'], ENT_QUOTES);
        $route = htmlspecialchars($sample['route'], ENT_QUOTES);
        $source = htmlspecialchars($sample['source'], ENT_QUOTES);
        $description = htmlspecialchars($sample['description'], ENT_QUOTES);
        $cards .= <<<HTML
    <article class="card">
      <h2><a href="{$page}">{$title}</a></h2>
      <p>{$description}</p>
      <dl>
        <div><dt>页面</dt><dd><code>examples/php/{$page}</code></dd></div>
        <div><dt>动态路由</dt><dd><code>{$route}</code></dd></div>
        <div><dt>生成器</dt><dd><code>{$source}</code></dd></div>
        <div><dt>场景规模</dt><dd>{$sample['nodes']} 节点 · {$sample['lights']} 灯 · {$sample['cameras']} 相机</dd></div>
      </dl>
      <a class="open" href="{$page}">打开样例 →</a>
    </article>

HTML;
    }

    $count = count($samples);

    return <<<HTML
<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta name="generator" content="boxengine-php/1.0" />
<meta name="boxengine-gallery" content="php-samples" />
<title>BoxEngine PHP SDK · 样例画廊</title>
<link rel="icon" href="data:," />
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  body { margin: 0; min-height: 100vh; padding: 48px 24px 64px;
    background: radial-gradient(1200px 600px at 20% -10%, #16233d 0%, #05070c 62%);
    color: #dbe6fb; font: 15px/1.65 system-ui, -apple-system, "Segoe UI", sans-serif; }
  main { max-width: 1040px; margin: 0 auto; }
  header { margin-bottom: 32px; }
  .eyebrow { color: #6ea8ff; font: 600 12px/1.4 ui-monospace, monospace; letter-spacing: .12em;
    text-transform: uppercase; }
  h1 { margin: 8px 0 12px; font-size: clamp(28px, 4vw, 42px); line-height: 1.15; }
  .lead { max-width: 760px; color: #9fb2d4; margin: 0; }
  .start { margin-top: 22px; padding: 16px 18px; border: 1px solid #23324f; border-radius: 12px;
    background: rgba(10, 17, 31, .78); }
  .start strong { display: block; margin-bottom: 8px; color: #e8f0ff; }
  pre { margin: 0; overflow-x: auto; color: #b9d4ff; font: 13px/1.65 ui-monospace, SFMono-Regular, Consolas, monospace; }
  .grid { display: grid; gap: 18px; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); }
  .card { display: flex; flex-direction: column; padding: 20px; border: 1px solid #22304b;
    border-radius: 14px; background: rgba(12, 19, 34, .88); }
  .card h2 { margin: 0 0 8px; font-size: 19px; }
  .card h2 a { color: #eef4ff; text-decoration: none; }
  .card h2 a:hover { color: #7eb2ff; }
  .card p { margin: 0 0 14px; color: #9fb2d4; font-size: 14px; }
  dl { margin: 0 0 18px; display: grid; gap: 6px; font-size: 13px; }
  dl div { display: grid; grid-template-columns: 72px 1fr; gap: 8px; }
  dt { color: #7086ae; }
  dd { margin: 0; color: #c7d8f7; overflow-wrap: anywhere; }
  code { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12.5px; }
  .open { margin-top: auto; align-self: flex-start; padding: 8px 13px; border-radius: 8px;
    background: #2d6cdf; color: #fff; text-decoration: none; font-weight: 600; font-size: 13px; }
  .open:hover { background: #3f7ff2; }
  footer { margin-top: 34px; color: #7086ae; font-size: 13px; }
  footer code { color: #a9c4ee; }
</style>
</head>
<body>
<main>
  <header>
    <div class="eyebrow">BoxEngine PHP SDK</div>
    <h1>PHP 生成样例画廊</h1>
    <p class="lead">以下 {$count} 个样例页全部由 PHP 服务端使用 <code>SceneBuilder</code> 构建 .boxscene v1，再由
    浏览器中的 Rust/WASM WebGL2 内核完成渲染。页面是提交到仓库的确定性产物，可同时通过动态路由或静态文件访问。</p>
    <div class="start">
      <strong>启动方式（在仓库根目录执行）</strong>
      <pre>php -S 127.0.0.1:8080 php/examples/router.php   # 动态路由：/ /basic /boxscene /showcase /health /samples.json
php -S 127.0.0.1:8000                         # 静态文件：/examples/php/index.html</pre>
    </div>
  </header>

  <section class="grid" aria-label="PHP 样例">
{$cards}  </section>

  <footer>
    重新生成全部页面：<code>php php/examples/basic.php &amp;&amp; php php/examples/boxscene.php &amp;&amp;
    php php/examples/showcase.php &amp;&amp; php php/examples/gallery.php</code> ·
    校验：<code>php php/tests/run.php</code>
  </footer>
</main>
</body>
</html>
HTML;
}

// CLI: regenerate the committed gallery page.
if (PHP_SAPI === 'cli' && isset($argv[0]) && realpath($argv[0]) === __FILE__) {
    $root = dirname(__DIR__, 2);
    $pagePath = $root . '/examples/php/index.html';
    file_put_contents($pagePath, php_gallery_html());
    printf("php gallery: %d sample(s)\n", count(php_sample_catalog()));
    echo '  examples/php/index.html' . "\n";
}
