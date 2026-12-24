<?php declare(strict_types=1); ?>
<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BoxEngine WASM 示例中心</title>
<style>
*{margin:0;padding:0;box-sizing:border-box}
body{background:linear-gradient(135deg,#0a0a0f 0%,#1a1a2e 50%,#0a0a14 100%);color:#e0e0e0;font-family:"Segoe UI",system-ui,sans-serif;min-height:100vh}
.header{padding:60px 40px 40px;text-align:center;background:linear-gradient(180deg,rgba(76,175,80,0.1) 0%,transparent 100%)}
.header h1{font-size:48px;background:linear-gradient(135deg,#4CAF50,#2196F3);-webkit-background-clip:text;-webkit-text-fill-color:transparent;background-clip:text;margin-bottom:15px}
.header p{font-size:18px;color:#888;max-width:600px;margin:0 auto}
.stats-bar{display:flex;justify-content:center;gap:40px;padding:20px;margin:20px auto;max-width:800px}
.stat-item{text-align:center}
.stat-item .number{font-size:32px;font-weight:bold;color:#4CAF50}
.stat-item .label{font-size:12px;color:#666;text-transform:uppercase}
.filter-bar{position:sticky;top:0;z-index:100;background:rgba(10,10,20,0.95);backdrop-filter:blur(10px);border-bottom:1px solid rgba(255,255,255,0.1);padding:15px 40px;display:flex;justify-content:center;gap:10px;flex-wrap:wrap}
.filter-btn{padding:8px 20px;border:1px solid rgba(255,255,255,0.2);background:transparent;color:#888;border-radius:20px;cursor:pointer;font-size:14px;transition:all 0.3s}
.filter-btn:hover{background:rgba(255,255,255,0.1);color:#fff}
.filter-btn.active{background:linear-gradient(135deg,#4CAF50,#2196F3);border-color:transparent;color:#fff}
.main-content{max-width:1400px;margin:0 auto;padding:40px}
.category-section{margin-bottom:60px}
.category-header{display:flex;align-items:center;gap:15px;margin-bottom:25px;padding-bottom:15px;border-bottom:1px solid rgba(255,255,255,0.1)}
.category-icon{width:50px;height:50px;border-radius:12px;display:flex;align-items:center;justify-content:center;font-size:24px}
.category-title{font-size:24px;font-weight:600}
.category-count{font-size:14px;color:#666;margin-left:auto}
.examples-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:20px}
.example-card{background:rgba(255,255,255,0.03);border:1px solid rgba(255,255,255,0.08);border-radius:16px;overflow:hidden;transition:all 0.3s ease;cursor:pointer;text-decoration:none;color:inherit;display:block}
.example-card:hover{transform:translateY(-8px);background:rgba(255,255,255,0.06);box-shadow:0 20px 40px rgba(0,0,0,0.3);border-color:rgba(255,255,255,0.15)}
.card-preview{height:180px;background:linear-gradient(135deg,var(--card-color-1) 0%,var(--card-color-2) 100%);display:flex;align-items:center;justify-content:center;position:relative;overflow:hidden}
.card-preview::before{content:"";position:absolute;width:150%;height:150%;background:radial-gradient(circle,rgba(255,255,255,0.1) 0%,transparent 70%);animation:shimmer 3s infinite}
@keyframes shimmer{0%{transform:translateX(-100%) rotate(45deg)}100%{transform:translateX(100%) rotate(45deg)}}
.card-preview .icon{font-size:48px;z-index:1}
.card-content{padding:20px}
.card-tags{display:flex;gap:8px;margin-bottom:12px;flex-wrap:wrap}
.tag{padding:4px 10px;border-radius:4px;font-size:11px;background:rgba(255,255,255,0.1);color:#aaa}
.card-title{font-size:18px;font-weight:600;color:#fff;margin-bottom:8px}
.card-desc{font-size:13px;color:#888;line-height:1.6;margin-bottom:15px}
.card-features{display:flex;flex-wrap:wrap;gap:6px}
.feature{padding:4px 8px;background:rgba(255,255,255,0.05);border-radius:4px;font-size:11px;color:#666}
.card-footer{padding:15px 20px;background:rgba(0,0,0,0.2);display:flex;justify-content:space-between;align-items:center}
.card-link{color:inherit;text-decoration:none;padding:8px 16px;border-radius:6px;background:rgba(255,255,255,0.1);color:#fff;font-size:13px;transition:all 0.3s}
.card-link:hover{background:rgba(255,255,255,0.2)}
.footer{text-align:center;padding:60px 40px;border-top:1px solid rgba(255,255,255,0.1);margin-top:60px}
.footer p{color:#666;font-size:14px}
.footer a{color:#4CAF50;text-decoration:none}
@media(max-width:768px){.header h1{font-size:32px}.stats-bar{gap:20px}.stat-item .number{font-size:24px}.filter-bar{padding:10px 20px}.main-content{padding:20px}.examples-grid{grid-template-columns:1fr}}
</style>
</head>
<body>
<div class="header">
<h1>BoxEngine WASM 示例中心</h1>
<p>探索BoxEngine WASM的强大功能，从基础入门到高级特效，包含119+交互式示例</p>
<div class="stats-bar">
<div class="stat-item"><div class="number">119</div><div class="label">示例总数</div></div>
<div class="stat-item"><div class="number">12</div><div class="label">分类</div></div>
<div class="stat-item"><div class="number">2000+</div><div class="label">功能点</div></div>
</div>
</div>
<div class="filter-bar">
<button class="filter-btn active" data-category="all">全部</button><button class="filter-btn" data-category="basics">基础入门</button>
<button class="filter-btn" data-category="effects">视觉特效</button>
<button class="filter-btn" data-category="animation">动画系统</button>
<button class="filter-btn" data-category="interaction">交互控制</button>
<button class="filter-btn" data-category="physics">物理粒子</button>
<button class="filter-btn" data-category="camera">相机控制</button>
<button class="filter-btn" data-category="scientific">科学模拟</button>
<button class="filter-btn" data-category="dataviz">数据可视化</button>
<button class="filter-btn" data-category="shader">着色器</button>
<button class="filter-btn" data-category="games">游戏</button>
<button class="filter-btn" data-category="apps">应用</button>
<button class="filter-btn" data-category="features">引擎功能</button>
</div>
<div class="main-content">
<div class="category-section" data-category="basics">
<div class="category-header">
<div class="category-icon" style="background:rgba(76,175,80,0.2);color:#4CAF50">📘</div>
<div class="category-title">基础入门</div>
<div class="category-count">10 个示例</div>
</div>
<div class="examples-grid">
<a href="basic.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">📘</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">基础</span></div>
<div class="card-title">基础示例</div>
<div class="card-desc">BoxEngine基础使用，创建场景、相机、物体</div>
<div class="card-features"><span class="feature">场景管理</span><span class="feature">基础渲染</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="webgl2-demo.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🎮</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">WebGL2</span></div>
<div class="card-title">WebGL2演示</div>
<div class="card-desc">WebGL2渲染特性展示</div>
<div class="card-features"><span class="feature">WebGL2</span><span class="feature">现代渲染</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="webgpu.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">⚡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">WebGPU</span></div>
<div class="card-title">WebGPU演示</div>
<div class="card-desc">下一代图形API高性能渲染</div>
<div class="card-features"><span class="feature">WebGPU</span><span class="feature">计算着色器</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="webxr.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🥽</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">WebXR</span></div>
<div class="card-title">WebXR演示</div>
<div class="card-desc">VR/AR沉浸式体验</div>
<div class="card-features"><span class="feature">VR支持</span><span class="feature">AR支持</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="complete.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">🔧</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">综合</span></div>
<div class="card-title">完整示例</div>
<div class="card-desc">完整引擎功能演示</div>
<div class="card-features"><span class="feature">场景管理</span><span class="feature">灯光系统</span><span class="feature">材质系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="terrain.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">🏔️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">地形</span></div>
<div class="card-title">地形系统</div>
<div class="card-desc">高度图地形生成与渲染</div>
<div class="card-features"><span class="feature">高度图</span><span class="feature">LOD</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="text3d.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">📝</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">文本</span></div>
<div class="card-title">3D文本</div>
<div class="card-desc">3D文字渲染与动画</div>
<div class="card-features"><span class="feature">3D文本</span><span class="feature">动画</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="vegetation.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">🌲</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">植被</span></div>
<div class="card-title">植被系统</div>
<div class="card-desc">树木草地程序化生成</div>
<div class="card-features"><span class="feature">程序化</span><span class="feature">风场</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="test.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🧪</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">测试</span></div>
<div class="card-title">功能测试</div>
<div class="card-desc">引擎功能测试</div>
<div class="card-features"><span class="feature">单元测试</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="test-simple.html" class="example-card" style="--card-color-1:#9E9E9E;--card-color-2:#424242;">
<div class="card-preview"><span class="icon">✅</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">测试</span></div>
<div class="card-title">简单测试</div>
<div class="card-desc">基础功能验证</div>
<div class="card-features"><span class="feature">快速测试</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="effects">
<div class="category-header">
<div class="category-icon" style="background:rgba(0,188,212,0.2);color:#00BCD4">🎨</div>
<div class="category-title">视觉特效</div>
<div class="category-count">28 个示例</div>
</div>
<div class="examples-grid">
<a href="water.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">水面渲染</div>
<div class="card-desc">动态水面效果，波浪参数调节</div>
<div class="card-features"><span class="feature">波浪动画</span><span class="feature">参数调节</span><span class="feature">3D场景</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-water.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级水面</div>
<div class="card-desc">高级水面渲染，反射折射</div>
<div class="card-features"><span class="feature">反射</span><span class="feature">折射</span><span class="feature">波浪</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="ocean.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">海洋渲染</div>
<div class="card-desc">大规模海洋模拟</div>
<div class="card-features"><span class="feature">波浪</span><span class="feature">泡沫</span><span class="feature">反射</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="sky-weather.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🌤️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">天空与天气</div>
<div class="card-desc">动态天空系统，天气效果</div>
<div class="card-features"><span class="feature">时间系统</span><span class="feature">天气效果</span><span class="feature">动态云层</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="shader-effects.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🎨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">着色器效果</div>
<div class="card-desc">8种高级着色器效果</div>
<div class="card-features"><span class="feature">全息投影</span><span class="feature">溶解效果</span><span class="feature">色彩偏移</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="physics.html" class="example-card" style="--card-color-1:#FF5722;--card-color-2:#BF360C;">
<div class="card-preview"><span class="icon">⚛️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">物理模拟</div>
<div class="card-desc">实时物理引擎</div>
<div class="card-features"><span class="feature">刚体物理</span><span class="feature">碰撞检测</span><span class="feature">爆炸效果</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-shadows.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🌑</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级阴影</div>
<div class="card-desc">阴影贴图、PCF软阴影</div>
<div class="card-features"><span class="feature">阴影贴图</span><span class="feature">PCF</span><span class="feature">级联阴影</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="shadows.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🌑</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">阴影系统</div>
<div class="card-desc">基础阴影渲染</div>
<div class="card-features"><span class="feature">阴影贴图</span><span class="feature">软阴影</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-postprocess.html" class="example-card" style="--card-color-1:#667eea;--card-color-2:#764ba2;">
<div class="card-preview"><span class="icon">✨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级后处理</div>
<div class="card-desc">Bloom/SSAO/DOF/动态模糊</div>
<div class="card-features"><span class="feature">Bloom</span><span class="feature">SSAO</span><span class="feature">DOF</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-postprocess2.html" class="example-card" style="--card-color-1:#667eea;--card-color-2:#764ba2;">
<div class="card-preview"><span class="icon">✨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级后处理</div>
<div class="card-desc">15种后处理效果</div>
<div class="card-features"><span class="feature">可视化开关</span><span class="feature">参数调节</span><span class="feature">预设组合</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="post-process.html" class="example-card" style="--card-color-1:#7C4DFF;--card-color-2:#651FFF;">
<div class="card-preview"><span class="icon">🎬</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">后处理效果</div>
<div class="card-desc">后处理效果演示</div>
<div class="card-features"><span class="feature">模糊</span><span class="feature">锐化</span><span class="feature">色彩校正</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="post-pipeline.html" class="example-card" style="--card-color-1:#7C4DFF;--card-color-2:#651FFF;">
<div class="card-preview"><span class="icon">🎬</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">后处理管线</div>
<div class="card-desc">后处理渲染管线</div>
<div class="card-features"><span class="feature">管线</span><span class="feature">效果链</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="glow.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">✨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">发光效果</div>
<div class="card-desc">Bloom发光、霓虹灯效果</div>
<div class="card-features"><span class="feature">Bloom</span><span class="feature">霓虹灯</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-particles.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🎆</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级粒子</div>
<div class="card-desc">GPU加速粒子效果</div>
<div class="card-features"><span class="feature">GPU粒子</span><span class="feature">力场</span><span class="feature">碰撞</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-particles2.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🎆</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级粒子</div>
<div class="card-desc">更多粒子效果</div>
<div class="card-features"><span class="feature">多种效果</span><span class="feature">参数调节</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-lighting.html" class="example-card" style="--card-color-1:#FFEB3B;--card-color-2:#F9A825;">
<div class="card-preview"><span class="icon">💡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级光照</div>
<div class="card-desc">PBR光照、多光源</div>
<div class="card-features"><span class="feature">PBR</span><span class="feature">多光源</span><span class="feature">阴影</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-lighting2.html" class="example-card" style="--card-color-1:#FFEB3B;--card-color-2:#F9A825;">
<div class="card-preview"><span class="icon">💡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">高级光照</div>
<div class="card-desc">更复杂的光照场景</div>
<div class="card-features"><span class="feature">环境光</span><span class="feature">点光源</span><span class="feature">聚光灯</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="lighting-models.html" class="example-card" style="--card-color-1:#FFC107;--card-color-2:#FF6F00;">
<div class="card-preview"><span class="icon">💡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">光照模型</div>
<div class="card-desc">多种光照模型对比</div>
<div class="card-features"><span class="feature">Blinn-Phong</span><span class="feature">PBR</span><span class="feature">Toon</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="volumetric-effects.html" class="example-card" style="--card-color-1:#9E9E9E;--card-color-2:#424242;">
<div class="card-preview"><span class="icon">🌫️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">体积效果</div>
<div class="card-desc">体积光、体积雾</div>
<div class="card-features"><span class="feature">体积光</span><span class="feature">体积雾</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="volumetric-fog.html" class="example-card" style="--card-color-1:#78909C;--card-color-2:#37474F;">
<div class="card-preview"><span class="icon">🌫️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">体积雾</div>
<div class="card-desc">体积雾效果</div>
<div class="card-features"><span class="feature">体积雾</span><span class="feature">光线散射</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="ray-marching.html" class="example-card" style="--card-color-1:#3F51B5;--card-color-2:#1A237E;">
<div class="card-preview"><span class="icon">🌀</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">光线步进</div>
<div class="card-desc">Ray Marching体积渲染</div>
<div class="card-features"><span class="feature">SDF</span><span class="feature">体积渲染</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="ray-tracing.html" class="example-card" style="--card-color-1:#1565C0;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🔮</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">光线追踪</div>
<div class="card-desc">实时光线追踪效果</div>
<div class="card-features"><span class="feature">反射</span><span class="feature">折射</span><span class="feature">全局光照</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="decals.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">🎯</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">贴花系统</div>
<div class="card-desc">3D贴花、弹孔、血迹</div>
<div class="card-features"><span class="feature">贴花</span><span class="feature">弹孔</span><span class="feature">血迹</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="cloth-sim.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">👗</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">布料模拟</div>
<div class="card-desc">布料物理模拟</div>
<div class="card-features"><span class="feature">布料</span><span class="feature">风场</span><span class="feature">碰撞</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="trail.html" class="example-card" style="--card-color-1:#FF4081;--card-color-2:#C51162;">
<div class="card-preview"><span class="icon">💫</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">拖尾效果</div>
<div class="card-desc">运动拖尾、轨迹效果</div>
<div class="card-features"><span class="feature">拖尾</span><span class="feature">轨迹</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-sky.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌤️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">程序化天空</div>
<div class="card-desc">程序化天空渲染</div>
<div class="card-features"><span class="feature">天空</span><span class="feature">程序化</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-sky2.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌤️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">程序化天空</div>
<div class="card-desc">更多天空效果</div>
<div class="card-features"><span class="feature">大气散射</span><span class="feature">云层</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-sky3.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌤️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">特效</span></div>
<div class="card-title">程序化天空</div>
<div class="card-desc">高级天空效果</div>
<div class="card-features"><span class="feature">体积云</span><span class="feature">光照</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="animation">
<div class="category-header">
<div class="category-icon" style="background:rgba(233,30,99,0.2);color:#E91E63">🎬</div>
<div class="category-title">动画系统</div>
<div class="category-count">5 个示例</div>
</div>
<div class="examples-grid">
<a href="animation.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎬</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">动画</span></div>
<div class="card-title">动画系统</div>
<div class="card-desc">Tween缓动、关键帧动画</div>
<div class="card-features"><span class="feature">Tween缓动</span><span class="feature">关键帧</span><span class="feature">Mixer</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-animation.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎭</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">动画</span></div>
<div class="card-title">高级动画</div>
<div class="card-desc">高级动画系统</div>
<div class="card-features"><span class="feature">状态机</span><span class="feature">混合树</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="advanced-animation2.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎭</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">动画</span></div>
<div class="card-title">高级动画</div>
<div class="card-desc">更多高级动画效果</div>
<div class="card-features"><span class="feature">IK</span><span class="feature">Ragdoll</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="skeletal-anim.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🦴</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">动画</span></div>
<div class="card-title">骨骼动画</div>
<div class="card-desc">骨骼动画系统</div>
<div class="card-features"><span class="feature">骨骼</span><span class="feature">蒙皮</span><span class="feature">动画</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="morphing.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">🔄</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">动画</span></div>
<div class="card-title">变形动画</div>
<div class="card-desc">形态变形动画</div>
<div class="card-features"><span class="feature">变形</span><span class="feature">混合</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="interaction">
<div class="category-header">
<div class="category-icon" style="background:rgba(255,152,0,0.2);color:#FF9800">👆</div>
<div class="category-title">交互控制</div>
<div class="category-count">7 个示例</div>
</div>
<div class="examples-grid">
<a href="interaction.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">👆</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">交互系统</div>
<div class="card-desc">点击、拖拽、手势识别</div>
<div class="card-features"><span class="feature">点击</span><span class="feature">拖拽</span><span class="feature">手势</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="loading.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">⏳</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">加载系统</div>
<div class="card-desc">资源加载与进度显示</div>
<div class="card-features"><span class="feature">进度条</span><span class="feature">异步加载</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="scroll3d.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">📜</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">3D滚动</div>
<div class="card-desc">3D滚动交互效果</div>
<div class="card-features"><span class="feature">滚动</span><span class="feature">3D</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="serialization.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">💾</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">序列化</div>
<div class="card-desc">场景保存与加载</div>
<div class="card-features"><span class="feature">保存</span><span class="feature">加载</span><span class="feature">JSON</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-view.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📷</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">多视图</div>
<div class="card-desc">多视图渲染</div>
<div class="card-features"><span class="feature">分屏</span><span class="feature">画中画</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-view2.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📷</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">多视图</div>
<div class="card-desc">更多多视图效果</div>
<div class="card-features"><span class="feature">VR立体</span><span class="feature">多相机</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-view-render.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📷</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">交互</span></div>
<div class="card-title">多视图渲染</div>
<div class="card-desc">分屏/画中画/VR立体视图</div>
<div class="card-features"><span class="feature">分屏模式</span><span class="feature">画中画</span><span class="feature">VR立体</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="physics">
<div class="category-header">
<div class="category-icon" style="background:rgba(244,67,54,0.2);color:#F44336">⚛️</div>
<div class="category-title">物理粒子</div>
<div class="category-count">2 个示例</div>
</div>
<div class="examples-grid">
<a href="particles.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🎆</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">粒子</span></div>
<div class="card-title">粒子系统</div>
<div class="card-desc">多种粒子效果</div>
<div class="card-features"><span class="feature">粒子发射器</span><span class="feature">多种效果</span><span class="feature">性能优化</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gpu-particles.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">✨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">GPU</span></div>
<div class="card-title">GPU粒子</div>
<div class="card-desc">GPU加速粒子系统</div>
<div class="card-features"><span class="feature">GPU加速</span><span class="feature">高性能</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="camera">
<div class="category-header">
<div class="category-icon" style="background:rgba(76,175,80,0.2);color:#4CAF50">🎥</div>
<div class="category-title">相机控制</div>
<div class="category-count">3 个示例</div>
</div>
<div class="examples-grid">
<a href="camera.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">🎥</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">相机</span></div>
<div class="card-title">相机控制</div>
<div class="card-desc">轨道、第一人称、飞行、跟随</div>
<div class="card-features"><span class="feature">轨道控制</span><span class="feature">第一人称</span><span class="feature">飞行模式</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-camera.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📷</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">相机</span></div>
<div class="card-title">多相机</div>
<div class="card-desc">多相机系统</div>
<div class="card-features"><span class="feature">多相机</span><span class="feature">切换</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="cinematic-camera.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🎬</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">相机</span></div>
<div class="card-title">电影相机</div>
<div class="card-desc">电影级相机运镜</div>
<div class="card-features"><span class="feature">运镜</span><span class="feature">轨迹</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="scientific">
<div class="category-header">
<div class="category-icon" style="background:rgba(156,39,176,0.2);color:#9C27B0">🔬</div>
<div class="category-title">科学模拟</div>
<div class="category-count">1 个示例</div>
</div>
<div class="examples-grid">
<a href="solar.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🌍</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">科学</span></div>
<div class="card-title">太阳系模拟</div>
<div class="card-desc">八大行星轨道运动模拟</div>
<div class="card-features"><span class="feature">轨道运动</span><span class="feature">行星数据</span><span class="feature">时间控制</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="dataviz">
<div class="category-header">
<div class="category-icon" style="background:rgba(0,188,212,0.2);color:#00BCD4">📊</div>
<div class="category-title">数据可视化</div>
<div class="category-count">3 个示例</div>
</div>
<div class="examples-grid">
<a href="chart3d.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">数据</span></div>
<div class="card-title">3D柱状图</div>
<div class="card-desc">交互式3D柱状图</div>
<div class="card-features"><span class="feature">动画过渡</span><span class="feature">数据更新</span><span class="feature">颜色模式</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="dashboard.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">📈</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">数据</span></div>
<div class="card-title">数据仪表盘</div>
<div class="card-desc">3D数据仪表盘</div>
<div class="card-features"><span class="feature">侧边栏</span><span class="feature">实时数据</span><span class="feature">多图表</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="data-viz.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">📊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">数据</span></div>
<div class="card-title">数据可视化</div>
<div class="card-desc">交互式3D柱状图</div>
<div class="card-features"><span class="feature">数据切换</span><span class="feature">动态图表</span><span class="feature">图例统计</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="shader">
<div class="category-header">
<div class="category-icon" style="background:rgba(233,30,99,0.2);color:#E91E63">🎨</div>
<div class="category-title">着色器</div>
<div class="category-count">5 个示例</div>
</div>
<div class="examples-grid">
<a href="texture.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">着色器</span></div>
<div class="card-title">程序化纹理</div>
<div class="card-desc">8种程序化纹理效果</div>
<div class="card-features"><span class="feature">程序生成</span><span class="feature">实时计算</span><span class="feature">色彩控制</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="materials.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🖌️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">着色器</span></div>
<div class="card-title">材质系统</div>
<div class="card-desc">材质属性演示</div>
<div class="card-features"><span class="feature">材质</span><span class="feature">属性</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="material-system.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🖌️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">着色器</span></div>
<div class="card-title">材质系统</div>
<div class="card-desc">完整材质系统</div>
<div class="card-features"><span class="feature">PBR</span><span class="feature">纹理</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="material-editor.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">着色器</span></div>
<div class="card-title">材质编辑器</div>
<div class="card-desc">材质编辑器界面</div>
<div class="card-features"><span class="feature">编辑器</span><span class="feature">实时预览</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="material-editor2.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">着色器</span></div>
<div class="card-title">材质编辑器</div>
<div class="card-desc">更多材质编辑功能</div>
<div class="card-features"><span class="feature">节点编辑</span><span class="feature">预设</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="games">
<div class="category-header">
<div class="category-icon" style="background:rgba(244,67,54,0.2);color:#F44336">🎮</div>
<div class="category-title">游戏</div>
<div class="category-count">16 个示例</div>
</div>
<div class="examples-grid">
<a href="basketball.html" class="example-card" style="--card-color-1:#FF5722;--card-color-2:#D84315;">
<div class="card-preview"><span class="icon">🏀</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">3D篮球</div>
<div class="card-desc">3D篮球投篮游戏</div>
<div class="card-features"><span class="feature">蓄力系统</span><span class="feature">物理投篮</span><span class="feature">得分统计</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="fps-game.html" class="example-card" style="--card-color-1:#f44336;--card-color-2:#c62828;">
<div class="card-preview"><span class="icon">🔫</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">FPS射击</div>
<div class="card-desc">第一人称射击游戏</div>
<div class="card-features"><span class="feature">鼠标瞄准</span><span class="feature">敌人AI</span><span class="feature">弹药系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="platformer.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">🏃</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">平台跳跃</div>
<div class="card-desc">3D平台跳跃游戏</div>
<div class="card-features"><span class="feature">重力物理</span><span class="feature">关卡设计</span><span class="feature">收集系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="racing.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🏎️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">赛车竞速</div>
<div class="card-desc">3D赛车竞速游戏</div>
<div class="card-features"><span class="feature">车辆物理</span><span class="feature">赛道系统</span><span class="feature">计时器</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="tower-defense.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🗼</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">塔防游戏</div>
<div class="card-desc">经典塔防游戏</div>
<div class="card-features"><span class="feature">多种防御塔</span><span class="feature">波次系统</span><span class="feature">升级系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="rpg-character.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🧙</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">RPG角色</div>
<div class="card-desc">RPG角色扮演游戏</div>
<div class="card-features"><span class="feature">技能系统</span><span class="feature">任务追踪</span><span class="feature">背包系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="match3.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">💎</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">三消益智</div>
<div class="card-desc">经典三消游戏</div>
<div class="card-features"><span class="feature">匹配消除</span><span class="feature">连击系统</span><span class="feature">过关目标</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="card-game.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🃏</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">卡牌对战</div>
<div class="card-desc">回合制卡牌游戏</div>
<div class="card-features"><span class="feature">卡牌系统</span><span class="feature">回合战斗</span><span class="feature">法力管理</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="strategy.html" class="example-card" style="--card-color-1:#FF5722;--card-color-2:#BF360C;">
<div class="card-preview"><span class="icon">⚔️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">即时战略</div>
<div class="card-desc">RTS即时战略游戏</div>
<div class="card-features"><span class="feature">单位管理</span><span class="feature">资源采集</span><span class="feature">AI敌人</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="city-builder.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🏙️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">城市建设</div>
<div class="card-desc">城市建设模拟</div>
<div class="card-features"><span class="feature">网格系统</span><span class="feature">资源经济</span><span class="feature">人口管理</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="shmup.html" class="example-card" style="--card-color-1:#F44336;--card-color-2:#B71C1C;">
<div class="card-preview"><span class="icon">🚀</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">纵版射击</div>
<div class="card-desc">经典纵版射击游戏</div>
<div class="card-features"><span class="feature">波次敌人</span><span class="feature">火力系统</span><span class="feature">道具掉落</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="rhythm.html" class="example-card" style="--card-color-1:#FF4081;--card-color-2:#C51162;">
<div class="card-preview"><span class="icon">🎵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">音乐节奏</div>
<div class="card-desc">节奏音乐游戏</div>
<div class="card-features"><span class="feature">节拍系统</span><span class="feature">精准判定</span><span class="feature">连击加分</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="breakout.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🧱</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">物理弹球</div>
<div class="card-desc">经典打砖块游戏</div>
<div class="card-features"><span class="feature">物理反弹</span><span class="feature">砖块消除</span><span class="feature">关卡系统</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="maze.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">🏃</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">3D迷宫</div>
<div class="card-desc">第一人称迷宫游戏</div>
<div class="card-features"><span class="feature">随机生成</span><span class="feature">第一人称</span><span class="feature">小地图</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="sandbox.html" class="example-card" style="--card-color-1:#FFC107;--card-color-2:#FF6F00;">
<div class="card-preview"><span class="icon">🏗️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">沙盒建造</div>
<div class="card-desc">自由建造游戏</div>
<div class="card-features"><span class="feature">放置系统</span><span class="feature">颜色选择</span><span class="feature">自由建造</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="tycoon.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🏪</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">游戏</span></div>
<div class="card-title">模拟经营</div>
<div class="card-desc">店铺经营模拟</div>
<div class="card-features"><span class="feature">设施购买</span><span class="feature">经济系统</span><span class="feature">事件日志</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="apps">
<div class="category-header">
<div class="category-icon" style="background:rgba(255,152,0,0.2);color:#FF9800">🌐</div>
<div class="category-title">应用</div>
<div class="category-count">10 个示例</div>
</div>
<div class="examples-grid">
<a href="model-viewer.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">🎭</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">3D角色查看器</div>
<div class="card-desc">骨骼角色模型查看</div>
<div class="card-features"><span class="feature">骨骼系统</span><span class="feature">动画播放</span><span class="feature">部件选择</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="globe.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">🌍</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">3D地球仪</div>
<div class="card-desc">交互式地球模型</div>
<div class="card-features"><span class="feature">地球渲染</span><span class="feature">位置标记</span><span class="feature">星空背景</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="virtual-tour.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🏛️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">虚拟展厅</div>
<div class="card-desc">3D虚拟博物馆</div>
<div class="card-features"><span class="feature">多展厅</span><span class="feature">展品详情</span><span class="feature">自动漫游</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="product-config.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎨</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">产品配置器</div>
<div class="card-desc">3D产品定制</div>
<div class="card-features"><span class="feature">材质切换</span><span class="feature">颜色选择</span><span class="feature">3D旋转</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="education.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">📚</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">3D教育</div>
<div class="card-desc">人体骨骼学习</div>
<div class="card-features"><span class="feature">课程系统</span><span class="feature">3D模型</span><span class="feature">进度追踪</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">🌲</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">程序化生成</div>
<div class="card-desc">地形地牢城市生成</div>
<div class="card-features"><span class="feature">噪声算法</span><span class="feature">多种类型</span><span class="feature">参数调节</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-city.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🏙️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">程序化城市</div>
<div class="card-desc">程序化生成城市</div>
<div class="card-features"><span class="feature">程序化</span><span class="feature">城市</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-geo.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">🏔️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">程序化几何</div>
<div class="card-desc">程序化几何体</div>
<div class="card-features"><span class="feature">几何体</span><span class="feature">程序化</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-terrain.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">🏔️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">程序化地形</div>
<div class="card-desc">程序化地形生成</div>
<div class="card-features"><span class="feature">地形</span><span class="feature">噪声</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="procedural-audio.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">应用</span></div>
<div class="card-title">程序化音频</div>
<div class="card-desc">程序化音频生成</div>
<div class="card-features"><span class="feature">音频</span><span class="feature">程序化</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
<div class="category-section" data-category="features">
<div class="category-header">
<div class="category-icon" style="background:rgba(156,39,176,0.2);color:#9C27B0">🔧</div>
<div class="category-title">引擎功能</div>
<div class="category-count">29 个示例</div>
</div>
<div class="examples-grid">
<a href="features-demo.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🔧</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">功能演示</div>
<div class="card-desc">InstancedMesh Tween Raycaster</div>
<div class="card-features"><span class="feature">InstancedMesh</span><span class="feature">Tween动画</span><span class="feature">Raycaster</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="benchmark.html" class="example-card" style="--card-color-1:#FF6600;--card-color-2:#CC5200;">
<div class="card-preview"><span class="icon">📊</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">性能基准</div>
<div class="card-desc">对比优化前后性能</div>
<div class="card-features"><span class="feature">性能对比</span><span class="feature">优化测试</span><span class="feature">内存分析</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="instanced-bench.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">📦</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">实例化渲染</div>
<div class="card-desc">InstancedMesh性能测试</div>
<div class="card-features"><span class="feature">实例化</span><span class="feature">性能</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="performance.html" class="example-card" style="--card-color-1:#4CAF50;--card-color-2:#1B5E20;">
<div class="card-preview"><span class="icon">⚡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">性能优化</div>
<div class="card-desc">性能优化技巧</div>
<div class="card-features"><span class="feature">优化</span><span class="feature">批处理</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="compute-shader.html" class="example-card" style="--card-color-1:#00ff88;--card-color-2:#00cc6a;">
<div class="card-preview"><span class="icon">⚡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GPU计算着色器</div>
<div class="card-desc">5种计算任务</div>
<div class="card-features"><span class="feature">GPU并行</span><span class="feature">CPU/GPU对比</span><span class="feature">基准测试</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gpu-compute.html" class="example-card" style="--card-color-1:#00ff88;--card-color-2:#00cc6a;">
<div class="card-preview"><span class="icon">💻</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GPU计算</div>
<div class="card-desc">GPU通用计算</div>
<div class="card-features"><span class="feature">GPU</span><span class="feature">计算</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gpu-driven.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">🚀</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GPU驱动</div>
<div class="card-desc">GPU驱动渲染管线</div>
<div class="card-features"><span class="feature">GPU驱动</span><span class="feature">渲染管线</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multithreading.html" class="example-card" style="--card-color-1:#FF5722;--card-color-2:#BF360C;">
<div class="card-preview"><span class="icon">🧵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">多线程</div>
<div class="card-desc">Web Workers多线程</div>
<div class="card-features"><span class="feature">多线程</span><span class="feature">Workers</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multipass-render.html" class="example-card" style="--card-color-1:#7C4DFF;--card-color-2:#651FFF;">
<div class="card-preview"><span class="icon">🔄</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">多Pass渲染</div>
<div class="card-desc">多Pass渲染管线</div>
<div class="card-features"><span class="feature">多Pass</span><span class="feature">渲染管线</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-pass.html" class="example-card" style="--card-color-1:#7C4DFF;--card-color-2:#651FFF;">
<div class="card-preview"><span class="icon">🔄</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">多Pass</div>
<div class="card-desc">多Pass渲染效果</div>
<div class="card-features"><span class="feature">Pass</span><span class="feature">效果</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="multi-resolution.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">📐</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">多分辨率</div>
<div class="card-desc">多分辨率渲染</div>
<div class="card-features"><span class="feature">分辨率</span><span class="feature">渲染</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="dynamic-resolution.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">🔄</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">动态分辨率</div>
<div class="card-desc">动态分辨率渲染</div>
<div class="card-features"><span class="feature">动态</span><span class="feature">分辨率</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="dynamic-resolution2.html" class="example-card" style="--card-color-1:#00BCD4;--card-color-2:#006064;">
<div class="card-preview"><span class="icon">🔄</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">动态分辨率</div>
<div class="card-desc">更多动态分辨率</div>
<div class="card-features"><span class="feature">自适应</span><span class="feature">性能</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="lod-system.html" class="example-card" style="--card-color-1:#795548;--card-color-2:#3E2723;">
<div class="card-preview"><span class="icon">📦</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">LOD系统</div>
<div class="card-desc">多层次细节系统</div>
<div class="card-features"><span class="feature">LOD</span><span class="feature">细节</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="nanite-lod.html" class="example-card" style="--card-color-1:#607D8B;--card-color-2:#263238;">
<div class="card-preview"><span class="icon">🔷</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">Nanite LOD</div>
<div class="card-desc">Nanite风格LOD</div>
<div class="card-features"><span class="feature">Nanite</span><span class="feature">虚拟几何</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="occlusion-culling.html" class="example-card" style="--card-color-1:#F44336;--card-color-2:#B71C1C;">
<div class="card-preview"><span class="icon">👁️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">遮挡剔除</div>
<div class="card-desc">遮挡剔除系统</div>
<div class="card-features"><span class="feature">遮挡</span><span class="feature">剔除</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="virtual-texture.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🖼️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">虚拟纹理</div>
<div class="card-desc">虚拟纹理系统</div>
<div class="card-features"><span class="feature">虚拟纹理</span><span class="feature">流式加载</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="virtual-texture2.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">🖼️</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">虚拟纹理</div>
<div class="card-desc">更多虚拟纹理</div>
<div class="card-features"><span class="feature">纹理</span><span class="feature">优化</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="virtual-texture-stream.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">📡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">虚拟纹理流</div>
<div class="card-desc">虚拟纹理流式加载</div>
<div class="card-features"><span class="feature">流式</span><span class="feature">加载</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="texture-streaming.html" class="example-card" style="--card-color-1:#2196F3;--card-color-2:#0D47A1;">
<div class="card-preview"><span class="icon">📡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">纹理流</div>
<div class="card-desc">纹理流式加载</div>
<div class="card-features"><span class="feature">纹理</span><span class="feature">流式</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="model-loader.html" class="example-card" style="--card-color-1:#FF9800;--card-color-2:#E65100;">
<div class="card-preview"><span class="icon">📦</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">模型加载器</div>
<div class="card-desc">3D模型加载</div>
<div class="card-features"><span class="feature">模型</span><span class="feature">加载</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="lightmap-baking.html" class="example-card" style="--card-color-1:#FFEB3B;--card-color-2:#F9A825;">
<div class="card-preview"><span class="icon">💡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">光照贴图烘焙</div>
<div class="card-desc">光照贴图烘焙</div>
<div class="card-features"><span class="feature">光照贴图</span><span class="feature">烘焙</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="lightmap-baking2.html" class="example-card" style="--card-color-1:#ff9800;--card-color-2:#e65100;">
<div class="card-preview"><span class="icon">💡</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">实时光照烘焙</div>
<div class="card-desc">高质量间接光照烘焙</div>
<div class="card-features"><span class="feature">探针系统</span><span class="feature">间接光照</span><span class="feature">进度显示</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gi-baking.html" class="example-card" style="--card-color-1:#FFEB3B;--card-color-2:#F9A825;">
<div class="card-preview"><span class="icon">🌟</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GI烘焙</div>
<div class="card-desc">全局光照烘焙</div>
<div class="card-features"><span class="feature">GI</span><span class="feature">烘焙</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gi-baking2.html" class="example-card" style="--card-color-1:#FFEB3B;--card-color-2:#F9A825;">
<div class="card-preview"><span class="icon">🌟</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GI烘焙</div>
<div class="card-desc">更多全局光照效果</div>
<div class="card-features"><span class="feature">全局光照</span><span class="feature">探针</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="gi-probes.html" class="example-card" style="--card-color-1:#9C27B0;--card-color-2:#4A148C;">
<div class="card-preview"><span class="icon">📍</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">GI探针</div>
<div class="card-desc">全局光照探针</div>
<div class="card-features"><span class="feature">探针</span><span class="feature">光照</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="audio-synthesis.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">音频合成</div>
<div class="card-desc">音频合成系统</div>
<div class="card-features"><span class="feature">音频</span><span class="feature">合成</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="audio-synthesis2.html" class="example-card" style="--card-color-1:#f5576c;--card-color-2:#c62828;">
<div class="card-preview"><span class="icon">🎵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">程序化音频合成</div>
<div class="card-desc">Web Audio API合成</div>
<div class="card-features"><span class="feature">多波形</span><span class="feature">多音色</span><span class="feature">实时合成</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
<a href="audio-viz.html" class="example-card" style="--card-color-1:#E91E63;--card-color-2:#880E4F;">
<div class="card-preview"><span class="icon">🎵</span></div>
<div class="card-content">
<div class="card-tags"><span class="tag">引擎</span></div>
<div class="card-title">音频可视化</div>
<div class="card-desc">多种音频可视化</div>
<div class="card-features"><span class="feature">频谱分析</span><span class="feature">多种模式</span><span class="feature">动态效果</span></div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>
</div>
</div>
</div>
<div class="footer">
<p>BoxEngine WASM - 高性能3D引擎</p>
<p style="margin-top:10px">
<a href="https://github.com/boxuniverse/boxengine">GitHub</a> · 
<a href="docs/API.md">API文档</a> · 
<a href="docs/QUICKSTART.md">快速开始</a>
</p>
</div>
<script>
document.querySelectorAll(".filter-btn").forEach(function(btn){
btn.addEventListener("click",function(){
document.querySelectorAll(".filter-btn").forEach(function(b){b.classList.remove("active")});
btn.classList.add("active");
var cat=btn.dataset.category;
document.querySelectorAll(".category-section").forEach(function(s){
s.style.display=(cat==="all"||s.dataset.category===cat)?"block":"none";
});
});
});
</script>
</body>
</html>