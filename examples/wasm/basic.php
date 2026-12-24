<?php

declare(strict_types=1);

/**
 * BoxEngine PHP + WASM 基础示例
 * 
 * 这个示例展示了如何用PHP SDK生成3D场景，然后在浏览器中用WASM引擎渲染
 * 
 * 使用方法:
 * 1. 在项目根目录运行: php examples/wasm/basic.php
 * 2. 在浏览器中打开生成的: examples/wasm/scene.html
 * 
 * 技术栈:
 * - PHP: 生成场景数据 (JSON格式)
 * - WASM: Rust编译的高性能3D引擎
 * - JS: 加载场景、渲染循环、交互控制
 */

// 加载BoxEngine PHP SDK
require_once __DIR__ . '/../../php/src/Engine.php';
require_once __DIR__ . '/../../php/src/SceneBuilder.php';

use BoxEngine\Engine;

// ============================================================
// 第1步: 创建引擎实例
// ============================================================
$engine = new Engine('canvas3d', [
    'backend' => 'auto',        // 自动选择WebGL/WebGPU
    'antialias' => true,        // 启用抗锯齿
    'alpha' => false,           // 不使用alpha通道
    'pixel_ratio' => 1.0,       // 像素比率
    'debug' => true,            // 调试模式
    'max_fps' => 60,            // 最大帧率
]);

// ============================================================
// 第2步: 使用SceneBuilder构建场景
// ============================================================
$scene = $engine->scene()
    ->name('PHP + WASM 3D Scene')
    
    // 添加灯光 - 使用链式调用
    ->addDirectionalLight('sun', [0.5, 1, 0.3], [1, 0.95, 0.8], 1.5)
    ->addPointLight('fill', [5, 5, 5], [0.6, 0.7, 1.0], 0.5, 100)
    ->addSpotLight('spot', [0, 8, 0], [0, -1, 0], [1, 1, 1], 2.0, 50, 30)
    
    // 添加几何体
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])    // 地面
    ->addSphere('ball', 0.5, [0, 1, 0], 32)             // 球体
    ->addBox('crate', [1, 1, 1], [3, 0.5, 0])           // 箱子
    ->addCylinder('column', 0.3, 3, [-3, 1.5, 0])       // 圆柱
    ->addCone('pyramid', 1, 2, [0, 1, -3])              // 金字塔
    ->addTorus('ring', 1, 0.3, [0, 2.5, 3])             // 甜甜圈
    
    // 设置相机
    ->setCamera([10, 8, 10], [0, 0, 0], 45);

// ============================================================
// 第3步: 生成场景数据JSON
// ============================================================
$sceneData = $scene->toJson();

// ============================================================
// 第4步: 输出完整HTML页面
// ============================================================
?>
<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>BoxEngine PHP + WASM 基础示例</title>
    <style>
        * { margin: 0; padding: 0; box-sizing: border-box; }
        body { 
            background: #0a0a0f; 
            color: #e0e0e0; 
            font-family: 'Segoe UI', system-ui, sans-serif;
            overflow: hidden;
        }
        #container { 
            display: flex; 
            height: 100vh; 
        }
        #sidebar {
            width: 320px;
            background: rgba(20,20,30,0.95);
            border-right: 1px solid rgba(255,255,255,0.1);
            padding: 20px;
            overflow-y: auto;
        }
        #viewport { 
            flex: 1; 
            position: relative; 
        }
        canvas { 
            width: 100%; 
            height: 100%; 
            display: block; 
        }
        h1 { 
            font-size: 18px; 
            color: #4CAF50; 
            margin-bottom: 20px; 
        }
        h2 { 
            font-size: 14px; 
            color: #888; 
            text-transform: uppercase; 
            margin: 15px 0 10px; 
        }
        button { 
            width: 100%; 
            padding: 10px; 
            margin: 5px 0; 
            background: rgba(76,175,80,0.2); 
            color: #4CAF50; 
            border: 1px solid rgba(76,175,80,0.3); 
            border-radius: 6px; 
            cursor: pointer; 
            font-size: 13px; 
        }
        button:hover { 
            background: rgba(76,175,80,0.3); 
        }
        button:disabled {
            background: rgba(100,100,100,0.2);
            color: #666;
            cursor: not-allowed;
        }
        .separator { 
            height: 1px; 
            background: rgba(255,255,255,0.1); 
            margin: 15px 0; 
        }
        .info { 
            position: absolute; 
            bottom: 10px; 
            left: 50%; 
            transform: translateX(-50%); 
            background: rgba(0,0,0,0.7); 
            padding: 10px 20px; 
            border-radius: 6px; 
            font-size: 13px; 
            color: #888; 
        }
        .stats { 
            position: absolute; 
            top: 10px; 
            right: 10px; 
            background: rgba(0,0,0,0.7); 
            padding: 10px 15px; 
            border-radius: 6px; 
            font-family: monospace; 
            font-size: 12px; 
            color: #4CAF50; 
        }
        .panel { 
            background: rgba(0,0,0,0.3); 
            padding: 12px; 
            border-radius: 6px; 
            margin: 10px 0; 
        }
        .panel h3 { 
            font-size: 12px; 
            color: #4CAF50; 
            margin-bottom: 8px; 
        }
        .code-block {
            background: rgba(0,0,0,0.5);
            padding: 10px;
            border-radius: 6px;
            font-family: monospace;
            font-size: 11px;
            color: #aaa;
            overflow-x: auto;
            max-height: 200px;
            overflow-y: auto;
        }
        .code-block .keyword { color: #c678dd; }
        .code-block .string { color: #98c379; }
        .code-block .comment { color: #5c6370; }
        .code-block .number { color: #d19a66; }
    </style>
</head>
<body>
    <div id="container">
        <div id="sidebar">
            <h1>PHP + WASM 示例</h1>
            
            <h2>场景信息</h2>
            <div class="panel">
                <h3>场景名称</h3>
                <p id="scene-name">加载中...</p>
            </div>
            
            <div class="panel">
                <h3>物体列表</h3>
                <div id="object-list">加载中...</div>
            </div>
            
            <div class="panel">
                <h3>PHP生成的数据</h3>
                <div class="code-block" id="php-data">
                    <span class="comment">// PHP SceneBuilder 生成</span><br>
                    <span class="keyword">name:</span> <span class="string" id="scene-name-code">...</span><br>
                    <span class="keyword">objects:</span> <span id="object-count-code">...</span><br>
                    <span class="keyword">lights:</span> <span id="light-count-code">...</span><br>
                    <span class="keyword">cameras:</span> <span id="camera-count-code">...</span>
                </div>
            </div>
            
            <div class="separator"></div>
            
            <h2>动画控制</h2>
            <button id="btn-toggle" onclick="toggleAnimation()">暂停动画</button>
            <button onclick="resetScene()">重置场景</button>
            
            <div class="separator"></div>
            
            <h2>技术架构</h2>
            <div class="panel">
                <p style="font-size: 11px; color: #888; line-height: 1.6;">
                    <strong style="color: #4CAF50;">数据流:</strong><br>
                    PHP生成JSON → JS加载数据 → WASM渲染<br><br>
                    <strong style="color: #4CAF50;">分工:</strong><br>
                    • PHP: 业务逻辑、数据处理<br>
                    • JS: 交互控制、DOM操作<br>
                    • WASM: 高性能渲染计算
                </p>
            </div>
        </div>
        
        <div id="viewport">
            <canvas id="canvas3d"></canvas>
            <div class="stats" id="stats">FPS: 0 | Objects: 0</div>
            <div class="info">PHP生成的3D场景 • 拖拽旋转 • 滚轮缩放</div>
        </div>
    </div>

    <script type="module">
        // ============================================================
        // 第1步: 接收PHP传递的场景数据
        // ============================================================
        const phpSceneData = <?= $sceneData ?>;
        
        console.log('PHP场景数据:', phpSceneData);
        
        // ============================================================
        // 第2步: 初始化BoxEngine WASM引擎
        // ============================================================
        import { BoxEngine } from '../../js/dist/boxengine-browser.js';
        
        let engine, scene;
        let paused = false;
        let frameCount = 0;
        let lastTime = performance.now();
        
        async function init() {
            try {
                // 创建引擎实例
                engine = new BoxEngine('canvas3d', {
                    backend: 'auto',
                    antialias: true,
                    debug: true
                });
                
                // 初始化引擎 (异步操作，会加载WASM模块)
                await engine.initialize();
                
                console.log('BoxEngine WASM 初始化成功');
                
                // 创建场景
                scene = engine.createScene('main');
                
                // 从PHP数据加载场景
                loadFromPhpData(phpSceneData);
                
                // 启动渲染循环
                animate(performance.now());
                
                // 更新UI
                updateUI();
                
                document.getElementById('stats').textContent = 'WASM Ready!';
                
            } catch (error) {
                console.error('初始化失败:', error);
                document.getElementById('stats').textContent = `Error: ${error.message}`;
            }
        }
        
        // ============================================================
        // 第3步: 从PHP数据加载场景
        // ============================================================
        function loadFromPhpData(data) {
            console.log('加载PHP场景数据到WASM引擎...');
            
            // 加载灯光
            if (data.lights) {
                for (const lightData of data.lights) {
                    const light = scene.createLight(lightData.name, lightData.type);
                    if (lightData.position) light.setPosition(...lightData.position);
                    if (lightData.direction) light.setDirection(...lightData.direction);
                    if (lightData.color) light.setColor(...lightData.color);
                    if (lightData.intensity) light.setIntensity(lightData.intensity);
                    if (lightData.range) light.setRange(lightData.range);
                    if (lightData.spotAngle) light.setSpotAngle(lightData.spotAngle);
                }
            }
            
            // 加载相机
            if (data.cameras && data.cameras.length > 0) {
                const cameraData = data.cameras[0];
                const camera = scene.createCamera(cameraData.name);
                camera.setPosition(...cameraData.position);
                camera.setTarget(...cameraData.target);
                if (cameraData.fov) camera.setPerspective(cameraData.fov, 0.1, 1000);
            }
            
            // 加载对象
            if (data.objects) {
                for (const objData of data.objects) {
                    const mesh = scene.createMesh(objData.name);
                    
                    // 设置位置
                    if (objData.position) mesh.setPosition(...objData.position);
                    
                    // 设置旋转
                    if (objData.rotation) mesh.setRotation(...objData.rotation);
                    
                    // 设置缩放
                    if (objData.scale) mesh.setScale(...objData.scale);
                    
                    // 设置颜色
                    if (objData.color) {
                        mesh.setColor(...objData.color);
                    }
                }
            }
            
            console.log(`加载完成: ${data.objects?.length || 0} 个物体, ${data.lights?.length || 0} 个灯光`);
        }
        
        // ============================================================
        // 第4步: 渲染循环
        // ============================================================
        function animate(time) {
            // 计算帧间隔
            const deltaTime = (time - lastTime) / 1000;
            lastTime = time;
            
            if (!paused) {
                // 旋转球体
                const ball = scene.getMesh('ball');
                if (ball) {
                    ball.setRotation(
                        ball.getRotation().x,
                        ball.getRotation().y + deltaTime * 50,
                        ball.getRotation().z
                    );
                }
                
                // 旋转甜甜圈
                const ring = scene.getMesh('ring');
                if (ring) {
                    ring.setRotation(
                        ring.getRotation().x + deltaTime * 30,
                        ring.getRotation().y,
                        ring.getRotation().z
                    );
                }
                
                // 渲染场景
                engine.render();
            }
            
            // 更新FPS
            frameCount++;
            if (frameCount % 30 === 0) {
                const fps = Math.round(1 / deltaTime);
                document.getElementById('stats').textContent = 
                    `FPS: ${fps} | Objects: ${scene.object_count()} | Backend: ${engine.getRenderer()?.getBackend()}`;
            }
            
            requestAnimationFrame(animate);
        }
        
        // ============================================================
        // 第5步: UI更新
        // ============================================================
        function updateUI() {
            // 场景名称
            document.getElementById('scene-name').textContent = phpSceneData.name || '未命名';
            document.getElementById('scene-name-code').textContent = phpSceneData.name || '未命名';
            
            // 物体列表
            const objectList = document.getElementById('object-list');
            if (phpSceneData.objects && phpSceneData.objects.length > 0) {
                objectList.innerHTML = phpSceneData.objects.map(obj => 
                    `<div style="padding: 4px 0; border-bottom: 1px solid rgba(255,255,255,0.05); font-size: 12px;">
                        <span style="color: #4CAF50;">●</span>
                        <span style="color: #fff;">${obj.name}</span>
                        <span style="color: #666; margin-left: 5px;">(${obj.type})</span>
                    </div>`
                ).join('');
                document.getElementById('object-count-code').textContent = phpSceneData.objects.length;
            }
            
            // 灯光数量
            document.getElementById('light-count-code').textContent = phpSceneData.lights?.length || 0;
            
            // 相机数量
            document.getElementById('camera-count-code').textContent = phpSceneData.cameras?.length || 0;
        }
        
        // ============================================================
        // 控制函数
        // ============================================================
        function toggleAnimation() {
            paused = !paused;
            document.getElementById('btn-toggle').textContent = paused ? '继续动画' : '暂停动画';
        }
        
        function resetScene() {
            // 清空场景
            scene.destroy();
            scene = engine.createScene('main');
            
            // 重新加载
            loadFromPhpData(phpSceneData);
            
            console.log('场景已重置');
        }
        
        // 暴露到全局作用域
        window.toggleAnimation = toggleAnimation;
        window.resetScene = resetScene;
        
        // ============================================================
        // 第6步: 启动
        // ============================================================
        init();
    </script>
</body>
</html>
