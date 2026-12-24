<?php declare(strict_types=1); ?>
<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>BoxEngine WASM 绀轰緥涓績</title>
    <style>
        * { margin: 0; padding: 0; box-sizing: border-box; }
        body { 
            background: linear-gradient(135deg, #0a0a0f 0%, #1a1a2e 50%, #0a0a14 100%); 
            color: #e0e0e0; 
            font-family: 'Segoe UI', system-ui, sans-serif;
            min-height: 100vh;
        }
        
        /* Header */
        .header {
            padding: 60px 40px 40px;
            text-align: center;
            background: linear-gradient(180deg, rgba(76,175,80,0.1) 0%, transparent 100%);
        }
        .header h1 {
            font-size: 48px;
            background: linear-gradient(135deg, #4CAF50, #2196F3);
            -webkit-background-clip: text;
            -webkit-text-fill-color: transparent;
            background-clip: text;
            margin-bottom: 15px;
        }
        .header p {
            font-size: 18px;
            color: #888;
            max-width: 600px;
            margin: 0 auto;
        }
        
        /* Stats Bar */
        .stats-bar {
            display: flex;
            justify-content: center;
            gap: 40px;
            padding: 20px;
            margin: 20px auto;
            max-width: 800px;
        }
        .stat-item {
            text-align: center;
        }
        .stat-item .number {
            font-size: 32px;
            font-weight: bold;
            color: #4CAF50;
        }
        .stat-item .label {
            font-size: 12px;
            color: #666;
            text-transform: uppercase;
        }
        
        /* Filter Bar */
        .filter-bar {
            position: sticky;
            top: 0;
            z-index: 100;
            background: rgba(10,10,20,0.95);
            backdrop-filter: blur(10px);
            border-bottom: 1px solid rgba(255,255,255,0.1);
            padding: 15px 40px;
            display: flex;
            justify-content: center;
            gap: 10px;
            flex-wrap: wrap;
        }
        .filter-btn {
            padding: 8px 20px;
            border: 1px solid rgba(255,255,255,0.2);
            background: transparent;
            color: #888;
            border-radius: 20px;
            cursor: pointer;
            font-size: 14px;
            transition: all 0.3s;
        }
        .filter-btn:hover {
            background: rgba(255,255,255,0.1);
            color: #fff;
        }
        .filter-btn.active {
            background: linear-gradient(135deg, #4CAF50, #2196F3);
            border-color: transparent;
            color: #fff;
        }
        
        /* Main Content */
        .main-content {
            max-width: 1400px;
            margin: 0 auto;
            padding: 40px;
        }
        
        /* Category Section */
        .category-section {
            margin-bottom: 60px;
        }
        .category-header {
            display: flex;
            align-items: center;
            gap: 15px;
            margin-bottom: 25px;
            padding-bottom: 15px;
            border-bottom: 1px solid rgba(255,255,255,0.1);
        }
        .category-icon {
            width: 50px;
            height: 50px;
            border-radius: 12px;
            display: flex;
            align-items: center;
            justify-content: center;
            font-size: 24px;
        }
        .category-title {
            font-size: 24px;
            font-weight: 600;
        }
        .category-count {
            font-size: 14px;
            color: #666;
            margin-left: auto;
        }
        
        /* Example Grid */
        .examples-grid {
            display: grid;
            grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
            gap: 20px;
        }
        
        /* Example Card */
        .example-card {
            background: rgba(255,255,255,0.03);
            border: 1px solid rgba(255,255,255,0.08);
            border-radius: 16px;
            overflow: hidden;
            transition: all 0.3s ease;
            cursor: pointer;
        }
        .example-card:hover {
            transform: translateY(-8px);
            background: rgba(255,255,255,0.06);
            box-shadow: 0 20px 40px rgba(0,0,0,0.3);
            border-color: rgba(255,255,255,0.15);
        }
        .card-preview {
            height: 180px;
            background: linear-gradient(135deg, var(--card-color-1) 0%, var(--card-color-2) 100%);
            display: flex;
            align-items: center;
            justify-content: center;
            position: relative;
            overflow: hidden;
        }
        .card-preview::before {
            content: '';
            position: absolute;
            width: 150%;
            height: 150%;
            background: radial-gradient(circle, rgba(255,255,255,0.1) 0%, transparent 70%);
            animation: shimmer 3s infinite;
        }
        @keyframes shimmer {
            0% { transform: translateX(-100%) rotate(45deg); }
            100% { transform: translateX(100%) rotate(45deg); }
        }
        .card-preview .icon {
            font-size: 48px;
            z-index: 1;
        }
        .card-content {
            padding: 20px;
        }
        .card-tags {
            display: flex;
            gap: 8px;
            margin-bottom: 12px;
            flex-wrap: wrap;
        }
        .tag {
            padding: 4px 10px;
            border-radius: 4px;
            font-size: 11px;
            background: rgba(255,255,255,0.1);
            color: #aaa;
        }
        .tag.difficulty-basic { background: rgba(76,175,80,0.2); color: #4CAF50; }
        .tag.difficulty-intermediate { background: rgba(255,152,0,0.2); color: #FF9800; }
        .tag.difficulty-advanced { background: rgba(244,67,54,0.2); color: #f44336; }
        .card-title {
            font-size: 18px;
            font-weight: 600;
            color: #fff;
            margin-bottom: 8px;
        }
        .card-desc {
            font-size: 13px;
            color: #888;
            line-height: 1.6;
            margin-bottom: 15px;
        }
        .card-features {
            display: flex;
            flex-wrap: wrap;
            gap: 6px;
        }
        .feature {
            padding: 4px 8px;
            background: rgba(255,255,255,0.05);
            border-radius: 4px;
            font-size: 11px;
            color: #666;
        }
        .card-footer {
            padding: 15px 20px;
            background: rgba(0,0,0,0.2);
            display: flex;
            justify-content: space-between;
            align-items: center;
        }
        .card-link {
            color: inherit;
            text-decoration: none;
            padding: 8px 16px;
            border-radius: 6px;
            background: rgba(255,255,255,0.1);
            color: #fff;
            font-size: 13px;
            transition: all 0.3s;
        }
        .card-link:hover {
            background: rgba(255,255,255,0.2);
        }
        
        /* Footer */
        .footer {
            text-align: center;
            padding: 60px 40px;
            border-top: 1px solid rgba(255,255,255,0.1);
            margin-top: 60px;
        }
        .footer p {
            color: #666;
            font-size: 14px;
        }
        .footer a {
            color: #4CAF50;
            text-decoration: none;
        }
        
        /* Responsive */
        @media (max-width: 768px) {
            .header h1 { font-size: 32px; }
            .stats-bar { gap: 20px; }
            .stat-item .number { font-size: 24px; }
            .filter-bar { padding: 10px 20px; }
            .main-content { padding: 20px; }
            .examples-grid { grid-template-columns: 1fr; }
        }
    </style>
</head>
<body>
    <div class="header">
        <h1>BoxEngine WASM 绀轰緥涓績</h1>
        <p>鎺㈢储BoxEngine WASM鐨勫己澶у姛鑳斤紝浠庡熀纭€鍏ラ棬鍒伴珮绾х壒鏁堬紝鍖呭惈240+浜や簰寮忕ず渚?/p>
        <div class="stats-bar">
            <div class="stat-item">
                <div class="number">240</div>
                <div class="label">绀轰緥鎬绘暟</div>
            </div>
            <div class="stat-item">
                <div class="number">110</div>
                <div class="label">鍒嗙被</div>
            </div>
            <div class="stat-item">
                <div class="number">2000+</div>
                <div class="label">鍔熻兘鐐?/div>
            </div>
        </div>
    </div>
    
    <div class="filter-bar">
        <button class="filter-btn active" data-category="all">鍏ㄩ儴</button>
        <button class="filter-btn" data-category="basics">鍩虹鍏ラ棬</button>
        <button class="filter-btn" data-category="webgl">WebGL2</button>
        <button class="filter-btn" data-category="effects">瑙嗚鐗规晥</button>
        <button class="filter-btn" data-category="web">缃戦〉鏁堟灉</button>
        <button class="filter-btn" data-category="animation">鍔ㄧ敾绯荤粺</button>
        <button class="filter-btn" data-category="interaction">浜や簰鎺у埗</button>
        <button class="filter-btn" data-category="physics">鐗╃悊绮掑瓙</button>
        <button class="filter-btn" data-category="games">娓告垙</button>
        <button class="filter-btn" data-category="dataviz">鏁版嵁鍙鍖?/button>
        <button class="filter-btn" data-category="camera">鐩告満鎺у埗</button>
        <button class="filter-btn" data-category="scientific">绉戝妯℃嫙</button>
        <button class="filter-btn" data-category="shader">鐫€鑹插櫒</button>
        <button class="filter-btn" data-category="advanced">楂樼骇鍔熻兘</button>
    </div>
    
    <div class="main-content">
        <!-- 鍩虹鍏ラ棬 -->
        <div class="category-section" data-category="basics">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(76,175,80,0.2); color: #4CAF50;">馃摎</div>
                <div class="category-title">鍩虹鍏ラ棬</div>
                <div class="category-count">4 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="test-simple.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #2E7D32;">
                    <div class="card-preview"><span class="icon">馃幆</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-basic">鍩虹</span>
                            <span class="tag">鍏ラ棬</span>
                        </div>
                        <div class="card-title">蹇€熸祴璇?/div>
                        <div class="card-desc">鏈€绠€鍗曠殑BoxEngine绀轰緥锛?琛屼唬鐮佸垱寤虹涓€涓?D鍦烘櫙</div>
                        <div class="card-features">
                            <span class="feature">寮曟搸鍒濆鍖?/span>
                            <span class="feature">鍦烘櫙鍒涘缓</span>
                            <span class="feature">鍩虹娓叉煋</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="basic.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #1565C0;">
                    <div class="card-preview"><span class="icon">馃殌</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-basic">鍩虹</span>
                            <span class="tag">JS API</span>
                        </div>
                        <div class="card-title">JS API 鍩虹</div>
                        <div class="card-desc">浣跨敤JavaScript API鍒涘缓鍦烘櫙銆佺浉鏈恒€佺伅鍏夊拰缃戞牸鐗╀綋</div>
                        <div class="card-features">
                            <span class="feature">BoxEngine绫?/span>
                            <span class="feature">Scene绠＄悊</span>
                            <span class="feature">鐗╀綋鎿嶄綔</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="basic.php" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #6A1B9A;">
                    <div class="card-preview"><span class="icon">馃悩</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-basic">鍩虹</span>
                            <span class="tag">PHP</span>
                        </div>
                        <div class="card-title">PHP + WASM</div>
                        <div class="card-desc">鐢≒HP鐢熸垚3D鍦烘櫙鏁版嵁锛岄€氳繃JSON浼犻€掔粰JS娓叉煋</div>
                        <div class="card-features">
                            <span class="feature">PHP SDK</span>
                            <span class="feature">SceneBuilder</span>
                            <span class="feature">JSON浼犻€?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">闇€瑕丳HP</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="complete.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃幆</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">瀹屾暣搴旂敤</span>
                        </div>
                        <div class="card-title">瀹屾暣Web闆嗘垚</div>
                        <div class="card-desc">瀹屾暣鐨?D Web搴旂敤锛屽寘鍚満鏅鐞嗐€佸睘鎬х紪杈戙€佸鍑哄姛鑳?/div>
                        <div class="card-features">
                            <span class="feature">鍦烘櫙绠＄悊</span>
                            <span class="feature">灞炴€х紪杈?/span>
                            <span class="feature">JSON瀵煎嚭</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- WebGL2 -->
        <div class="category-section" data-category="webgl">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(33,150,243,0.2); color: #2196F3;">馃幃</div>
                <div class="category-title">WebGL2 娓叉煋</div>
                <div class="category-count">1 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="webgl2-demo.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃柤锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">WebGL2</span>
                        </div>
                        <div class="card-title">WebGL2 娓叉煋婕旂ず</div>
                        <div class="card-desc">WebGL2纭欢鍔犻€熸覆鏌擄紝鏀寔Phong鍏夌収銆佺汗鐞嗐€佸悗澶勭悊</div>
                        <div class="card-features">
                            <span class="feature">WebGL2</span>
                            <span class="feature">鐫€鑹插櫒</span>
                            <span class="feature">鐩告満鎺у埗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 瑙嗚鐗规晥 -->
        <div class="category-section" data-category="effects">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(233,30,99,0.2); color: #E91E63;">鉁?/div>
                <div class="category-title">瑙嗚鐗规晥</div>
                <div class="category-count">5 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="glow.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃挕</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">鍙戝厜鏁堟灉</div>
                        <div class="card-desc">鍔ㄦ€佸彂鍏夈€佽剦鍐层€侀鑹叉笎鍙樻晥鏋滐紝鏀寔澶氱棰滆壊妯″紡</div>
                        <div class="card-features">
                            <span class="feature">鍙戝厜寮哄害</span>
                            <span class="feature">鑴夊啿鍔ㄧ敾</span>
                            <span class="feature">棰滆壊妯″紡</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="trail.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃寠</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">鎷栧熬鏁堟灉</div>
                        <div class="card-desc">杩愬姩鐗╀綋浜х敓鎷栧熬杞ㄨ抗锛屾敮鎸佸绉嶈繍鍔ㄦā寮忓拰棰滆壊</div>
                        <div class="card-features">
                            <span class="feature">鎷栧熬闀垮害</span>
                            <span class="feature">杩愬姩妯″紡</span>
                            <span class="feature">琛板噺鎺у埗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="water.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃挧</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">姘撮潰娉㈠姩</div>
                        <div class="card-desc">妯℃嫙姘撮潰娉㈠姩鏁堟灉锛屾敮鎸佺偣鍑诲垱寤烘尝绾?/div>
                        <div class="card-features">
                            <span class="feature">娉㈡氮绫诲瀷</span>
                            <span class="feature">缃戞牸瀵嗗害</span>
                            <span class="feature">鐐瑰嚮娉㈢汗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="morphing.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃攧</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">褰㈠彉鍔ㄧ敾</div>
                        <div class="card-desc">鐗╀綋鍦ㄤ笉鍚屽舰鐘朵箣闂村钩婊戣繃娓＄殑褰㈠彉鏁堟灉</div>
                        <div class="card-features">
                            <span class="feature">褰㈢姸鍒囨崲</span>
                            <span class="feature">褰㈠彉閫熺巼</span>
                            <span class="feature">鑷姩寰幆</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="loading.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">鈴?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">3D鍔犺浇鍔ㄧ敾</div>
                        <div class="card-desc">澶氱3D鍔犺浇鍔ㄧ敾鏁堟灉锛岄€傚悎椤甸潰鍔犺浇绛夊緟</div>
                        <div class="card-features">
                            <span class="feature">6绉嶆牱寮?/span>
                            <span class="feature">杩涘害鏉?/span>
                            <span class="feature">鐗╀綋鏁伴噺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 缃戦〉鏁堟灉 -->
        <div class="category-section" data-category="web">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(33,150,243,0.2); color: #2196F3;">馃寪</div>
                <div class="category-title">缃戦〉鏁堟灉</div>
                <div class="category-count">3 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="scroll3d.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #BF360C;">
                    <div class="card-preview"><span class="icon">馃摐</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">缃戦〉</span>
                        </div>
                        <div class="card-title">3D婊氬姩瑙嗗樊</div>
                        <div class="card-desc">椤甸潰婊氬姩鎺у埗3D鍦烘櫙鍙樺寲锛屽垱閫犳繁搴﹁宸晥鏋?/div>
                        <div class="card-features">
                            <span class="feature">婊氬姩鎺у埗</span>
                            <span class="feature">瑙嗗樊鏁堟灉</span>
                            <span class="feature">澶氬満鏅?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="dashboard.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃搳</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">缃戦〉</span>
                        </div>
                        <div class="card-title">3D鏁版嵁浠〃鐩?/div>
                        <div class="card-desc">鐢?D鏌辩姸鍥惧睍绀烘暟鎹紝鏀寔瀹炴椂鏇存柊鍜屽姩鎬佷氦浜?/div>
                        <div class="card-features">
                            <span class="feature">3D鏌辩姸鍥?/span>
                            <span class="feature">瀹炴椂鏁版嵁</span>
                            <span class="feature">渚ц竟鏍?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="text3d.html" class="example-card" style="--card-color-1: #FFC107; --card-color-2: #FF6F00;">
                    <div class="card-preview"><span class="icon">馃敜</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">缃戦〉</span>
                        </div>
                        <div class="card-title">3D鏂囧瓧鏁堟灉</div>
                        <div class="card-desc">鏂囧瓧鐨?D鍔ㄧ敾鏁堟灉锛屾敮鎸佹尝娴€佹棆杞€佸脊璺崇瓑鍔ㄧ敾</div>
                        <div class="card-features">
                            <span class="feature">鑷畾涔夋枃瀛?/span>
                            <span class="feature">6绉嶅姩鐢?/span>
                            <span class="feature">棰滆壊妯″紡</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 鍔ㄧ敾绯荤粺 -->
        <div class="category-section" data-category="animation">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(0,188,212,0.2); color: #00BCD4;">馃幀</div>
                <div class="category-title">鍔ㄧ敾绯荤粺</div>
                <div class="category-count">2 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="animation.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃幁</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鍔ㄧ敾</span>
                        </div>
                        <div class="card-title">鍔ㄧ敾绯荤粺</div>
                        <div class="card-desc">鍏抽敭甯у姩鐢汇€佺紦鍔ㄥ嚱鏁般€佽建閬撳姩鐢荤瓑鍔ㄧ敾鍔熻兘</div>
                        <div class="card-features">
                            <span class="feature">鏃嬭浆鍔ㄧ敾</span>
                            <span class="feature">寮硅烦鍔ㄧ敾</span>
                            <span class="feature">缂撳姩鍑芥暟</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="physics.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃挜</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐗╃悊</span>
                        </div>
                        <div class="card-title">鐗╃悊妯℃嫙</div>
                        <div class="card-desc">閲嶅姏銆佺鎾炪€佸脊鎬х瓑鐗╃悊妯℃嫙鏁堟灉</div>
                        <div class="card-features">
                            <span class="feature">閲嶅姏妯℃嫙</span>
                            <span class="feature">纰版挒妫€娴?/span>
                            <span class="feature">寮规€х郴鏁?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 浜や簰鎺у埗 -->
        <div class="category-section" data-category="interaction">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(255,152,0,0.2); color: #FF9800;">馃幃</div>
                <div class="category-title">浜や簰鎺у埗</div>
                <div class="category-count">2 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="interaction.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃柋锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">浜や簰</span>
                        </div>
                        <div class="card-title">浜や簰鎺у埗</div>
                        <div class="card-desc">鐗╀綋閫夋嫨銆佸彉鎹€侀敭鐩樻帶鍒躲€侀紶鏍囨嫋鎷界瓑浜や簰鍔熻兘</div>
                        <div class="card-features">
                            <span class="feature">鐗╀綋閫夋嫨</span>
                            <span class="feature">閿洏蹇嵎閿?/span>
                            <span class="feature">鎷栨嫿鎺у埗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="materials.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #BF360C;">
                    <div class="card-preview"><span class="icon">馃帹</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鏉愯川</span>
                        </div>
                        <div class="card-title">鏉愯川绯荤粺</div>
                        <div class="card-desc">閲戝睘銆佸鏂欍€佺幓鐠冪瓑鏉愯川鏁堟灉锛屾敮鎸佸弬鏁拌皟鑺?/div>
                        <div class="card-features">
                            <span class="feature">鏉愯川棰勮</span>
                            <span class="feature">閲戝睘搴﹁皟鑺?/span>
                            <span class="feature">閫忔槑搴?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 鐗╃悊绮掑瓙 -->
        <div class="category-section" data-category="physics">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(156,39,176,0.2); color: #9C27B0;">馃巻</div>
                <div class="category-title">鐗╃悊绮掑瓙</div>
                <div class="category-count">1 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="particles.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃巻</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">绮掑瓙</span>
                        </div>
                        <div class="card-title">绮掑瓙绯荤粺</div>
                        <div class="card-desc">鐏劙銆佺儫闆俱€侀洩鑺辩瓑绮掑瓙鏁堟灉锛屾敮鎸佸绉嶅彂灏勬ā寮?/div>
                        <div class="card-features">
                            <span class="feature">绮掑瓙棰勮</span>
                            <span class="feature">鍙戝皠閫熺巼</span>
                            <span class="feature">棰滆壊娓愬彉</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 楂樼骇鍔熻兘 -->
        <div class="category-section" data-category="advanced">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(244,67,54,0.2); color: #f44336;">鈿?/div>
                <div class="category-title">楂樼骇鍔熻兘</div>
                <div class="category-count">3 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="serialization.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">馃捑</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">鏁版嵁</span>
                        </div>
                        <div class="card-title">鍦烘櫙搴忓垪鍖?/div>
                        <div class="card-desc">鍦烘櫙瀵煎嚭/瀵煎叆銆佹湰鍦板瓨鍌ㄣ€佹枃浠朵笅杞?鍔犺浇</div>
                        <div class="card-features">
                            <span class="feature">JSON瀵煎嚭</span>
                            <span class="feature">鏈湴瀛樺偍</span>
                            <span class="feature">鏂囦欢鎿嶄綔</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="performance.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃搱</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">鎬ц兘</span>
                        </div>
                        <div class="card-title">鎬ц兘浼樺寲</div>
                        <div class="card-desc">鎬ц兘鐩戞帶銆佸帇鍔涙祴璇曘€佹覆鏌撲紭鍖栫瓑楂樼骇鍔熻兘</div>
                        <div class="card-features">
                            <span class="feature">鎬ц兘鎸囨爣</span>
                            <span class="feature">鍘嬪姏娴嬭瘯</span>
                            <span class="feature">娓叉煋浼樺寲</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="test.html" class="example-card" style="--card-color-1: #607D8B; --card-color-2: #263238;">
                    <div class="card-preview"><span class="icon">馃И</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">娴嬭瘯</span>
                        </div>
                        <div class="card-title">鍔熻兘娴嬭瘯</div>
                        <div class="card-desc">BoxEngine鍚勯」鍔熻兘鐨勭患鍚堟祴璇曢〉闈?/div>
                        <div class="card-features">
                            <span class="feature">鍔熻兘娴嬭瘯</span>
                            <span class="feature">API楠岃瘉</span>
                            <span class="feature">鍏煎鎬?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 娓告垙 -->
        <div class="category-section" data-category="games">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(255,87,34,0.2); color: #FF5722;">馃幃</div>
                <div class="category-title">娓告垙</div>
                <div class="category-count">8 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="maze.html" class="example-card" style="--card-color-1: #795548; --card-color-2: #3E2723;">
                    <div class="card-preview"><span class="icon">馃彴</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D杩峰娓告垙</div>
                        <div class="card-desc">绗竴浜虹О瑙嗚鐨?D杩峰鎺㈢储娓告垙锛屾敮鎸乄ASD绉诲姩鍜岄紶鏍囨帶鍒?/div>
                        <div class="card-features">
                            <span class="feature">绋嬪簭鐢熸垚</span>
                            <span class="feature">绗竴浜虹О</span>
                            <span class="feature">鏀堕泦绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="breakout.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #BF360C;">
                    <div class="card-preview"><span class="icon">馃П</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D寮圭悆娓告垙</div>
                        <div class="card-desc">缁忓吀鐨勬墦鐮栧潡娓告垙鐨?D鐗堟湰锛岄紶鏍囨帶鍒舵尅鏉?/div>
                        <div class="card-features">
                            <span class="feature">鐗╃悊纰版挒</span>
                            <span class="feature">鍏冲崱绯荤粺</span>
                            <span class="feature">寰楀垎缁熻</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="fps-game.html" class="example-card" style="--card-color-1: #F44336; --card-color-2: #B71C1C;">
                    <div class="card-preview"><span class="icon">馃敨</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">FPS灏勫嚮娓告垙</div>
                        <div class="card-desc">绗竴浜虹О灏勫嚮娓告垙锛屾敮鎸侀紶鏍囩瀯鍑嗐€佸皠鍑汇€佹晫浜篈I</div>
                        <div class="card-features">
                            <span class="feature">榧犳爣鐬勫噯</span>
                            <span class="feature">鏁屼汉AI</span>
                            <span class="feature">寮硅嵂绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="platformer.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">馃弮</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D骞冲彴璺宠穬</div>
                        <div class="card-desc">3D骞冲彴璺宠穬娓告垙锛屾敹闆嗘槦鏄熼€氬叧锛屽皬蹇冩帀钀?</div>
                        <div class="card-features">
                            <span class="feature">閲嶅姏鐗╃悊</span>
                            <span class="feature">鍏冲崱璁捐</span>
                            <span class="feature">鏀堕泦绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="racing.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃弾锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D璧涜溅绔為€?/div>
                        <div class="card-desc">3D璧涜溅绔為€熸父鎴忥紝鏀寔婕傜Щ銆佸湀鏁扮粺璁°€佸皬鍦板浘</div>
                        <div class="card-features">
                            <span class="feature">杞﹁締鐗╃悊</span>
                            <span class="feature">璧涢亾绯荤粺</span>
                            <span class="feature">璁℃椂鍣?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="tower-defense.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃椉</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D濉旈槻娓告垙</div>
                        <div class="card-desc">缁忓吀濉旈槻娓告垙锛屽缓閫犻槻寰″鎶靛尽鏁屼汉娉㈡杩涙敾</div>
                        <div class="card-features">
                            <span class="feature">澶氱闃插尽濉?/span>
                            <span class="feature">娉㈡绯荤粺</span>
                            <span class="feature">鍗囩骇绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="rpg-character.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">RPG瑙掕壊绯荤粺</div>
                        <div class="card-desc">RPG瑙掕壊鎵紨娓告垙锛屽寘鍚妧鑳界郴缁熴€佷换鍔＄郴缁熴€丯PC瀵硅瘽</div>
                        <div class="card-features">
                            <span class="feature">鎶€鑳界郴缁?/span>
                            <span class="feature">浠诲姟杩借釜</span>
                            <span class="feature">鑳屽寘绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="basketball.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #D84315;">
                    <div class="card-preview"><span class="icon">馃弨</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D绡悆娓告垙</div>
                        <div class="card-desc">3D绡悆鎶曠娓告垙锛岃搫鍔涙姇绡紝杩炵画鍛戒腑鍔犲垎</div>
                        <div class="card-features">
                            <span class="feature">钃勫姏绯荤粺</span>
                            <span class="feature">鐗╃悊鎶曠</span>
                            <span class="feature">寰楀垎缁熻</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="match3.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃拵</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">涓夋秷鐩婃櫤</div>
                        <div class="card-desc">缁忓吀涓夋秷娓告垙锛屼氦鎹㈠疂鐭虫秷闄わ紝杩炲嚮鍔犲垎锛岀洰鏍囧垎鏁拌繃鍏?/div>
                        <div class="card-features">
                            <span class="feature">鍖归厤娑堥櫎</span>
                            <span class="feature">杩炲嚮绯荤粺</span>
                            <span class="feature">杩囧叧鐩爣</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="card-game.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃儚</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">鍗＄墝瀵规垬</div>
                        <div class="card-desc">鍥炲悎鍒跺崱鐗屾父鎴忥紝鏀堕泦鍗＄墝锛岀瓥鐣ュ鎴橈紝娉曞姏绯荤粺</div>
                        <div class="card-features">
                            <span class="feature">鍗＄墝绯荤粺</span>
                            <span class="feature">鍥炲悎鎴樻枟</span>
                            <span class="feature">娉曞姏绠＄悊</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="strategy.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #BF360C;">
                    <div class="card-preview"><span class="icon">鈿旓笍</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">鍗虫椂鎴樼暐</div>
                        <div class="card-desc">RTS鍗虫椂鎴樼暐娓告垙锛屽缓閫犲熀鍦帮紝璁粌鍗曚綅锛屽嚮璐ユ晫浜?/div>
                        <div class="card-features">
                            <span class="feature">鍗曚綅绠＄悊</span>
                            <span class="feature">璧勬簮閲囬泦</span>
                            <span class="feature">AI鏁屼汉</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="city-builder.html" class="example-card" style="--card-color-1: #607D8B; --card-color-2: #263238;">
                    <div class="card-preview"><span class="icon">馃彊锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">鍩庡競寤洪€?/div>
                        <div class="card-desc">鍩庡競寤鸿妯℃嫙锛岃鍒掗亾璺紝寤洪€犲缓绛戯紝绠＄悊浜哄彛</div>
                        <div class="card-features">
                            <span class="feature">缃戞牸绯荤粺</span>
                            <span class="feature">璧勬簮缁忔祹</span>
                            <span class="feature">浜哄彛绠＄悊</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="shmup.html" class="example-card" style="--card-color-1: #F44336; --card-color-2: #B71C1C;">
                    <div class="card-preview"><span class="icon">馃殌</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">绾电増灏勫嚮</div>
                        <div class="card-desc">缁忓吀绾电増灏勫嚮娓告垙锛岃嚜鍔ㄥ皠鍑伙紝韬查伩寮瑰箷锛岀伀鍔涘崌绾?/div>
                        <div class="card-features">
                            <span class="feature">娉㈡鏁屼汉</span>
                            <span class="feature">鐏姏绯荤粺</span>
                            <span class="feature">閬撳叿鎺夎惤</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="rhythm.html" class="example-card" style="--card-color-1: #FF4081; --card-color-2: #C51162;">
                    <div class="card-preview"><span class="icon">馃幍</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">闊充箰鑺傚</div>
                        <div class="card-desc">鑺傚闊充箰娓告垙锛岃窡闅忚妭鎷嶇偣鍑伙紝Perfect/Great鍒ゅ畾</div>
                        <div class="card-features">
                            <span class="feature">鑺傛媿绯荤粺</span>
                            <span class="feature">绮惧噯鍒ゅ畾</span>
                            <span class="feature">杩炲嚮鍔犲垎</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="data-viz.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃搳</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">3D鏁版嵁鍙鍖?/div>
                        <div class="card-desc">浜や簰寮?D鏌辩姸鍥撅紝澶氭暟鎹泦鍒囨崲锛屽疄鏃跺姩鐢?/div>
                        <div class="card-features">
                            <span class="feature">鏁版嵁鍒囨崲</span>
                            <span class="feature">鍔ㄦ€佸浘琛?/span>
                            <span class="feature">鍥句緥缁熻</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="product-config.html" class="example-card" style="--card-color-1: #3F51B5; --card-color-2: #1A237E;">
                    <div class="card-preview"><span class="icon">馃帹</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">浜у搧閰嶇疆鍣?/div>
                        <div class="card-desc">3D浜у搧瀹氬埗锛岄鑹?灏哄/鏉愯川閫夋嫨锛屽疄鏃堕瑙?/div>
                        <div class="card-features">
                            <span class="feature">鏉愯川鍒囨崲</span>
                            <span class="feature">棰滆壊閫夋嫨</span>
                            <span class="feature">3D鏃嬭浆</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                <a href="maze.html" class="example-card" style="--card-color-1: #795548; --card-color-2: #3E2723;">
                    <div class="card-preview"><span class="icon">馃弮</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">3D杩峰鎺㈢储</div>
                        <div class="card-desc">绗竴浜虹О杩峰娓告垙锛岄殢鏈虹敓鎴愶紝灏忓湴鍥惧鑸?/div>
                        <div class="card-features">
                            <span class="feature">闅忔満鐢熸垚</span>
                            <span class="feature">绗竴浜虹О</span>
                            <span class="feature">灏忓湴鍥?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="sandbox.html" class="example-card" style="--card-color-1: #FFC107; --card-color-2: #FF6F00;">
                    <div class="card-preview"><span class="icon">馃彈锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">娌欑洅寤洪€?/div>
                        <div class="card-desc">鑷敱寤洪€犳父鎴忥紝鏀剧疆/鐮村潖/娑傝壊锛屽绉嶉鑹叉柟鍧?/div>
                        <div class="card-features">
                            <span class="feature">鏀剧疆绯荤粺</span>
                            <span class="feature">棰滆壊閫夋嫨</span>
                            <span class="feature">鑷敱寤洪€?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="breakout.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃П</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">娓告垙</span>
                        </div>
                        <div class="card-title">鐗╃悊寮圭悆</div>
                        <div class="card-desc">缁忓吀鎵撶爾鍧楁父鎴忥紝鎸℃澘鍙嶅脊锛屽鍏冲崱鎸戞垬</div>
                        <div class="card-features">
                            <span class="feature">鐗╃悊鍙嶅脊</span>
                            <span class="feature">鐮栧潡娑堥櫎</span>
                            <span class="feature">鍏冲崱绯荤粺</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="virtual-tour.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃彌锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">铏氭嫙灞曞巺</div>
                        <div class="card-desc">3D铏氭嫙鍗氱墿棣嗭紝澶氬睍鍘呭垏鎹紝灞曞搧浜や簰</div>
                        <div class="card-features">
                            <span class="feature">澶氬睍鍘?/span>
                            <span class="feature">灞曞搧璇︽儏</span>
                            <span class="feature">鑷姩婕父</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="education.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">馃摎</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">3D鏁欒偛妯″瀷</div>
                        <div class="card-desc">浜轰綋楠ㄩ瀛︿範锛屽垎姝ヨ绋嬶紝3D妯″瀷灞曠ず</div>
                        <div class="card-features">
                            <span class="feature">璇剧▼绯荤粺</span>
                            <span class="feature">3D妯″瀷</span>
                            <span class="feature">杩涘害杩借釜</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>

                <a href="tycoon.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃彧</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">妯℃嫙缁忚惀</div>
                        <div class="card-desc">搴楅摵缁忚惀妯℃嫙锛岃喘涔拌鏂斤紝璧氬彇閲戝竵</div>
                        <div class="card-features">
                            <span class="feature">璁炬柦璐拱</span>
                            <span class="feature">缁忔祹绯荤粺</span>
                            <span class="feature">浜嬩欢鏃ュ織</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 寮曟搸鍔熻兘 -->
        <div class="category-section" data-category="features">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(156,39,176,0.2); color: #9C27B0;">鈿?/div>
                <div class="category-title">寮曟搸鍔熻兘</div>
                <div class="category-count">4 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="features-demo.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">鈿?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">寮曟搸</span>
                        </div>
                        <div class="card-title">鍔熻兘婕旂ず</div>
                        <div class="card-desc">灞曠ず鎵€鏈夋柊鍔熻兘锛欼nstancedMesh銆丼tandardMaterial銆乀ween鍔ㄧ敾銆丷aycaster</div>
                        <div class="card-features">
                            <span class="feature">InstancedMesh</span>
                            <span class="feature">Tween鍔ㄧ敾</span>
                            <span class="feature">Raycaster</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="animation.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃幀</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">寮曟搸</span>
                        </div>
                        <div class="card-title">鍔ㄧ敾绯荤粺</div>
                        <div class="card-desc">Tween缂撳姩銆佸叧閿抚鍔ㄧ敾銆侀楠煎姩鐢绘紨绀?/div>
                        <div class="card-features">
                            <span class="feature">Tween缂撳姩</span>
                            <span class="feature">鍏抽敭甯?/span>
                            <span class="feature">Mixer</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="benchmark.html" class="example-card" style="--card-color-1: #FF6600; --card-color-2: #CC5200;">
                    <div class="card-preview"><span class="icon">馃搳</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">寮曟搸</span>
                        </div>
                        <div class="card-title">鎬ц兘鍩哄噯娴嬭瘯</div>
                        <div class="card-desc">瀵规瘮浼樺寲鍓嶅悗鎬ц兘锛孖nstancedMesh銆佽閿ヨ鍓€丩OD娴嬭瘯</div>
                        <div class="card-features">
                            <span class="feature">鎬ц兘瀵规瘮</span>
                            <span class="feature">浼樺寲娴嬭瘯</span>
                            <span class="feature">鍐呭瓨鍒嗘瀽</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="particles.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃巻</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">寮曟搸</span>
                        </div>
                        <div class="card-title">绮掑瓙绯荤粺</div>
                        <div class="card-desc">澶氱绮掑瓙鏁堟灉锛氱伀鐒般€佺儫闆俱€佺伀鑺便€侀洩鑺便€佸柗娉夈€佹槦绯?/div>
                        <div class="card-features">
                            <span class="feature">绮掑瓙鍙戝皠鍣?/span>
                            <span class="feature">澶氱鏁堟灉</span>
                            <span class="feature">鎬ц兘浼樺寲</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 楂樼骇鐗规晥 -->
        <div class="category-section" data-category="effects">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(0,188,212,0.2); color: #00BCD4;">馃帹</div>
                <div class="category-title">楂樼骇鐗规晥</div>
                <div class="category-count">5 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="water.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃寠</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">姘撮潰娓叉煋</div>
                        <div class="card-desc">鍔ㄦ€佹按闈㈡晥鏋滐紝娉㈡氮鍙傛暟璋冭妭锛屽矝灞垮満鏅?/div>
                        <div class="card-features">
                            <span class="feature">娉㈡氮鍔ㄧ敾</span>
                            <span class="feature">鍙傛暟璋冭妭</span>
                            <span class="feature">3D鍦烘櫙</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="sky-weather.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃尋锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">澶╃┖涓庡ぉ姘?/div>
                        <div class="card-desc">鍔ㄦ€佸ぉ绌虹郴缁燂紝鏃堕棿鍙樺寲锛屽ぉ姘旀晥鏋滐紙鏅?浜?闆?闆級</div>
                        <div class="card-features">
                            <span class="feature">鏃堕棿绯荤粺</span>
                            <span class="feature">澶╂皵鏁堟灉</span>
                            <span class="feature">鍔ㄦ€佷簯灞?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="audio-viz.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃幍</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">闊抽鍙鍖?/div>
                        <div class="card-desc">澶氱闊抽鍙鍖栨ā寮忥細棰戣氨鏌辩姸鍥俱€佸渾褰㈤璋便€佹尝褰?/div>
                        <div class="card-features">
                            <span class="feature">棰戣氨鍒嗘瀽</span>
                            <span class="feature">澶氱妯″紡</span>
                            <span class="feature">鍔ㄦ€佹晥鏋?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="shader-effects.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">鉁?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">鐫€鑹插櫒鏁堟灉</div>
                        <div class="card-desc">8绉嶉珮绾х潃鑹插櫒鏁堟灉锛氬叏鎭€佹憾瑙ｃ€佸彂鍏夈€佹壂鎻忕嚎绛?/div>
                        <div class="card-features">
                            <span class="feature">鍏ㄦ伅鎶曞奖</span>
                            <span class="feature">婧惰В鏁堟灉</span>
                            <span class="feature">鑹插僵鍋忕Щ</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="physics.html" class="example-card" style="--card-color-1: #FF5722; --card-color-2: #BF360C;">
                    <div class="card-preview"><span class="icon">鈿涳笍</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">鐗规晥</span>
                        </div>
                        <div class="card-title">鐗╃悊妯℃嫙</div>
                        <div class="card-desc">瀹炴椂鐗╃悊寮曟搸锛氶噸鍔涖€佸脊鍔涖€佺鎾炪€佺垎鐐告晥鏋?/div>
                        <div class="card-features">
                            <span class="feature">鍒氫綋鐗╃悊</span>
                            <span class="feature">纰版挒妫€娴?/span>
                            <span class="feature">鐖嗙偢鏁堟灉</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 鏁版嵁鍙鍖?-->
        <div class="category-section" data-category="dataviz">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(0,188,212,0.2); color: #00BCD4;">馃搳</div>
                <div class="category-title">鏁版嵁鍙鍖?/div>
                <div class="category-count">2 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="chart3d.html" class="example-card" style="--card-color-1: #00BCD4; --card-color-2: #006064;">
                    <div class="card-preview"><span class="icon">馃搳</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鏁版嵁</span>
                        </div>
                        <div class="card-title">3D鏌辩姸鍥?/div>
                        <div class="card-desc">浜や簰寮?D鏌辩姸鍥撅紝鏀寔鍔ㄧ敾杩囨浮鍜屽绉嶉鑹叉ā寮?/div>
                        <div class="card-features">
                            <span class="feature">鍔ㄧ敾杩囨浮</span>
                            <span class="feature">鏁版嵁鏇存柊</span>
                            <span class="feature">棰滆壊妯″紡</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="dashboard.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃搱</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-advanced">楂樼骇</span>
                            <span class="tag">鏁版嵁</span>
                        </div>
                        <div class="card-title">3D鏁版嵁浠〃鐩?/div>
                        <div class="card-desc">瀹屾暣鐨勬暟鎹华琛ㄧ洏锛岀粨鍚?D UI鍜?D鍙鍖?/div>
                        <div class="card-features">
                            <span class="feature">渚ц竟鏍?/span>
                            <span class="feature">瀹炴椂鏁版嵁</span>
                            <span class="feature">澶氬浘琛?/span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 鐩告満鎺у埗 -->
        <div class="category-section" data-category="camera">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(76,175,80,0.2); color: #4CAF50;">馃帴</div>
                <div class="category-title">鐩告満鎺у埗</div>
                <div class="category-count">1 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="camera.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">馃帴</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐩告満</span>
                        </div>
                        <div class="card-title">鐩告満鎺у埗婕旂ず</div>
                        <div class="card-desc">杞ㄩ亾銆佺涓€浜虹О銆侀琛屻€佽窡闅忓洓绉嶇浉鏈烘帶鍒舵ā寮?/div>
                        <div class="card-features">
                            <span class="feature">杞ㄩ亾鎺у埗</span>
                            <span class="feature">绗竴浜虹О</span>
                            <span class="feature">椋炶妯″紡</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 绉戝妯℃嫙 -->
        <div class="category-section" data-category="scientific">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(156,39,176,0.2); color: #9C27B0;">馃敩</div>
                <div class="category-title">绉戝妯℃嫙</div>
                <div class="category-count">1 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="solar.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃實</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">绉戝</span>
                        </div>
                        <div class="card-title">澶槼绯绘ā鎷?/div>
                        <div class="card-desc">鍏ぇ琛屾槦鐨勮建閬撹繍鍔ㄦā鎷燂紝鍖呭惈鐪熷疄姣斾緥鍜岄€熷害</div>
                        <div class="card-features">
                            <span class="feature">杞ㄩ亾杩愬姩</span>
                            <span class="feature">琛屾槦鏁版嵁</span>
                            <span class="feature">鏃堕棿鎺у埗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 鐫€鑹插櫒 -->
        <div class="category-section" data-category="shader">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(233,30,99,0.2); color: #E91E63;">馃帹</div>
                <div class="category-title">鐫€鑹插櫒鏁堟灉</div>
                <div class="category-count">1 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="texture.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃帹</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag difficulty-intermediate">涓骇</span>
                            <span class="tag">鐫€鑹插櫒</span>
                        </div>
                        <div class="card-title">绋嬪簭鍖栫汗鐞?/div>
                        <div class="card-desc">8绉嶇▼搴忓寲绾圭悊鏁堟灉锛氭鐩樻牸銆佹笎鍙樸€佸櫔澹般€佹尝娴€佺瓑绂诲瓙绛?/div>
                        <div class="card-features">
                            <span class="feature">绋嬪簭鐢熸垚</span>
                            <span class="feature">瀹炴椂璁＄畻</span>
                            <span class="feature">鑹插僵鎺у埗</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
        
        <!-- 3D搴旂敤 -->
        <div class="category-section" data-category="apps">
            <div class="category-header">
                <div class="category-icon" style="background: rgba(255,152,0,0.2); color: #FF9800;">馃寪</div>
                <div class="category-title">3D搴旂敤</div>
                <div class="category-count">5 涓ず渚?/div>
            </div>
            <div class="examples-grid">
                <a href="model-viewer.html" class="example-card" style="--card-color-1: #FF9800; --card-color-2: #E65100;">
                    <div class="card-preview"><span class="icon">馃幁</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">3D瑙掕壊鏌ョ湅鍣?/div>
                        <div class="card-desc">楠ㄩ瑙掕壊妯″瀷鏌ョ湅锛屽姩鐢婚瑙堬紝閮ㄤ欢楂樹寒</div>
                        <div class="card-features">
                            <span class="feature">楠ㄩ绯荤粺</span>
                            <span class="feature">鍔ㄧ敾鎾斁</span>
                            <span class="feature">閮ㄤ欢閫夋嫨</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="globe.html" class="example-card" style="--card-color-1: #2196F3; --card-color-2: #0D47A1;">
                    <div class="card-preview"><span class="icon">馃實</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">3D鍦扮悆浠?/div>
                        <div class="card-desc">浜や簰寮忓湴鐞冩ā鍨嬶紝鍩庡競鏍囪锛屽ぇ姘斿眰鏁堟灉</div>
                        <div class="card-features">
                            <span class="feature">鍦扮悆娓叉煋</span>
                            <span class="feature">浣嶇疆鏍囪</span>
                            <span class="feature">鏄熺┖鑳屾櫙</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="procedural.html" class="example-card" style="--card-color-1: #4CAF50; --card-color-2: #1B5E20;">
                    <div class="card-preview"><span class="icon">馃尣</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">绋嬪簭鍖栫敓鎴?/div>
                        <div class="card-desc">鍦板舰銆佸湴鐗€佸煄甯傜▼搴忓寲鐢熸垚锛屽弬鏁板彲璋?/div>
                        <div class="card-features">
                            <span class="feature">鍣０绠楁硶</span>
                            <span class="feature">澶氱绫诲瀷</span>
                            <span class="feature">鍙傛暟璋冭妭</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="virtual-tour.html" class="example-card" style="--card-color-1: #9C27B0; --card-color-2: #4A148C;">
                    <div class="card-preview"><span class="icon">馃彌锔?/span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">铏氭嫙灞曞巺</div>
                        <div class="card-desc">3D铏氭嫙鍗氱墿棣嗭紝澶氬睍鍘呭垏鎹紝灞曞搧浜や簰</div>
                        <div class="card-features">
                            <span class="feature">澶氬睍鍘?/span>
                            <span class="feature">灞曞搧璇︽儏</span>
                            <span class="feature">鑷姩婕父</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
                
                <a href="product-config.html" class="example-card" style="--card-color-1: #E91E63; --card-color-2: #880E4F;">
                    <div class="card-preview"><span class="icon">馃帹</span></div>
                    <div class="card-content">
                        <div class="card-tags">
                            <span class="tag">搴旂敤</span>
                        </div>
                        <div class="card-title">浜у搧閰嶇疆鍣?/div>
                        <div class="card-desc">3D浜у搧瀹氬埗锛岄鑹?灏哄/鏉愯川閫夋嫨锛屽疄鏃堕瑙?/div>
                        <div class="card-features">
                            <span class="feature">鏉愯川鍒囨崲</span>
                            <span class="feature">棰滆壊閫夋嫨</span>
                            <span class="feature">3D鏃嬭浆</span>
                        </div>
                    </div>
                    <div class="card-footer">
                        <span style="color: #666; font-size: 12px;">鐩存帴鎵撳紑</span>
                        <span class="card-link">鏌ョ湅绀轰緥 鈫?/span>
                    </div>
                </a>
            </div>
        </div>
    </div>
    
    <div class="footer">
        <p>BoxEngine WASM - 楂樻€ц兘3D寮曟搸</p>
        <p style="margin-top: 10px;">
            <a href="https://github.com/boxuniverse/boxengine">GitHub</a> 路 
            <a href="docs/API.md">API鏂囨。</a> 路 
            <a href="docs/QUICKSTART.md">蹇€熷紑濮?/a>
        </p>
    </div>
    
    <script>
        // Filter functionality
        document.querySelectorAll('.filter-btn').forEach(btn => {
            btn.addEventListener('click', () => {
                document.querySelectorAll('.filter-btn').forEach(b => b.classList.remove('active'));
                btn.classList.add('active');
                
                const category = btn.dataset.category;
                document.querySelectorAll('.category-section').forEach(section => {
                    if (category === 'all' || section.dataset.category === category) {
                        section.style.display = 'block';
                    } else {
                        section.style.display = 'none';
                    }
                });
            });
        });
        
        // Card click
        document.querySelectorAll('.example-card').forEach(card => {
            card.addEventListener('click', (e) => {
                if (e.target.tagName !== 'A') {
                    card.click();
                }
            });
        });
    </script>
</body>
</html>
