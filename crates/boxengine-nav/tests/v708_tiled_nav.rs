// Ported from BoxUniverse (Apache-2.0, same authors), 2026-12-13; copied verbatim, crate paths rewritten.
//! V708：分瓦片 NavMesh 集成测试——>200m 大地图全覆盖 + 跨瓦片寻路 +
//! 门户墙体阻断 + 确定性。
use glam::Vec3;
use boxengine_nav::navmesh::{AreaType, NavMeshConfig, PathQueryConfig};
use boxengine_nav::tiled::{build_tiled, TiledNavMeshConfig};

/// 生成 [size_m]² 缓坡地形三角网（行主序格网，函数式高度）。
fn sloped_terrain(size_m: f32, spacing: f32) -> Vec<(Vec3, Vec3, Vec3, AreaType)> {
    let n = (size_m / spacing).round() as i32;
    let half = size_m * 0.5;
    let height_at =
        |x: f32, z: f32| -> f32 { 0.04 * x + 0.6 * (z * 0.05).sin() };
    let mut tris = Vec::new();
    for iz in 0..n {
        for ix in 0..n {
            let x0 = -half + ix as f32 * spacing;
            let z0 = -half + iz as f32 * spacing;
            let x1 = x0 + spacing;
            let z1 = z0 + spacing;
            let p00 = Vec3::new(x0, height_at(x0, z0), z0);
            let p10 = Vec3::new(x1, height_at(x1, z0), z0);
            let p11 = Vec3::new(x1, height_at(x1, z1), z1);
            let p01 = Vec3::new(x0, height_at(x0, z1), z1);
            tris.push((p00, p10, p11, AreaType::Walkable));
            tris.push((p00, p11, p01, AreaType::Walkable));
        }
    }
    tris
}

/// V708 主验收：300×300m 缓坡大地形分瓦片烘焙——跨 ≥4 瓦片对角寻路必须真连通，
/// 且每瓦片顶点数远低于 u16 帽（untiled 同地形必然饱和截断）。
#[test]
fn v708_tiled_300m_terrain_cross_tile_path_is_connected() {
    let tris = sloped_terrain(300.0, 3.0);
    let cfg = NavMeshConfig {
        cell_size: 0.6,
        cell_height: 0.2,
        ..Default::default()
    };
    let tiled = build_tiled(&tris, &cfg, &TiledNavMeshConfig { tile_size: 64.0 });
    let stats = tiled.stats();
    println!(
        "tiled 300m: tiles={}/{} walkable={} polys={} verts={} portals={} overflow={}",
        stats.tiles_total, tiled.tiles_x * tiled.tiles_z, stats.tiles_walkable,
        stats.polygons_total, stats.vertices_total, stats.portals_total,
        stats.tiles_overflow_skipped
    );
    assert_eq!(stats.tiles_overflow_skipped, 0, "64m 瓦片不得顶点饱和");
    assert!(stats.tiles_walkable >= 25, "300m/64m 应 ≥ 5×5 瓦片全覆盖");
    for (i, t) in tiled.tiles.iter().enumerate() {
        if let Some(m) = t {
            assert!(
                m.vertices.len() < 60_000,
                "瓦片 {i} 顶点数 {} 逼近 u16 帽",
                m.vertices.len()
            );
        }
    }
    assert!(stats.portals_total > 50, "相邻瓦片必须有门户（实际 {}）", stats.portals_total);

    let start = Vec3::new(-140.0, 0.0, -140.0);
    let end = Vec3::new(140.0, 0.0, 140.0);
    let path = tiled.find_path(start, end, &PathQueryConfig::default());
    println!(
        "cross-tile path: partial={} len={:.1} pts={}",
        path.partial,
        path.length,
        path.points.len()
    );
    assert!(!path.partial, "300m 大地面对角必须真连通：{path:?}");
    assert!(path.length > 380.0, "对角路径长度应 > 380m（实际 {}）", path.length);
    assert!(path.points.len() >= 4, "跨瓦片路径应有足够拐点");
}

/// V708 确定性钉：同输入两次烘焙 → 统计与门户表完全一致，路径前 3 点逐位一致。
#[test]
fn v708_tiled_build_is_deterministic() {
    let tris = sloped_terrain(200.0, 3.0);
    let cfg = NavMeshConfig {
        cell_size: 0.6,
        cell_height: 0.2,
        ..Default::default()
    };
    let tcfg = TiledNavMeshConfig { tile_size: 64.0 };
    let a = build_tiled(&tris, &cfg, &tcfg);
    let b = build_tiled(&tris, &cfg, &tcfg);
    assert_eq!(a.stats(), b.stats(), "统计必须一致");
    assert_eq!(a.portals(), b.portals(), "门户表必须一致");
    let s = Vec3::new(-90.0, 0.0, -90.0);
    let e = Vec3::new(90.0, 0.0, 90.0);
    let pa = a.find_path(s, e, &PathQueryConfig::default());
    let pb = b.find_path(s, e, &PathQueryConfig::default());
    assert_eq!(pa.partial, pb.partial);
    assert!((pa.length - pb.length).abs() < 1e-4);
    for (x, y) in pa.points.iter().zip(pb.points.iter()).take(3) {
        assert!((x - y).length() < 1e-5, "路径点必须逐位一致");
    }
}

/// V708 门户语义钉：跨瓦片砌一道留门洞的墙，起终点与门洞**错位**（z=-15），
/// 直线必穿墙 ⇒ 路径必须绕经门洞（z≈0）穿越，不得穿墙。
/// 墙沿 x=0（跨界线）延展，z ∈ [-30,-4] ∪ [4,30]，门洞 z ∈ [-4,4]。
#[test]
fn v708_tiled_portal_respects_wall_gap() {
    let ground = sloped_terrain(128.0, 3.0);
    let mut tris = ground;
    // 墙：高 6m 的竖直面（法线水平 → agent_max_slope 过滤为 Blocked，
    // 且其本身在 XZ 投影上是薄片——两侧地面各自独立网格化）。
    for (z0, z1) in [(-30.0f32, -4.0f32), (4.0f32, 30.0f32)] {
        let steps = ((z1 - z0) / 2.0).ceil() as i32;
        for i in 0..steps {
            let za = z0 + (z1 - z0) * (i as f32 / steps as f32);
            let zb = z0 + (z1 - z0) * ((i + 1) as f32 / steps as f32);
            let w = 0.4;
            // 双面竖墙薄片（墙基下沉到 y=-1，保证柱顶 span 恒 Blocked 防墙下穿越）。
            let a = Vec3::new(-w / 2.0, -1.0, za);
            let b = Vec3::new(w / 2.0, -1.0, za);
            let c = Vec3::new(w / 2.0, 6.0, zb);
            let d = Vec3::new(-w / 2.0, 6.0, zb);
            let e2 = Vec3::new(-w / 2.0, -1.0, zb);
            let f = Vec3::new(w / 2.0, -1.0, za);
            tris.push((a, b, c, AreaType::Walkable));
            tris.push((a, c, d, AreaType::Walkable));
            tris.push((a, e2, d, AreaType::Walkable));
            tris.push((f, b, c, AreaType::Walkable));
        }
    }
    let cfg = NavMeshConfig {
        cell_size: 0.6,
        cell_height: 0.2,
        ..Default::default()
    };
    let tiled = build_tiled(&tris, &cfg, &TiledNavMeshConfig { tile_size: 64.0 });
    // 门户语义前置钉：跨界线 x=0 两侧必须在门洞区（z∈[-4,4]）发现门户。
    let pair_portals = tiled.portals().get(&(0, 1)).cloned().unwrap_or_default();
    assert!(
        pair_portals.iter().any(|p| p[2].abs() <= 4.0),
        "门洞区必须发现跨瓦片门户（实际 {} 个门户点，样例 {:?}）",
        pair_portals.len(),
        pair_portals.first()
    );
    // 起终点在墙后侧 z=-15 对峙——直线必穿墙，唯一通路 = 绕 z∈[-4,4] 门洞。
    let start = Vec3::new(-20.0, 0.0, -15.0);
    let end = Vec3::new(20.0, 0.0, -15.0);
    let path = tiled.find_path(start, end, &PathQueryConfig::default());
    println!(
        "wall-gap path: partial={} len={:.1} pts={:?}",
        path.partial,
        path.length,
        path.points.iter().take(8).collect::<Vec<_>>()
    );
    assert!(!path.partial, "门洞存在 ⇒ 必须连通（portal 应只经 z∈[-4,4]）");
    // 穿墙语义钉：连续点对在墙体 z 区间（|z|>4.2）内从墙左侧（x≤-0.2）跳到
    // 右侧（x≥0.2）即穿墙；贴墙行走（同侧、x≈∓0.4）合法。
    for w in path.points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid_z = (a.z + b.z) * 0.5;
        if mid_z.abs() > 4.2 {
            let straddle = (a.x <= -0.2 && b.x >= 0.2) || (a.x >= 0.2 && b.x <= -0.2);
            assert!(!straddle, "路径穿墙：{a:?} → {b:?}");
        }
    }
    // 直线 40m；绕门洞（z 从 -15 绕到 ~-4 门洞再回 -15）→ 长度显著大于直线。
    assert!(path.length > 55.0, "绕门洞路径应 > 55m（实际 {}）", path.length);
    assert!(path.length < 150.0, "长度异常：{}", path.length);
}

/// V712 巨三角形裁剪钉：整片地面（2 个跨 520m 巨三角形）必须被裁到各瓦片
/// 扩核矩形——0 瓦片饱和、全覆盖、跨瓦片对角寻路真连通（修复前 36 瓦片全
/// 饱和 u16::MAX、全垃圾多边形）。
#[test]
fn v712_giant_triangle_tiles_no_saturation() {
    // 260×260m 地面 = 2 个巨三角形（同 V712 试玩官真机路径输入形态）。
    let ground = vec![
        (
            Vec3::new(-130.0, 0.0, -130.0),
            Vec3::new(130.0, 0.0, -130.0),
            Vec3::new(130.0, 0.0, 130.0),
            AreaType::Walkable,
        ),
        (
            Vec3::new(-130.0, 0.0, -130.0),
            Vec3::new(130.0, 0.0, 130.0),
            Vec3::new(-130.0, 0.0, 130.0),
            AreaType::Walkable,
        ),
    ];
    let cfg = boxengine_nav::navmesh::NavMeshConfig {
        cell_size: 0.6,
        cell_height: 0.2,
        ..Default::default()
    };
    let tiled = boxengine_nav::tiled::build_tiled(
        &ground,
        &cfg,
        &boxengine_nav::tiled::TiledNavMeshConfig { tile_size: 64.0 },
    );
    let st = tiled.stats();
    assert_eq!(
        st.tiles_overflow_skipped, 0,
        "巨三角形必须裁剪到位（实际 {} 瓦片饱和）",
        st.tiles_overflow_skipped
    );
    assert!(st.tiles_walkable >= 25, "260m 世界应 ≥ 5×5 瓦片全覆盖");
    assert!(
        st.polygons_total > 100_000,
        "细格网覆盖应保留（实际 {}）",
        st.polygons_total
    );
    let path = tiled.find_path(
        Vec3::new(-120.0, 0.0, -120.0),
        Vec3::new(120.0, 0.0, 120.0),
        &boxengine_nav::navmesh::PathQueryConfig::default(),
    );
    assert!(!path.partial, "巨三角形世界跨瓦片对角必须真连通");
}
