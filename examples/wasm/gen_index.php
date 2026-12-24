<?php
// Write the complete index.php directly from PHP to avoid encoding issues
$examples = [
    "basics" => [
        ["f"=>"basic","i"=>"📘","t"=>"基础示例","d"=>"BoxEngine基础使用，创建场景、相机、物体","tg"=>["基础"],"ft"=>["场景管理","基础渲染"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"webgl2-demo","i"=>"🎮","t"=>"WebGL2演示","d"=>"WebGL2渲染特性展示","tg"=>["WebGL2"],"ft"=>["WebGL2","现代渲染"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"webgpu","i"=>"⚡","t"=>"WebGPU演示","d"=>"下一代图形API高性能渲染","tg"=>["WebGPU"],"ft"=>["WebGPU","计算着色器"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"webxr","i"=>"🥽","t"=>"WebXR演示","d"=>"VR/AR沉浸式体验","tg"=>["WebXR"],"ft"=>["VR支持","AR支持"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"complete","i"=>"🔧","t"=>"完整示例","d"=>"完整引擎功能演示","tg"=>["综合"],"ft"=>["场景管理","灯光系统","材质系统"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"terrain","i"=>"🏔️","t"=>"地形系统","d"=>"高度图地形生成与渲染","tg"=>["地形"],"ft"=>["高度图","LOD"],"c"=>["#795548","#3E2723"]],
        ["f"=>"text3d","i"=>"📝","t"=>"3D文本","d"=>"3D文字渲染与动画","tg"=>["文本"],"ft"=>["3D文本","动画"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"vegetation","i"=>"🌲","t"=>"植被系统","d"=>"树木草地程序化生成","tg"=>["植被"],"ft"=>["程序化","风场"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"test","i"=>"🧪","t"=>"功能测试","d"=>"引擎功能测试","tg"=>["测试"],"ft"=>["单元测试"],"c"=>["#607D8B","#263238"]],
        ["f"=>"test-simple","i"=>"✅","t"=>"简单测试","d"=>"基础功能验证","tg"=>["测试"],"ft"=>["快速测试"],"c"=>["#9E9E9E","#424242"]],
    ],
    "effects" => [
        ["f"=>"water","i"=>"🌊","t"=>"水面渲染","d"=>"动态水面效果，波浪参数调节","tg"=>["特效"],"ft"=>["波浪动画","参数调节","3D场景"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"advanced-water","i"=>"🌊","t"=>"高级水面","d"=>"高级水面渲染，反射折射","tg"=>["特效"],"ft"=>["反射","折射","波浪"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"ocean","i"=>"🌊","t"=>"海洋渲染","d"=>"大规模海洋模拟","tg"=>["特效"],"ft"=>["波浪","泡沫","反射"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"sky-weather","i"=>"🌤️","t"=>"天空与天气","d"=>"动态天空系统，天气效果","tg"=>["特效"],"ft"=>["时间系统","天气效果","动态云层"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"shader-effects","i"=>"🎨","t"=>"着色器效果","d"=>"8种高级着色器效果","tg"=>["特效"],"ft"=>["全息投影","溶解效果","色彩偏移"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"physics","i"=>"⚛️","t"=>"物理模拟","d"=>"实时物理引擎","tg"=>["特效"],"ft"=>["刚体物理","碰撞检测","爆炸效果"],"c"=>["#FF5722","#BF360C"]],
        ["f"=>"advanced-shadows","i"=>"🌑","t"=>"高级阴影","d"=>"阴影贴图、PCF软阴影","tg"=>["特效"],"ft"=>["阴影贴图","PCF","级联阴影"],"c"=>["#607D8B","#263238"]],
        ["f"=>"shadows","i"=>"🌑","t"=>"阴影系统","d"=>"基础阴影渲染","tg"=>["特效"],"ft"=>["阴影贴图","软阴影"],"c"=>["#607D8B","#263238"]],
        ["f"=>"advanced-postprocess","i"=>"✨","t"=>"高级后处理","d"=>"Bloom/SSAO/DOF/动态模糊","tg"=>["特效"],"ft"=>["Bloom","SSAO","DOF"],"c"=>["#667eea","#764ba2"]],
        ["f"=>"advanced-postprocess2","i"=>"✨","t"=>"高级后处理","d"=>"15种后处理效果","tg"=>["特效"],"ft"=>["可视化开关","参数调节","预设组合"],"c"=>["#667eea","#764ba2"]],
        ["f"=>"post-process","i"=>"🎬","t"=>"后处理效果","d"=>"后处理效果演示","tg"=>["特效"],"ft"=>["模糊","锐化","色彩校正"],"c"=>["#7C4DFF","#651FFF"]],
        ["f"=>"post-pipeline","i"=>"🎬","t"=>"后处理管线","d"=>"后处理渲染管线","tg"=>["特效"],"ft"=>["管线","效果链"],"c"=>["#7C4DFF","#651FFF"]],
        ["f"=>"glow","i"=>"✨","t"=>"发光效果","d"=>"Bloom发光、霓虹灯效果","tg"=>["特效"],"ft"=>["Bloom","霓虹灯"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"advanced-particles","i"=>"🎆","t"=>"高级粒子","d"=>"GPU加速粒子效果","tg"=>["特效"],"ft"=>["GPU粒子","力场","碰撞"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"advanced-particles2","i"=>"🎆","t"=>"高级粒子","d"=>"更多粒子效果","tg"=>["特效"],"ft"=>["多种效果","参数调节"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"advanced-lighting","i"=>"💡","t"=>"高级光照","d"=>"PBR光照、多光源","tg"=>["特效"],"ft"=>["PBR","多光源","阴影"],"c"=>["#FFEB3B","#F9A825"]],
        ["f"=>"advanced-lighting2","i"=>"💡","t"=>"高级光照","d"=>"更复杂的光照场景","tg"=>["特效"],"ft"=>["环境光","点光源","聚光灯"],"c"=>["#FFEB3B","#F9A825"]],
        ["f"=>"lighting-models","i"=>"💡","t"=>"光照模型","d"=>"多种光照模型对比","tg"=>["特效"],"ft"=>["Blinn-Phong","PBR","Toon"],"c"=>["#FFC107","#FF6F00"]],
        ["f"=>"volumetric-effects","i"=>"🌫️","t"=>"体积效果","d"=>"体积光、体积雾","tg"=>["特效"],"ft"=>["体积光","体积雾"],"c"=>["#9E9E9E","#424242"]],
        ["f"=>"volumetric-fog","i"=>"🌫️","t"=>"体积雾","d"=>"体积雾效果","tg"=>["特效"],"ft"=>["体积雾","光线散射"],"c"=>["#78909C","#37474F"]],
        ["f"=>"ray-marching","i"=>"🌀","t"=>"光线步进","d"=>"Ray Marching体积渲染","tg"=>["特效"],"ft"=>["SDF","体积渲染"],"c"=>["#3F51B5","#1A237E"]],
        ["f"=>"ray-tracing","i"=>"🔮","t"=>"光线追踪","d"=>"实时光线追踪效果","tg"=>["特效"],"ft"=>["反射","折射","全局光照"],"c"=>["#1565C0","#0D47A1"]],
        ["f"=>"decals","i"=>"🎯","t"=>"贴花系统","d"=>"3D贴花、弹孔、血迹","tg"=>["特效"],"ft"=>["贴花","弹孔","血迹"],"c"=>["#795548","#3E2723"]],
        ["f"=>"cloth-sim","i"=>"👗","t"=>"布料模拟","d"=>"布料物理模拟","tg"=>["特效"],"ft"=>["布料","风场","碰撞"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"trail","i"=>"💫","t"=>"拖尾效果","d"=>"运动拖尾、轨迹效果","tg"=>["特效"],"ft"=>["拖尾","轨迹"],"c"=>["#FF4081","#C51162"]],
        ["f"=>"procedural-sky","i"=>"🌤️","t"=>"程序化天空","d"=>"程序化天空渲染","tg"=>["特效"],"ft"=>["天空","程序化"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"procedural-sky2","i"=>"🌤️","t"=>"程序化天空","d"=>"更多天空效果","tg"=>["特效"],"ft"=>["大气散射","云层"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"procedural-sky3","i"=>"🌤️","t"=>"程序化天空","d"=>"高级天空效果","tg"=>["特效"],"ft"=>["体积云","光照"],"c"=>["#2196F3","#0D47A1"]],
    ],
    "animation" => [
        ["f"=>"animation","i"=>"🎬","t"=>"动画系统","d"=>"Tween缓动、关键帧动画","tg"=>["动画"],"ft"=>["Tween缓动","关键帧","Mixer"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"advanced-animation","i"=>"🎭","t"=>"高级动画","d"=>"高级动画系统","tg"=>["动画"],"ft"=>["状态机","混合树"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"advanced-animation2","i"=>"🎭","t"=>"高级动画","d"=>"更多高级动画效果","tg"=>["动画"],"ft"=>["IK","Ragdoll"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"skeletal-anim","i"=>"🦴","t"=>"骨骼动画","d"=>"骨骼动画系统","tg"=>["动画"],"ft"=>["骨骼","蒙皮","动画"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"morphing","i"=>"🔄","t"=>"变形动画","d"=>"形态变形动画","tg"=>["动画"],"ft"=>["变形","混合"],"c"=>["#00BCD4","#006064"]],
    ],
    "interaction" => [
        ["f"=>"interaction","i"=>"👆","t"=>"交互系统","d"=>"点击、拖拽、手势识别","tg"=>["交互"],"ft"=>["点击","拖拽","手势"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"loading","i"=>"⏳","t"=>"加载系统","d"=>"资源加载与进度显示","tg"=>["交互"],"ft"=>["进度条","异步加载"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"scroll3d","i"=>"📜","t"=>"3D滚动","d"=>"3D滚动交互效果","tg"=>["交互"],"ft"=>["滚动","3D"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"serialization","i"=>"💾","t"=>"序列化","d"=>"场景保存与加载","tg"=>["交互"],"ft"=>["保存","加载","JSON"],"c"=>["#607D8B","#263238"]],
        ["f"=>"multi-view","i"=>"📷","t"=>"多视图","d"=>"多视图渲染","tg"=>["交互"],"ft"=>["分屏","画中画"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"multi-view2","i"=>"📷","t"=>"多视图","d"=>"更多多视图效果","tg"=>["交互"],"ft"=>["VR立体","多相机"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"multi-view-render","i"=>"📷","t"=>"多视图渲染","d"=>"分屏/画中画/VR立体视图","tg"=>["交互"],"ft"=>["分屏模式","画中画","VR立体"],"c"=>["#00BCD4","#006064"]],
    ],
    "physics" => [
        ["f"=>"particles","i"=>"🎆","t"=>"粒子系统","d"=>"多种粒子效果","tg"=>["粒子"],"ft"=>["粒子发射器","多种效果","性能优化"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"gpu-particles","i"=>"✨","t"=>"GPU粒子","d"=>"GPU加速粒子系统","tg"=>["GPU"],"ft"=>["GPU加速","高性能"],"c"=>["#9C27B0","#4A148C"]],
    ],
    "camera" => [
        ["f"=>"camera","i"=>"🎥","t"=>"相机控制","d"=>"轨道、第一人称、飞行、跟随","tg"=>["相机"],"ft"=>["轨道控制","第一人称","飞行模式"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"multi-camera","i"=>"📷","t"=>"多相机","d"=>"多相机系统","tg"=>["相机"],"ft"=>["多相机","切换"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"cinematic-camera","i"=>"🎬","t"=>"电影相机","d"=>"电影级相机运镜","tg"=>["相机"],"ft"=>["运镜","轨迹"],"c"=>["#FF9800","#E65100"]],
    ],
    "scientific" => [
        ["f"=>"solar","i"=>"🌍","t"=>"太阳系模拟","d"=>"八大行星轨道运动模拟","tg"=>["科学"],"ft"=>["轨道运动","行星数据","时间控制"],"c"=>["#9C27B0","#4A148C"]],
    ],
    "dataviz" => [
        ["f"=>"chart3d","i"=>"📊","t"=>"3D柱状图","d"=>"交互式3D柱状图","tg"=>["数据"],"ft"=>["动画过渡","数据更新","颜色模式"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"dashboard","i"=>"📈","t"=>"数据仪表盘","d"=>"3D数据仪表盘","tg"=>["数据"],"ft"=>["侧边栏","实时数据","多图表"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"data-viz","i"=>"📊","t"=>"数据可视化","d"=>"交互式3D柱状图","tg"=>["数据"],"ft"=>["数据切换","动态图表","图例统计"],"c"=>["#00BCD4","#006064"]],
    ],
    "shader" => [
        ["f"=>"texture","i"=>"🎨","t"=>"程序化纹理","d"=>"8种程序化纹理效果","tg"=>["着色器"],"ft"=>["程序生成","实时计算","色彩控制"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"materials","i"=>"🖌️","t"=>"材质系统","d"=>"材质属性演示","tg"=>["着色器"],"ft"=>["材质","属性"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"material-system","i"=>"🖌️","t"=>"材质系统","d"=>"完整材质系统","tg"=>["着色器"],"ft"=>["PBR","纹理"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"material-editor","i"=>"🎨","t"=>"材质编辑器","d"=>"材质编辑器界面","tg"=>["着色器"],"ft"=>["编辑器","实时预览"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"material-editor2","i"=>"🎨","t"=>"材质编辑器","d"=>"更多材质编辑功能","tg"=>["着色器"],"ft"=>["节点编辑","预设"],"c"=>["#E91E63","#880E4F"]],
    ],
    "games" => [
        ["f"=>"basketball","i"=>"🏀","t"=>"3D篮球","d"=>"3D篮球投篮游戏","tg"=>["游戏"],"ft"=>["蓄力系统","物理投篮","得分统计"],"c"=>["#FF5722","#D84315"]],
        ["f"=>"fps-game","i"=>"🔫","t"=>"FPS射击","d"=>"第一人称射击游戏","tg"=>["游戏"],"ft"=>["鼠标瞄准","敌人AI","弹药系统"],"c"=>["#f44336","#c62828"]],
        ["f"=>"platformer","i"=>"🏃","t"=>"平台跳跃","d"=>"3D平台跳跃游戏","tg"=>["游戏"],"ft"=>["重力物理","关卡设计","收集系统"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"racing","i"=>"🏎️","t"=>"赛车竞速","d"=>"3D赛车竞速游戏","tg"=>["游戏"],"ft"=>["车辆物理","赛道系统","计时器"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"tower-defense","i"=>"🗼","t"=>"塔防游戏","d"=>"经典塔防游戏","tg"=>["游戏"],"ft"=>["多种防御塔","波次系统","升级系统"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"rpg-character","i"=>"🧙","t"=>"RPG角色","d"=>"RPG角色扮演游戏","tg"=>["游戏"],"ft"=>["技能系统","任务追踪","背包系统"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"match3","i"=>"💎","t"=>"三消益智","d"=>"经典三消游戏","tg"=>["游戏"],"ft"=>["匹配消除","连击系统","过关目标"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"card-game","i"=>"🃏","t"=>"卡牌对战","d"=>"回合制卡牌游戏","tg"=>["游戏"],"ft"=>["卡牌系统","回合战斗","法力管理"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"strategy","i"=>"⚔️","t"=>"即时战略","d"=>"RTS即时战略游戏","tg"=>["游戏"],"ft"=>["单位管理","资源采集","AI敌人"],"c"=>["#FF5722","#BF360C"]],
        ["f"=>"city-builder","i"=>"🏙️","t"=>"城市建设","d"=>"城市建设模拟","tg"=>["游戏"],"ft"=>["网格系统","资源经济","人口管理"],"c"=>["#607D8B","#263238"]],
        ["f"=>"shmup","i"=>"🚀","t"=>"纵版射击","d"=>"经典纵版射击游戏","tg"=>["游戏"],"ft"=>["波次敌人","火力系统","道具掉落"],"c"=>["#F44336","#B71C1C"]],
        ["f"=>"rhythm","i"=>"🎵","t"=>"音乐节奏","d"=>"节奏音乐游戏","tg"=>["游戏"],"ft"=>["节拍系统","精准判定","连击加分"],"c"=>["#FF4081","#C51162"]],
        ["f"=>"breakout","i"=>"🧱","t"=>"物理弹球","d"=>"经典打砖块游戏","tg"=>["游戏"],"ft"=>["物理反弹","砖块消除","关卡系统"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"maze","i"=>"🏃","t"=>"3D迷宫","d"=>"第一人称迷宫游戏","tg"=>["游戏"],"ft"=>["随机生成","第一人称","小地图"],"c"=>["#795548","#3E2723"]],
        ["f"=>"sandbox","i"=>"🏗️","t"=>"沙盒建造","d"=>"自由建造游戏","tg"=>["游戏"],"ft"=>["放置系统","颜色选择","自由建造"],"c"=>["#FFC107","#FF6F00"]],
        ["f"=>"tycoon","i"=>"🏪","t"=>"模拟经营","d"=>"店铺经营模拟","tg"=>["游戏"],"ft"=>["设施购买","经济系统","事件日志"],"c"=>["#FF9800","#E65100"]],
    ],
    "apps" => [
        ["f"=>"model-viewer","i"=>"🎭","t"=>"3D角色查看器","d"=>"骨骼角色模型查看","tg"=>["应用"],"ft"=>["骨骼系统","动画播放","部件选择"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"globe","i"=>"🌍","t"=>"3D地球仪","d"=>"交互式地球模型","tg"=>["应用"],"ft"=>["地球渲染","位置标记","星空背景"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"virtual-tour","i"=>"🏛️","t"=>"虚拟展厅","d"=>"3D虚拟博物馆","tg"=>["应用"],"ft"=>["多展厅","展品详情","自动漫游"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"product-config","i"=>"🎨","t"=>"产品配置器","d"=>"3D产品定制","tg"=>["应用"],"ft"=>["材质切换","颜色选择","3D旋转"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"education","i"=>"📚","t"=>"3D教育","d"=>"人体骨骼学习","tg"=>["应用"],"ft"=>["课程系统","3D模型","进度追踪"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"procedural","i"=>"🌲","t"=>"程序化生成","d"=>"地形地牢城市生成","tg"=>["应用"],"ft"=>["噪声算法","多种类型","参数调节"],"c"=>["#795548","#3E2723"]],
        ["f"=>"procedural-city","i"=>"🏙️","t"=>"程序化城市","d"=>"程序化生成城市","tg"=>["应用"],"ft"=>["程序化","城市"],"c"=>["#607D8B","#263238"]],
        ["f"=>"procedural-geo","i"=>"🏔️","t"=>"程序化几何","d"=>"程序化几何体","tg"=>["应用"],"ft"=>["几何体","程序化"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"procedural-terrain","i"=>"🏔️","t"=>"程序化地形","d"=>"程序化地形生成","tg"=>["应用"],"ft"=>["地形","噪声"],"c"=>["#795548","#3E2723"]],
        ["f"=>"procedural-audio","i"=>"🎵","t"=>"程序化音频","d"=>"程序化音频生成","tg"=>["应用"],"ft"=>["音频","程序化"],"c"=>["#E91E63","#880E4F"]],
    ],
    "features" => [
        ["f"=>"features-demo","i"=>"🔧","t"=>"功能演示","d"=>"InstancedMesh Tween Raycaster","tg"=>["引擎"],"ft"=>["InstancedMesh","Tween动画","Raycaster"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"benchmark","i"=>"📊","t"=>"性能基准","d"=>"对比优化前后性能","tg"=>["引擎"],"ft"=>["性能对比","优化测试","内存分析"],"c"=>["#FF6600","#CC5200"]],
        ["f"=>"instanced-bench","i"=>"📦","t"=>"实例化渲染","d"=>"InstancedMesh性能测试","tg"=>["引擎"],"ft"=>["实例化","性能"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"performance","i"=>"⚡","t"=>"性能优化","d"=>"性能优化技巧","tg"=>["引擎"],"ft"=>["优化","批处理"],"c"=>["#4CAF50","#1B5E20"]],
        ["f"=>"compute-shader","i"=>"⚡","t"=>"GPU计算着色器","d"=>"5种计算任务","tg"=>["引擎"],"ft"=>["GPU并行","CPU/GPU对比","基准测试"],"c"=>["#00ff88","#00cc6a"]],
        ["f"=>"gpu-compute","i"=>"💻","t"=>"GPU计算","d"=>"GPU通用计算","tg"=>["引擎"],"ft"=>["GPU","计算"],"c"=>["#00ff88","#00cc6a"]],
        ["f"=>"gpu-driven","i"=>"🚀","t"=>"GPU驱动","d"=>"GPU驱动渲染管线","tg"=>["引擎"],"ft"=>["GPU驱动","渲染管线"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"multithreading","i"=>"🧵","t"=>"多线程","d"=>"Web Workers多线程","tg"=>["引擎"],"ft"=>["多线程","Workers"],"c"=>["#FF5722","#BF360C"]],
        ["f"=>"multipass-render","i"=>"🔄","t"=>"多Pass渲染","d"=>"多Pass渲染管线","tg"=>["引擎"],"ft"=>["多Pass","渲染管线"],"c"=>["#7C4DFF","#651FFF"]],
        ["f"=>"multi-pass","i"=>"🔄","t"=>"多Pass","d"=>"多Pass渲染效果","tg"=>["引擎"],"ft"=>["Pass","效果"],"c"=>["#7C4DFF","#651FFF"]],
        ["f"=>"multi-resolution","i"=>"📐","t"=>"多分辨率","d"=>"多分辨率渲染","tg"=>["引擎"],"ft"=>["分辨率","渲染"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"dynamic-resolution","i"=>"🔄","t"=>"动态分辨率","d"=>"动态分辨率渲染","tg"=>["引擎"],"ft"=>["动态","分辨率"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"dynamic-resolution2","i"=>"🔄","t"=>"动态分辨率","d"=>"更多动态分辨率","tg"=>["引擎"],"ft"=>["自适应","性能"],"c"=>["#00BCD4","#006064"]],
        ["f"=>"lod-system","i"=>"📦","t"=>"LOD系统","d"=>"多层次细节系统","tg"=>["引擎"],"ft"=>["LOD","细节"],"c"=>["#795548","#3E2723"]],
        ["f"=>"nanite-lod","i"=>"🔷","t"=>"Nanite LOD","d"=>"Nanite风格LOD","tg"=>["引擎"],"ft"=>["Nanite","虚拟几何"],"c"=>["#607D8B","#263238"]],
        ["f"=>"occlusion-culling","i"=>"👁️","t"=>"遮挡剔除","d"=>"遮挡剔除系统","tg"=>["引擎"],"ft"=>["遮挡","剔除"],"c"=>["#F44336","#B71C1C"]],
        ["f"=>"virtual-texture","i"=>"🖼️","t"=>"虚拟纹理","d"=>"虚拟纹理系统","tg"=>["引擎"],"ft"=>["虚拟纹理","流式加载"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"virtual-texture2","i"=>"🖼️","t"=>"虚拟纹理","d"=>"更多虚拟纹理","tg"=>["引擎"],"ft"=>["纹理","优化"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"virtual-texture-stream","i"=>"📡","t"=>"虚拟纹理流","d"=>"虚拟纹理流式加载","tg"=>["引擎"],"ft"=>["流式","加载"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"texture-streaming","i"=>"📡","t"=>"纹理流","d"=>"纹理流式加载","tg"=>["引擎"],"ft"=>["纹理","流式"],"c"=>["#2196F3","#0D47A1"]],
        ["f"=>"model-loader","i"=>"📦","t"=>"模型加载器","d"=>"3D模型加载","tg"=>["引擎"],"ft"=>["模型","加载"],"c"=>["#FF9800","#E65100"]],
        ["f"=>"lightmap-baking","i"=>"💡","t"=>"光照贴图烘焙","d"=>"光照贴图烘焙","tg"=>["引擎"],"ft"=>["光照贴图","烘焙"],"c"=>["#FFEB3B","#F9A825"]],
        ["f"=>"lightmap-baking2","i"=>"💡","t"=>"实时光照烘焙","d"=>"高质量间接光照烘焙","tg"=>["引擎"],"ft"=>["探针系统","间接光照","进度显示"],"c"=>["#ff9800","#e65100"]],
        ["f"=>"gi-baking","i"=>"🌟","t"=>"GI烘焙","d"=>"全局光照烘焙","tg"=>["引擎"],"ft"=>["GI","烘焙"],"c"=>["#FFEB3B","#F9A825"]],
        ["f"=>"gi-baking2","i"=>"🌟","t"=>"GI烘焙","d"=>"更多全局光照效果","tg"=>["引擎"],"ft"=>["全局光照","探针"],"c"=>["#FFEB3B","#F9A825"]],
        ["f"=>"gi-probes","i"=>"📍","t"=>"GI探针","d"=>"全局光照探针","tg"=>["引擎"],"ft"=>["探针","光照"],"c"=>["#9C27B0","#4A148C"]],
        ["f"=>"audio-synthesis","i"=>"🎵","t"=>"音频合成","d"=>"音频合成系统","tg"=>["引擎"],"ft"=>["音频","合成"],"c"=>["#E91E63","#880E4F"]],
        ["f"=>"audio-synthesis2","i"=>"🎵","t"=>"程序化音频合成","d"=>"Web Audio API合成","tg"=>["引擎"],"ft"=>["多波形","多音色","实时合成"],"c"=>["#f5576c","#c62828"]],
        ["f"=>"audio-viz","i"=>"🎵","t"=>"音频可视化","d"=>"多种音频可视化","tg"=>["引擎"],"ft"=>["频谱分析","多种模式","动态效果"],"c"=>["#E91E63","#880E4F"]],
    ],
];

$catMeta = [
    "basics"    => ["基础入门","📘","rgba(76,175,80,0.2)","#4CAF50"],
    "effects"   => ["视觉特效","🎨","rgba(0,188,212,0.2)","#00BCD4"],
    "animation" => ["动画系统","🎬","rgba(233,30,99,0.2)","#E91E63"],
    "interaction"=>["交互控制","👆","rgba(255,152,0,0.2)","#FF9800"],
    "physics"   => ["物理粒子","⚛️","rgba(244,67,54,0.2)","#F44336"],
    "camera"    => ["相机控制","🎥","rgba(76,175,80,0.2)","#4CAF50"],
    "scientific"=> ["科学模拟","🔬","rgba(156,39,176,0.2)","#9C27B0"],
    "dataviz"   => ["数据可视化","📊","rgba(0,188,212,0.2)","#00BCD4"],
    "shader"    => ["着色器","🎨","rgba(233,30,99,0.2)","#E91E63"],
    "games"     => ["游戏","🎮","rgba(244,67,54,0.2)","#F44336"],
    "apps"      => ["应用","🌐","rgba(255,152,0,0.2)","#FF9800"],
    "features"  => ["引擎功能","🔧","rgba(156,39,176,0.2)","#9C27B0"],
];

$total = 0;
foreach ($examples as $list) $total += count($list);

function card($e) {
    $tagHtml = '';
    foreach ($e["tg"] as $t) $tagHtml .= '<span class="tag">'.$t.'</span>';
    $featHtml = '';
    foreach ($e["ft"] as $f) $featHtml .= '<span class="feature">'.$f.'</span>';
    return '<a href="'.$e["f"].'.html" class="example-card" style="--card-color-1:'.$e["c"][0].';--card-color-2:'.$e["c"][1].';">
<div class="card-preview"><span class="icon">'.$e["i"].'</span></div>
<div class="card-content">
<div class="card-tags">'.$tagHtml.'</div>
<div class="card-title">'.$e["t"].'</div>
<div class="card-desc">'.$e["d"].'</div>
<div class="card-features">'.$featHtml.'</div>
</div>
<div class="card-footer"><span style="color:#666;font-size:12px">直接打开</span><span class="card-link">查看示例 →</span></div>
</a>';
}

$html = '<?php declare(strict_types=1); ?>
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
<p>探索BoxEngine WASM的强大功能，从基础入门到高级特效，包含'.$total.'+交互式示例</p>
<div class="stats-bar">
<div class="stat-item"><div class="number">'.$total.'</div><div class="label">示例总数</div></div>
<div class="stat-item"><div class="number">12</div><div class="label">分类</div></div>
<div class="stat-item"><div class="number">2000+</div><div class="label">功能点</div></div>
</div>
</div>
<div class="filter-bar">
<button class="filter-btn active" data-category="all">全部</button>';

foreach ($catMeta as $key => $m) {
    $html .= '<button class="filter-btn" data-category="'.$key.'">'.$m[0]."</button>\n";
}

$html .= "</div>\n<div class=\"main-content\">\n";

foreach ($examples as $catKey => $list) {
    $m = $catMeta[$catKey];
    $html .= '<div class="category-section" data-category="'.$catKey.'">
<div class="category-header">
<div class="category-icon" style="background:'.$m[2].';color:'.$m[3].'">'.$m[1].'</div>
<div class="category-title">'.$m[0].'</div>
<div class="category-count">'.count($list).' 个示例</div>
</div>
<div class="examples-grid">'."\n";
    foreach ($list as $ex) {
        $html .= card($ex)."\n";
    }
    $html .= "</div>\n</div>\n";
}

$html .= '</div>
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
</html>';

file_put_contents(__DIR__."/index.php", $html);
echo "Done! Wrote index.php with $total examples\n";
