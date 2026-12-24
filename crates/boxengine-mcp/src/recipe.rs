//! 玩法配方：由目标反推步骤，并且**每一步都拿能力矩阵 / API 面 / demo 清单核对**。
//!
//! 配方表只是"关键词 → 能力 id / API 符号 / demo 路径"的联想；它不维护任何事实：
//! 能力是不是 real、符号在不在、demo 是什么徽章，都在调用时现查。所以配方里的某项
//! 一旦在仓库里失去证据，这里会如实落到 `not_available`，而不是继续说它能用。

use crate::capabilities::read_boundaries;
use crate::repo::{Repo, Source};
use serde_json::{json, Value};

struct Recipe {
    id: &'static str,
    title: &'static str,
    keywords: &'static [&'static str],
    capabilities: &'static [&'static str],
    /// (surface, owner, name)。owner 留空 = 不限所属类型。
    api: &'static [(&'static str, &'static str, &'static str)],
    demos: &'static [&'static str],
    /// 用来在 README「尚未实现」里捞相关边界的短语。
    boundary_keywords: &'static [&'static str],
    steps: &'static [&'static str],
    bootstrap: &'static [&'static str],
}

const W: &str = "wasm";
const G: &str = "gameplay";

const CORE_BOOT: &str = r#"import init, { BoxEngineWasm } from '../../pkg/boxengine_wasm.js';

await init();
const engine = new BoxEngineWasm('stage'); // 画布元素 id
engine.initialize();
engine.set_demo('scene');                  // 空场景模式
engine.set_camera(0, 24, 36, 0, 0, 0);     // 位置 + 目标
engine.create_mesh('ground', 'box');       // 内置图元 → 对象名
engine.set_position('ground', 0, 0, 0);

function frame(now) {
  engine.render(now);                     // 更新与绘制都在 Rust 内完成
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);"#;

const COMPAT_BOOT: &str = r#"import {
  AmbientLight, Color, DirectionalLight, Mesh, OrbitControls, PerspectiveCamera,
  Scene, WebGLRenderer,
} from '../../js/dist/compat/index.js';

// 写法同 three.js；渲染、矩阵、物理都在 Rust/WASM 里（JS 侧零 gl.* 调用）。
// 完整可运行的最小页见 examples/compat/orbit.html（引擎由 common.js 的 bootCompat 启动）。
const renderer = new WebGLRenderer({ canvas: '#stage', antialias: true });
const scene = new Scene();
scene.background = new Color(0x070b12);
const camera = new PerspectiveCamera(45, 1, 0.1, 200);
camera.position.set(6.5, 4.5, 9);
const controls = new OrbitControls(camera, renderer.domElement);
controls.target.set(0, 1.2, 0);
scene.add(new AmbientLight(0x93a7c8, 0.5));
const sun = new DirectionalLight(0xfff1d6, 2.4);
sun.position.set(5, 9, 4);
scene.add(sun);"#;

const GAMEPLAY_BOOT: &str = r#"import init, { NavGrid, SeededRng } from '../../gameplay-pkg/boxengine_gameplay_wasm.js';

await init();                              // 独立于核心 pkg/ 的 wasm 包
const grid = new NavGrid(32, 32);
grid.set_walkable(5, 5, false);
const path = grid.find_path(0, 0, 31, 31); // Int32Array [x, y, …]；不可达为 undefined
const rng = new SeededRng(42);             // 同种子逐位复现
rng.fork(1);                               // 独立子流（掉落 / AI / 波次各一条）"#;

const BOOTSTRAPS: &[(&str, &str, &str)] = &[
    ("wasm-core", "核心 wasm：Rust WebGL2（验收基线）", CORE_BOOT),
    ("three-compat", "three.js 兼容层", COMPAT_BOOT),
    ("gameplay", "玩法包（移植自 BoxUniverse）", GAMEPLAY_BOOT),
];

const RECIPES: &[Recipe] = &[
    Recipe {
        id: "3d-scene-basics",
        title: "3D 场景起步：图元 / 材质 / 灯光 / 相机",
        keywords: &["3d", "场景", "scene", "mesh", "cube", "立方体", "球", "sphere", "图元", "primitive", "灯光", "light", "材质", "material", "相机", "camera", "展示", "旋转"],
        capabilities: &["render.webgl2.scene", "render.primitives", "render.materials", "render.multi-light", "scene.graph.hierarchy", "render.normal-matrix", "render.custom-mesh"],
        api: &[(W, "BoxEngineWasm", "create_mesh"), (W, "BoxEngineWasm", "set_position"), (W, "BoxEngineWasm", "set_parent"), (W, "BoxEngineWasm", "set_material"), (W, "BoxEngineWasm", "create_light"), (W, "BoxEngineWasm", "set_camera"), (W, "BoxEngineWasm", "upload_mesh"), (W, "BoxEngineWasm", "render")],
        demos: &["examples/rust/primitives.html", "examples/rust/materials.html", "examples/rust/lights.html", "examples/rust/hierarchy.html", "examples/rust/scene-grid.html"],
        boundary_keywords: &["旧 TS 渲染路径"],
        steps: &[
            "初始化：new BoxEngineWasm(canvasId) → initialize() → set_demo('scene')",
            "create_mesh(对象名, 图元) 建对象；set_position / set_rotation / set_scale 摆位；set_parent 做父子层级",
            "create_light + set_light_* 布光（ambient / hemisphere / directional / point / spot，最多 8 盏）",
            "set_camera 设机位；每帧调 engine.render(now)，JS 侧不要碰 gl.*",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "three-js-migration",
        title: "从 three.js 迁移：兼容层",
        keywords: &["three", "three.js", "迁移", "兼容", "compat", "orbitcontrols", "object3d", "threejs"],
        capabilities: &["compat.three-facade", "compat.orbit-controls", "compat.materials", "compat.textures", "compat.lights", "compat.shadows", "compat.post", "compat.raycast", "compat.incremental-bridge"],
        api: &[("js", "", "WebGLRenderer"), ("js", "", "Scene"), ("js", "", "PerspectiveCamera"), ("js", "", "OrbitControls"), ("js", "", "Mesh"), ("js", "", "MeshStandardMaterial"), ("js", "", "DataTexture"), ("js", "", "TextureLoader"), ("js", "", "DirectionalLight"), ("js", "", "Raycaster")],
        demos: &["examples/compat/orbit.html", "examples/compat/materials.html", "examples/compat/texture.html", "examples/compat/lights.html", "examples/compat/pick.html", "examples/compat/post.html", "examples/compat/pbr-room.html"],
        boundary_keywords: &["兼容层纹理的边界", "旧 TS 渲染路径"],
        steps: &[
            "把 import 换成 @boxuniverse/boxengine 的兼容层（Object3D / Scene / Camera / Mesh / Group / 四种材质 / DataTexture / TextureLoader / 五种灯光 / OrbitControls / Raycaster）",
            "标签仍是纯 JS 对象；每帧只把变化的节点 / 材质 / 灯光推给 WASM（普通字段赋值会被检测到）",
            "批量改写用 `boxengine migrate <dir>`：默认 dry-run 并逐条报告不兼容模块/符号，`--write` 应用，`--strict` 在仍有告警时退出 2",
            "阴影与色调映射走 renderer.shadowMap.enabled、renderer.toneMapping / toneMappingExposure / outputColorSpace",
            "贴图用 material.map（DataTexture 或 TextureLoader）；每个纹理版本只上传一次，texture.repeat / texture.offset / texture.rotation + texture.center 走 per-material UV 变换，alphaTest 走 cutout、opacity 走透明混合。normalMap / roughnessMap 等仍未接线",
        ],
        bootstrap: &["three-compat"],
    },
    Recipe {
        id: "pbr-lighting",
        title: "PBR 光照、阴影与环境",
        keywords: &["pbr", "光照", "阴影", "shadow", "ibl", "环境", "hdr", "csm", "tonemap", "色调映射", "级联", "反射"],
        capabilities: &["render.shadows", "render.punctual-shadows", "render.csm", "render.ibl", "render.env-background", "render.hdr-environment", "render.hdr-target", "pbr.shadows", "render.shadow-cache"],
        api: &[(W, "BoxEngineWasm", "set_shadows_enabled"), (W, "BoxEngineWasm", "set_shadow_cascades"), (W, "BoxEngineWasm", "set_cast_shadows"), (W, "BoxEngineWasm", "set_environment_preset"), (W, "BoxEngineWasm", "load_environment_image"), (W, "BoxEngineWasm", "set_environment_background"), (W, "BoxEngineWasm", "set_tone_mapping"), (W, "BoxEngineWasm", "set_hdr_enabled")],
        demos: &["examples/rust/shadows.html", "examples/rust/csm.html", "examples/rust/ibl.html", "examples/rust/hdr-env.html", "examples/compat/pbr-room.html"],
        boundary_keywords: &["点光/聚光阴影的受控子集", "CSM 的边界", "HDR 文件解码边界"],
        steps: &[
            "set_shadows_enabled(true) 开方向光阴影；set_cast_shadows 控制单个对象是否投影",
            "set_shadow_cascades(1–4) / set_shadow_distance 调级联；点光 / 聚光阴影每帧各取最近的 1 盏",
            "环境光：set_environment_preset('studio' | 'sunset' | 'night') 或 load_environment_image(bytes, 文件名)（.hdr / .exr）",
            "色调映射 set_tone_mapping + 线性 HDR 目标 set_hdr_enabled(true)",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "post-processing",
        title: "后处理：Bloom / SSAO / DOF / FXAA / 描边 / 暗角",
        keywords: &["后处理", "post", "bloom", "ssao", "fxaa", "dof", "景深", "描边", "outline", "vignette", "暗角", "泛光"],
        capabilities: &["render.post-chain", "render.fxaa", "render.ssao", "render.frame-graph"],
        api: &[(W, "BoxEngineWasm", "set_bloom_enabled"), (W, "BoxEngineWasm", "set_ssao_enabled"), (W, "BoxEngineWasm", "set_dof_enabled"), (W, "BoxEngineWasm", "set_outline_enabled"), (W, "BoxEngineWasm", "set_vignette_enabled"), (W, "BoxEngineWasm", "set_fxaa_enabled"), (W, "BoxEngineWasm", "frame_graph_passes")],
        demos: &["examples/rust/post-effects.html", "examples/rust/ssao.html", "examples/rust/fxaa.html"],
        boundary_keywords: &["SSAO 的边界", "后处理链的边界", "FXAA 的边界"],
        steps: &[
            "每个效果一个开关：set_bloom_enabled / set_ssao_enabled / set_dof_enabled / set_outline_enabled / set_vignette_enabled / set_fxaa_enabled",
            "参数各有 set_*_strength / threshold / radius 一类的方法；关闭后 GPU 缓冲保留，dispose() 才释放",
            "frame_graph_passes() 可看本帧 pass 顺序（World → Resolve → SSAO → Bloom → Post → FXAA）",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "gltf-assets",
        title: "加载 glTF / GLB：纹理、蒙皮、动画、压缩扩展",
        keywords: &["gltf", "glb", "模型", "加载", "model", "蒙皮", "skinning", "骨骼", "动画", "animation", "morph", "draco", "ktx2", "meshopt", "纹理", "texture", "贴图", "角色"],
        capabilities: &["gltf.load", "gltf.engine-load", "gltf.textures", "gltf.animation", "gltf.skinning", "gltf.morph", "gltf.draco", "gltf.ktx2", "gltf.meshopt", "loader.manager", "loader.worker", "render.alpha-cutout", "render.transparency"],
        api: &[(W, "BoxEngineWasm", "load_gltf"), (W, "BoxEngineWasm", "load_gltf_prepared"), (W, "BoxEngineWasm", "upload_texture"), (W, "BoxEngineWasm", "play_animation"), (W, "BoxEngineWasm", "cross_fade_animation"), (W, "BoxEngineWasm", "set_alpha_cutoff"), (W, "BoxEngineWasm", "set_opacity"), ("js", "", "LoadingManager"), ("js", "", "GltfWorkerClient")],
        demos: &["examples/rust/gltf-box.html", "examples/rust/gltf-animation.html", "examples/rust/rigged-bar.html", "examples/rust/morph-targets.html", "examples/rust/draco-model.html", "examples/rust/worker-decode.html", "examples/rust/loading-manager.html"],
        boundary_keywords: &["兼容层纹理的边界", "透明度边界"],
        steps: &[
            "load_gltf(名称, 字节) 直接把 GLB / .gltf 采进引擎（几何 / 材质 / 纹理 / 灯光 / 相机）；支持 Draco、KTX2/Basis、meshopt 扩展",
            "大文件：LoadingManager 管进度 / 取消 / 缓存，GltfWorkerClient 在 Worker 里预解码后 load_gltf_prepared 上传",
            "动画：play_animation / set_animation_time / cross_fade_animation；蒙皮与 morph 是 CPU 路径",
            "透明：OPAQUE / MASK / BLEND 对应 set_alpha_cutoff / set_opacity",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "physics-3d",
        title: "3D 物理：刚体、角色控制器、关节、触发器",
        keywords: &["物理", "physics", "刚体", "rigid", "碰撞", "collision", "关节", "joint", "角色控制器", "跳跃", "jump", "trigger", "触发器", "堆叠"],
        capabilities: &["physics.sphere", "physics.box-stack", "physics.engine-binding", "physics.character", "physics.joints", "physics.triggers", "physics.determinism", "physics.capsule"],
        api: &[(W, "BoxEngineWasm", "init_physics"), (W, "BoxEngineWasm", "add_physics_body"), (W, "BoxEngineWasm", "add_static_plane"), (W, "BoxEngineWasm", "physics_step"), (W, "BoxEngineWasm", "get_physics_position"), (W, "BoxEngineWasm", "init_character"), (W, "BoxEngineWasm", "character_move"), (W, "BoxEngineWasm", "character_jump"), (W, "BoxEngineWasm", "add_joint")],
        demos: &["examples/rust/physics-stack.html", "examples/rust/physics-character.html", "examples/rust/physics-joints.html"],
        boundary_keywords: &["物理 v1 是受控子集"],
        steps: &[
            "init_physics() → add_static_plane / add_physics_body / add_static_physics_body；每帧 physics_step(dt)",
            "角色控制器：init_character → character_move(…) / character_jump；用 get_physics_position 读回并同步到视觉对象",
            "关节 add_joint / remove_joint；触发器 set_physics_trigger + 事件读取",
            "物理 v1 是受控子集：盒体不旋转、无 CCD —— 需要翻滚 / 高速碰撞时不要依赖它",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "performance",
        title: "大场景与移动端：实例化、裁剪、LOD、质量档位",
        keywords: &["性能", "大场景", "实例", "instanc", "100k", "10万", "裁剪", "culling", "lod", "移动端", "mobile", "帧率", "fps", "内存", "优化", "手机"],
        capabilities: &["render.instancing", "render.frustum-culling", "render.lod", "perf.mobile-quality", "render.static-frame-cache", "render.auto-quality", "render.shadow-cache", "perf.memory-tracking", "render.state-cache", "boundary.batch", "render.instance-attributes"],
        api: &[(W, "BoxEngineWasm", "create_instanced"), (W, "BoxEngineWasm", "set_instance_matrices"), (W, "BoxEngineWasm", "set_instance_transform"), (W, "BoxEngineWasm", "add_lod_level"), (W, "BoxEngineWasm", "set_quality_preset"), (W, "BoxEngineWasm", "apply_auto_quality"), (W, "BoxEngineWasm", "memory_stats"), (W, "BoxEngineWasm", "state_stats")],
        demos: &["examples/rust/instances.html", "examples/rust/lod.html", "examples/rust/mobile.html", "examples/rust/scene-grid.html", "examples/rust/state-stats.html"],
        boundary_keywords: &["GPU 实例化的边界", "LOD 与排序的边界", "移动端质量的边界"],
        steps: &[
            "重复物体用 create_instanced：10 万实例 1 次 draw call；矩阵用 set_instance_matrices 一次批量提交",
            "按距离切 add_lod_level；视锥裁剪默认开启（set_frustum_culling 可关）",
            "移动端：set_quality_preset('low' | 'mobile' | 'balanced') 或 apply_auto_quality；性能断言用帧间隔中位数而不是 engine.fps()",
            "用 memory_stats() / state_stats() 做泄漏与状态切换检查",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "server-driven-scene",
        title: "服务端出场景：.boxscene + Node / PHP SDK",
        keywords: &["php", "node", "服务端", "后端", "ssr", "生成", "页面", "boxscene", "wordpress", "cms", "建站"],
        capabilities: &["format.boxscene", "sdk.node", "sdk.php", "security.assets"],
        api: &[("node", "", "SceneBuilder"), ("node", "", "renderPage"), ("php", "Engine", "page"), ("php", "SceneBuilder", "addBox"), (W, "BoxEngineWasm", "boxscene_load"), ("js", "", "validateBoxScene")],
        demos: &["examples/php/boxscene.html", "examples/rust/boxscene.html"],
        boundary_keywords: &["不含动画、蒙皮与自定义几何", "贴图仅支持基础色栅格图", "路径不绘制网格"],
        steps: &[
            "用 Node 的 SceneBuilder / PHP 的 SceneBuilder 拼场景：addBox / addSphere / addDirectionalLight / setCamera，build() 得到 .boxscene 文档",
            "renderPage（Node）或 Engine::page（PHP）一行生成自包含的可交互页面",
            "手写 JSON 时先用 boxscene_validate 校验，再交给 engine.boxscene_load(json)",
            ".boxscene v1 只描述几何 / 材质 / 灯光 / 相机：动画、蒙皮请走 glTF；贴图仅支持基础色栅格图（map + UV repeat/offset/rotation/center）",
        ],
        bootstrap: &[],
    },
    Recipe {
        id: "gameplay-ai",
        title: "游戏 AI：行为树 / 战术状态机 / 环境查询 / 感知",
        keywords: &["ai", "行为树", "behavior", "behaviour", "npc", "敌人", "巡逻", "感知", "eqs", "战术", "小队", "追击", "bot"],
        capabilities: &["gameplay.ai"],
        api: &[(G, "BehaviorTree", "new"), (G, "BehaviorTree", "set_bool"), (G, "BehaviorTree", "tick"), (G, "EnemyAi", "new"), (G, "EnemyAi", "update"), (G, "Eqs", "score_points"), (G, "Perception", "update")],
        demos: &[],
        boundary_keywords: &["玩法包的边界"],
        steps: &[
            "行为树用 JSON 定义（Sequence / Selector / Inverter + 条件 + 动作），new BehaviorTree(json)；每帧写黑板（can_see_target / self_pos / target_pos）再 tick()",
            "读黑板输出 move_target / move_arrived / anim_request，用核心 API 把对象挪过去",
            "战术状态机：new EnemyAi(血量) → set_target / set_cover / set_ammo → update(dt) 返回动作 JSON",
            "EQS 选掩护位 / 交战位，Perception 做视锥判定并保留最后已知位置",
        ],
        bootstrap: &["gameplay"],
    },
    Recipe {
        id: "navigation",
        title: "寻路与导航：网格 A*、流场、三角面导航网格、群体",
        keywords: &["寻路", "导航", "nav", "pathfind", "路径", "navmesh", "流场", "flow", "crowd", "群体", "绕开", "走位"],
        capabilities: &["gameplay.nav"],
        api: &[(G, "NavGrid", "find_path"), (G, "NavGrid", "find_path_options"), (G, "NavGrid", "smooth_path"), (G, "FlowField", "build"), (G, "NavMesh", "build"), (G, "NavMesh", "find_path"), (G, "Crowd", "update")],
        demos: &[],
        boundary_keywords: &["玩法包的边界", "导航网格"],
        steps: &[
            "格子地图：new NavGrid(w, h)，set_walkable 标障碍，find_path / find_path_options(八向、是否允许穿角)",
            "大量单位同目标：FlowField::build(grid, goal) 算一次，每帧 sample 取方向",
            "三角网格：new NavMesh(vertices, indices, areas, configJson) 体素化烘焙，再 find_path(世界坐标)",
            "群体：new Crowd() → add_agent → set_target → 每帧 update(navmesh, dt)，positions() 读回",
        ],
        bootstrap: &["gameplay"],
    },
    Recipe {
        id: "gameplay-2d",
        title: "2D：瓦片地图与 2D 物理",
        keywords: &["2d", "瓦片", "tilemap", "tile", "平台", "横版", "2d物理", "sidescroller", "俯视角", "top-down"],
        capabilities: &["gameplay.tilemap", "gameplay.physics2d"],
        api: &[(G, "Tilemap", "set_tile"), (G, "Tilemap", "apply_rule_tile"), (G, "Tilemap", "blob_mask"), (G, "ChunkedTilemap", "visible_tiles"), (G, "Physics2d", "add_body"), (G, "Physics2d", "add_box"), (G, "Physics2d", "step"), (G, "Physics2d", "trigger_events")],
        demos: &[],
        boundary_keywords: &["玩法包的边界"],
        steps: &[
            "new Tilemap(格宽, 格高) → set_tile / fill_rect；add_rule_tile(JSON) 做自动瓦片；blob_mask 取 8 邻位掩码做边缘过渡",
            "大地图用 ChunkedTilemap：visible_tiles 只遍历已加载块，unload_far 卸载远处块",
            "2D 物理：new Physics2d() → add_body(id, 类型, x, y) + add_box / add_circle → 每帧 step(dt) → positions() 读回",
            "渲染仍需核心引擎或 Canvas2D 自行绘制：玩法包只产出数据",
        ],
        bootstrap: &["gameplay"],
    },
    Recipe {
        id: "determinism",
        title: "确定性：种子随机流、回放、锁步",
        keywords: &["确定性", "随机", "种子", "回放", "replay", "rng", "随机数", "锁步", "lockstep", "地牢生成"],
        capabilities: &["gameplay.random", "physics.determinism"],
        api: &[(G, "SeededRng", "new"), (G, "SeededRng", "fork"), (G, "SeededRng", "weighted_pick"), (G, "SeededRng", "raw_state"), (G, "SeededRng", "from_raw_state")],
        demos: &[],
        boundary_keywords: &[],
        steps: &[
            "new SeededRng(种子)：同种子在任何平台逐位复现",
            "fork(流号) 给掉落 / AI / 波次各派一条子流，互不污染",
            "存档：raw_state()（BigInt）→ from_raw_state() 逐位还原；to_json / from_json 走 serde",
        ],
        bootstrap: &["gameplay"],
    },
    Recipe {
        id: "localization",
        title: "多语言 / 本地化",
        keywords: &["多语言", "本地化", "i18n", "翻译", "语言", "locale", "中文", "english", "国际化"],
        capabilities: &["gameplay.localization"],
        api: &[(G, "Localization", "new"), (G, "Localization", "register_locale"), (G, "Localization", "add_table"), (G, "Localization", "t_vars")],
        demos: &[],
        boundary_keywords: &[],
        steps: &[
            "new Localization(缺省语言) → register_locale 登记其它语言",
            "add_table(JSON)：{ name, entries: { key: { locale: text } } }",
            "t / t_fallback 取文本；t_vars(table, key, varsJson) 替换 {name} 占位符",
        ],
        bootstrap: &["gameplay"],
    },
    Recipe {
        id: "particles",
        title: "GPU 粒子",
        keywords: &["粒子", "particle", "烟花", "喷泉", "火花"],
        capabilities: &["render.particles"],
        api: &[(W, "BoxEngineWasm", "enable_particles"), (W, "BoxEngineWasm", "set_particle_emitter"), (W, "BoxEngineWasm", "set_particle_gravity"), (W, "BoxEngineWasm", "set_particle_lifetime"), (W, "BoxEngineWasm", "particles_supported")],
        demos: &["examples/rust/particles.html"],
        boundary_keywords: &["GPU 粒子的边界"],
        steps: &[
            "enable_particles(count)：状态存在 RGBA32F 双缓冲纹理里，渲染单 draw call；需要 EXT_color_buffer_float，不支持时返回 0",
            "set_particle_emitter / gravity / speed / spread / lifetime / size 调参数；particles_supported() 先探测",
        ],
        bootstrap: &["wasm-core"],
    },
    Recipe {
        id: "picking",
        title: "拾取与点击",
        keywords: &["拾取", "点击", "raycast", "pick", "选择", "selection", "选中"],
        capabilities: &["compat.raycast"],
        api: &[(W, "BoxEngineWasm", "raycast_scene"), (W, "BoxEngineWasm", "raycast_hit_name"), (W, "BoxEngineWasm", "raycast"), ("js", "", "Raycaster")],
        demos: &["examples/compat/pick.html"],
        boundary_keywords: &[],
        steps: &[
            "兼容层：Raycaster（three.js 写法），底层是 Rust BVH 拾取 + 相机反投影",
            "核心 API：raycast_scene(起点, 方向, 最远距离) → 命中信息，raycast_hit_name() 取对象名；raycast 只查物理刚体",
        ],
        bootstrap: &["three-compat"],
    },
    Recipe {
        id: "webgpu-preview",
        title: "WebGPU（preview）",
        keywords: &["webgpu", "compute", "计算着色器", "wgsl"],
        capabilities: &["webgpu.runtime", "webgpu.pbr", "webgpu.shadows", "webgpu.bloom", "webgpu.compute-particles", "webgpu.backend-parity"],
        api: &[],
        demos: &["examples/webgpu/triangle.html", "examples/webgpu/pbr.html", "examples/webgpu/shadow.html", "examples/webgpu/bloom.html", "examples/webgpu/particles.html"],
        boundary_keywords: &["WebGPU 预览的范围", "WebGPU 预览的边界"],
        steps: &[
            "WebGPU 是独立 wasm 包 webgpu-pkg/，每个能力各有 demo 与 e2e，但未整体接入场景 / 资产管线",
            "v1.0 验收基线仍是 WebGL2：面向用户的功能请以 WebGL2 路径为准",
        ],
        bootstrap: &[],
    },
    Recipe {
        id: "xr",
        title: "WebXR（VR / AR）",
        keywords: &["xr", "vr", "ar", "头显", "quest", "immersive", "虚拟现实", "增强现实"],
        capabilities: &["xr.webgl2.session", "xr.webgl2.ar-hit-test"],
        api: &[(W, "BoxEngineWasm", "xr_create_layer"), (W, "BoxEngineWasm", "xr_render"), (W, "BoxEngineWasm", "xr_end")],
        demos: &["examples/rust/xr.html", "examples/rust/xr-ar.html"],
        boundary_keywords: &["WebXR 的边界（P4-8", "WebXR AR 的边界"],
        steps: &[
            "JS 只负责 navigator.xr 会话与姿态；Rust 在 xr_render 内按双眼视口绘制",
            "e2e 用注入的 WebXR shim 验证，真机 / 模拟器手动验收仍待补 —— 上线前必须真机过一遍（docs/XR-ACCEPTANCE.md）",
        ],
        bootstrap: &[],
    },
];

fn source_name(repo: &Repo) -> &'static str {
    match repo.source() {
        Source::Live => "live",
        Source::Embedded => "embedded",
    }
}

pub fn run(args: &Value) -> Result<Value, String> {
    let goal = args["goal"].as_str().unwrap_or("").trim().to_lowercase();
    if goal.len() < 2 {
        return Err("缺少 goal（用一句话描述要做的东西）".into());
    }
    let repo = Repo::load();
    let matched: Vec<&Recipe> = RECIPES
        .iter()
        .filter(|recipe| recipe.keywords.iter().any(|keyword| goal.contains(keyword)))
        .collect();

    let matrix = repo.matrix["capabilities"].as_array().cloned().unwrap_or_default();
    let status_of = |id: &str| -> Option<&Value> { matrix.iter().find(|c| c["id"] == id) };
    let manifest = repo.manifest["pages"].as_array().cloned().unwrap_or_default();
    let boundary_list = read_boundaries(&repo.readme());
    let index = crate::api::all_symbols(&repo);

    let mut real: Vec<Value> = Vec::new();
    let mut partial: Vec<Value> = Vec::new();
    let mut not_available: Vec<Value> = Vec::new();
    let mut seen_caps = std::collections::BTreeSet::new();
    let mut api_out: Vec<Value> = Vec::new();
    let mut demos_out: Vec<Value> = Vec::new();
    let mut steps: Vec<String> = Vec::new();
    let mut limits: Vec<Value> = Vec::new();
    let mut bootstraps: Vec<&str> = Vec::new();
    for recipe in &matched {
        for id in recipe.capabilities {
            if !seen_caps.insert(*id) {
                continue;
            }
            match status_of(id) {
                Some(capability) if capability["status"] == "real" => {
                    real.push(json!({ "id": id, "title": capability["title"], "recipe": recipe.id }))
                }
                Some(capability) => partial.push(json!({ "id": id, "title": capability["title"], "status": capability["status"], "recipe": recipe.id })),
                None => not_available.push(json!({ "id": id, "reason": "能力矩阵里没有这一项", "recipe": recipe.id })),
            }
        }
        for (surface, owner, name) in recipe.api {
            if let Some(symbol) = index.iter().find(|s| s.matches(*surface, owner, name)) {
                if !api_out.iter().any(|existing| existing["surface"] == *surface && existing["name"] == *name) {
                    api_out.push(symbol.to_value());
                }
            } else {
                not_available.push(json!({ "symbol": format!("{surface}::{name}"), "reason": "API 面里找不到这个符号", "recipe": recipe.id }));
            }
        }
        for path in recipe.demos {
            match manifest.iter().find(|page| page["path"] == *path) {
                Some(page) => demos_out.push(json!({ "path": path, "status": page["status"], "renderer": page["renderer"] })),
                None => not_available.push(json!({ "demo": path, "reason": "demo 清单里没有这个页面", "recipe": recipe.id })),
            }
        }
        for step in recipe.steps {
            if !steps.contains(&step.to_string()) {
                steps.push((*step).to_string());
            }
        }
        for keyword in recipe.boundary_keywords {
            if let Some(boundary) = boundary_list.iter().find(|b| b.text.contains(keyword)) {
                let item = json!({ "title": boundary.title, "level": boundary.level, "recipe": recipe.id });
                if !limits.contains(&item) {
                    limits.push(item);
                }
            }
        }
        for bootstrap in recipe.bootstrap {
            if !bootstraps.contains(bootstrap) {
                bootstraps.push(bootstrap);
            }
        }
    }

    // 目标里没被配方覆盖的英文词：拿去能力矩阵里再搜一遍，免得漏掉相关能力。
    let covered: Vec<String> = matched
        .iter()
        .flat_map(|recipe| recipe.keywords.iter())
        .map(|k| k.to_string())
        .collect();
    let mut other: Vec<Value> = Vec::new();
    for word in goal.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.len() >= 4) {
        if covered.iter().any(|k| k == word) || other.iter().any(|o| o["term"] == word) {
            continue;
        }
        let hits: Vec<String> = matrix
            .iter()
            .filter(|c| {
                let text = format!("{} {}", c["id"].as_str().unwrap_or(""), c["title"].as_str().unwrap_or("").to_lowercase());
                c["status"] == "real" && text.contains(word)
            })
            .take(4)
            .map(|c| c["id"].as_str().unwrap_or("").to_string())
            .collect();
        if !hits.is_empty() {
            other.push(json!({ "term": word, "capabilities": hits }));
        }
    }

    let mut warning = String::new();
    if matched.is_empty() {
        warning = "没有命中任何配方：换个说法，或用 capabilities_query 按关键字直接搜能力。".to_string();
    } else if !not_available.is_empty() {
        warning = format!("配方里有 {} 项目前没有证据（见 not_available），不要把它们写进方案。", not_available.len());
    }
    Ok(json!({
        "goal": goal,
        "source": source_name(&repo),
        "matched_recipes": matched.iter().map(|r| json!({ "id": r.id, "title": r.title })).collect::<Vec<_>>(),
        "steps": steps,
        "capabilities": {
            "real": real,
            "partial": partial,
            "note": "real = 有自动化测试证据；partial = 只有源码 / demo 证据。",
        },
        "api": api_out,
        "demos": demos_out,
        "not_available": not_available,
        "known_limits": limits,
        "other_relevant_capabilities": other,
        "bootstrap": bootstraps.iter().map(|id| BOOTSTRAPS.iter().find(|(k, _, _)| k == id).map(|(_, what, code)| json!({ "id": id, "what": what, "code": code }))).collect::<Vec<_>>(),
        "warning": warning,
        "next": "api_get {symbol} 拿准确签名；demo_search 找页面；动手前过一遍 boundaries。",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::Repo;

    /// 守门：配方只是联想表，它指向的每一项都必须真实存在 —— 能力在矩阵里、符号在 API 面里、demo 在清单里。
    #[test]
    fn every_recipe_reference_resolves() {
        let repo = Repo::load();
        let matrix = repo.matrix["capabilities"].as_array().unwrap();
        let index = crate::api::all_symbols(&repo);
        let manifest = repo.manifest["pages"].as_array().unwrap();
        for recipe in RECIPES {
            for id in recipe.capabilities {
                assert!(matrix.iter().any(|c| c["id"] == *id), "{}: 能力 {id} 不在矩阵里", recipe.id);
            }
            for (surface, owner, name) in recipe.api {
                assert!(index.iter().any(|s| s.matches(*surface, owner, name)), "{}: 符号 {surface}::{name} 不在 API 面里", recipe.id);
            }
            for path in recipe.demos {
                assert!(manifest.iter().any(|p| p["path"] == *path), "{}: demo {path} 不在清单里", recipe.id);
            }
            assert!(!recipe.steps.is_empty() && !recipe.keywords.is_empty());
            for bootstrap in recipe.bootstrap {
                assert!(BOOTSTRAPS.iter().any(|(k, _, _)| *k == *bootstrap), "{}: bootstrap {bootstrap}", recipe.id);
            }
            for keyword in recipe.boundary_keywords {
                assert!(
                    read_boundaries(&repo.readme()).iter().any(|b| b.text.contains(*keyword)),
                    "{}: README「尚未实现」里找不到 {keyword:?}",
                    recipe.id
                );
            }
        }
        let mut ids: Vec<&str> = RECIPES.iter().map(|r| r.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), RECIPES.len(), "配方 id 不得重复");
    }

    /// 守门：bootstrap 代码片段里点到的符号必须真的存在。
    #[test]
    fn bootstrap_snippets_only_name_real_symbols() {
        let repo = Repo::load();
        let index = crate::api::all_symbols(&repo);
        for name in ["create_mesh", "set_position", "set_camera", "set_demo", "initialize", "render"] {
            assert!(index.iter().any(|s| s.matches("wasm", "BoxEngineWasm", name)), "{name}");
        }
        // gameplay 的类型是 owner（构造函数名恒为 new），成员按 (owner, name) 核对。
        for owner in ["NavGrid", "SeededRng"] {
            assert!(index.iter().any(|s| s.matches("gameplay", owner, "new")), "{owner}");
        }
        for (owner, name) in [("NavGrid", "find_path"), ("NavGrid", "set_walkable"), ("SeededRng", "fork")] {
            assert!(index.iter().any(|s| s.matches("gameplay", owner, name)), "{owner}.{name}");
        }
        for name in ["WebGLRenderer", "PerspectiveCamera", "OrbitControls", "DirectionalLight", "AmbientLight"] {
            assert!(index.iter().any(|s| s.matches("js", "", name)), "{name}");
        }
        assert!(CORE_BOOT.contains("engine.render(now)") && GAMEPLAY_BOOT.contains("new NavGrid(32, 32)"));
    }

    #[test]
    fn recipes_resolve_against_live_evidence() {
        let physics = run(&json!({"goal": "做一个有物理和跳跃的 3D 场景"})).unwrap();
        let recipes: Vec<&str> = physics["matched_recipes"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert!(recipes.contains(&"physics-3d") && recipes.contains(&"3d-scene-basics"), "{recipes:?}");
        assert!(physics["capabilities"]["real"].as_array().unwrap().iter().any(|c| c["id"] == "physics.character"));
        assert!(physics["capabilities"]["partial"].as_array().unwrap().is_empty(), "配方里的能力都应是 real");
        assert!(physics["not_available"].as_array().unwrap().is_empty(), "每项引用都应能解析: {}", physics["not_available"]);
        assert!(physics["api"].as_array().unwrap().iter().any(|a| a["name"] == "character_jump"), "API 列表应含 character_jump");
        assert!(physics["known_limits"].as_array().unwrap().iter().any(|l| l["title"].as_str().unwrap().contains("物理 v1")), "物理的受控子集边界要带出来");
        assert!(physics["bootstrap"].as_array().unwrap().iter().any(|b| b["id"] == "wasm-core"));

        let three = run(&json!({"goal": "把 three.js 项目迁移过来"})).unwrap();
        assert_eq!(three["matched_recipes"][0]["id"], "three-js-migration");
        assert!(three["bootstrap"].as_array().unwrap().iter().any(|b| b["id"] == "three-compat"));

        let nav = run(&json!({"goal": "NPC 寻路与群体"})).unwrap();
        assert!(nav["matched_recipes"].as_array().unwrap().iter().any(|r| r["id"] == "navigation"));
        assert!(nav["api"].as_array().unwrap().iter().any(|a| a["name"] == "find_path"));
        assert!(nav["bootstrap"].as_array().unwrap().iter().any(|b| b["id"] == "gameplay"));
    }

    #[test]
    fn unmatched_goals_say_so_instead_of_guessing() {
        let none = run(&json!({"goal": "量子纠缠"})).unwrap();
        assert!(none["matched_recipes"].as_array().unwrap().is_empty());
        assert!(none["steps"].as_array().unwrap().is_empty());
        assert!(none["warning"].as_str().unwrap().contains("没有命中任何配方"));
        assert!(run(&json!({"goal": "x"})).is_err());
        assert!(run(&json!({})).is_err());
    }
}
