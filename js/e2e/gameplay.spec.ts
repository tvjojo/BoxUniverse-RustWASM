import { expect, test, type Page } from '@playwright/test';

/**
 * Gameplay package (crates/boxengine-gameplay-wasm → gameplay-pkg/, ported verbatim from
 * BoxUniverse) running inside a real browser.
 *
 * The crates' own behaviour is covered on the host (`cargo test -p boxengine-gameplay-wasm`).
 * What only a browser can prove is covered here: the wasm module loads and instantiates, the
 * JS-facing shapes behave as documented (TypedArray layouts, BigInt state, Option → undefined),
 * and the demo page's simulation really runs on wasm data.
 *
 * The page is opened with `?fixed`, so nothing advances on its own: `step(n)` moves the
 * simulation exactly n fixed ticks and the assertions are deterministic.
 */

const PAGE = '/examples/rust/gameplay.html?fixed';
// Fixed simulation step used by the demo page (and by the specs that mirror the host tests).
const STEP = 1 / 60;

type Summary = {
  frames: number;
  grid: { cols: number; rows: number; wallCells: number; reachable: number; goal: number[]; patrol: number[] };
  agents: { total: number; arrived: number; moved: number; inWall: number };
  hero: {
    x: number; y: number; status: string; see: boolean; moveTarget: number[];
    distanceToPatrol: number; pathCells: number; smoothedCells: number;
  };
  crowd: { total: number; moved: number; polygons: number; pathPoints: number; pathPartial: boolean };
  physics: { bodies: number; colliders: number; maxSpeed: number; minY: number; phases: number[] };
  tiles: { blobChecked: number; blobMismatch: number; isolated: number; paintedIsolated: number };
  chunked: { loaded: number; expected: number; tilesInFirstChunkArea: number; visible: number };
  i18n: { locale: string; arrived: string };
};

type GameplayWindow = Window & {
  __gameplay?: {
    ready: boolean;
    pkg: any;
    reset(): Summary;
    step(frames: number): Summary;
    summary(): Summary;
    setGoal(x: number, y: number): boolean;
    see(flag: boolean): void;
    target(x: number, y: number): void;
  };
  // Injected by `open()` before the page scripts run.
  __gp: {
    pkg(): any;
    walled(): any;
    pairs(flat: ArrayLike<number>): [number, number][];
  };
};

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
  });
  return errors;
}

async function open(page: Page): Promise<string[]> {
  const errors = collectErrors(page);
  await page.addInitScript(() => {
    const w = window as GameplayWindow;
    w.__gp = {
      pkg: () => w.__gameplay!.pkg,
      // 10×10 网格，x = 4 的 y ∈ 0..=6 一列是墙（与 host 单测同一个布局）。
      walled: () => {
        const grid = new w.__gameplay!.pkg.NavGrid(10, 10);
        for (let y = 0; y <= 6; y++) grid.set_walkable(4, y, false);
        return grid;
      },
      pairs: (flat: ArrayLike<number>) => {
        const out: [number, number][] = [];
        for (let i = 0; i + 1 < flat.length; i += 2) out.push([flat[i], flat[i + 1]]);
        return out;
      },
    };
  });
  await page.goto(PAGE);
  await page.waitForFunction(() => {
    const gameplay = (window as GameplayWindow).__gameplay;
    return gameplay?.ready === true && typeof gameplay.step === 'function';
  });
  return errors;
}

type PixelStats = { distinct: number; coverage: number; colors: string[] };

async function readCanvas(page: Page): Promise<PixelStats> {
  return page.evaluate(() => {
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const ctx = canvas.getContext('2d')!;
    const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const counts = new Map<number, number>();
    let nonBackground = 0;
    let samples = 0;
    const background = [11, 16, 32]; // #0b1020: the three panels' backdrop
    for (let i = 0; i < data.length; i += 4 * 7) {
      const key = (data[i] << 16) | (data[i + 1] << 8) | data[i + 2];
      counts.set(key, (counts.get(key) || 0) + 1);
      if (Math.abs(data[i] - background[0]) + Math.abs(data[i + 1] - background[1]) + Math.abs(data[i + 2] - background[2]) > 12) nonBackground += 1;
      samples += 1;
    }
    const top = [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12);
    return {
      distinct: counts.size,
      coverage: nonBackground / samples,
      colors: top.map(([key, n]) => `#${key.toString(16).padStart(6, '0')}×${n}`),
    };
  });
}

test.describe('gameplay package (ported from BoxUniverse) in a real browser', () => {
  test('the page loads the wasm package cleanly and draws a non-blank picture', async ({ page }) => {
    const errors = await open(page);
    expect(errors).toEqual([]);

    const summary = await page.evaluate(() => (window as GameplayWindow).__gameplay!.step(1));
    // One deterministic map: seeded RNG + flood-fill-derived goal / patrol point.
    expect(summary.grid.cols).toBe(48);
    expect(summary.grid.rows).toBe(28);
    expect(summary.grid.wallCells).toBeGreaterThan(100);
    expect(summary.grid.reachable).toBeGreaterThan(800);
    expect(summary.grid.goal).not.toEqual([1, 1]);
    expect(summary.grid.patrol).not.toEqual(summary.grid.goal);

    // Pixel evidence: walls, crowd, hero path, physics bodies and labels are all on screen.
    const pixels = await readCanvas(page);
    expect(pixels.distinct, pixels.colors.join(' ')).toBeGreaterThanOrEqual(12);
    expect(pixels.coverage, pixels.colors.join(' ')).toBeGreaterThan(0.25);
    // A second run of the same seed is the same world (determinism end to end).
    await page.evaluate(() => (window as GameplayWindow).__gameplay!.reset());
    const again = await page.evaluate(() => (window as GameplayWindow).__gameplay!.step(1));
    expect(again.hero).toEqual(summary.hero);
    expect(again.agents).toEqual(summary.agents);
  });

  test('SeededRng: same seed → same stream, forks are independent, state round-trips exactly', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      const stream = (rng: any, n: number) => Array.from({ length: n }, () => rng.next_u32());
      const a = new P.SeededRng(7);
      const b = new P.SeededRng(7);
      const c = new P.SeededRng(8);
      const seqA = stream(a, 16);
      const seqB = stream(b, 16);
      const seqC = stream(c, 16);
      const forkA = stream(a.fork(1), 8);
      const forkB = stream(a.fork(2), 8);
      const state = a.raw_state();
      const next = a.next_u32();
      const restoredNext = P.SeededRng.from_raw_state(state).next_u32();
      const fromJson = P.SeededRng.from_json(a.to_json());
      const floats = Array.from({ length: 200 }, () => a.next_f64());
      const ints = Array.from({ length: 400 }, () => a.int_in(2, 5));
      const weights = new Float32Array([1, 0, 0, 0, 9]);
      const picks = Array.from({ length: 400 }, () => a.weighted_pick(weights));
      return {
        seqA, seqB, seqC, forkA, forkB,
        stateType: typeof state, sameNext: next === restoredNext, fromJsonIsRng: typeof fromJson?.next_u32 === 'function',
        floats, ints, picks, shuffle: Array.from(new P.SeededRng(3).shuffle(10)),
        emptyIndex: new P.SeededRng(3).index(0), chanceBounds: [new P.SeededRng(3).chance(0), new P.SeededRng(3).chance(1)],
      };
    });
    expect(result.seqA).toEqual(result.seqB);
    expect(result.seqA).not.toEqual(result.seqC);
    expect(result.forkA).not.toEqual(result.forkB);
    expect(result.stateType).toBe('bigint');
    expect(result.sameNext).toBe(true);
    expect(result.fromJsonIsRng).toBe(true);
    expect(result.floats.every((f: number) => f >= 0 && f < 1)).toBe(true);
    expect(Math.max(...result.ints)).toBe(5);
    expect(Math.min(...result.ints)).toBe(2);
    expect(new Set(result.picks)).toEqual(new Set([0, 4]));
    expect([...result.shuffle].sort((x: number, y: number) => x - y)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    expect(result.emptyIndex).toBe(0);
    expect(result.chanceBounds).toEqual([false, true]);
  });

  test('NavGrid: A* routes around walls, 8-way is shorter, smoothing never lengthens', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const { pkg, walled, pairs } = (window as GameplayWindow).__gp;
      const grid = walled();
      const size = [grid.width(), grid.height()];
      const four = pairs(grid.find_path(0, 0, 9, 0));
      const eight = pairs(grid.find_path_options(0, 0, 9, 0, true, false));
      const cut = pairs(grid.find_path_options(0, 0, 9, 0, true, true));
      const smoothed = pairs(grid.smooth_path(new Int32Array(eight.flat())));
      const stats = Array.from(grid.stats());
      const allWalkable = (path: [number, number][]) => path.every(([x, y]) => grid.is_walkable(x, y));
      const bounds = [grid.in_bounds(9, 9), grid.in_bounds(10, 0), grid.in_bounds(-1, 0)];
      grid.set_walkable(10, 10, false);
      const costs = [grid.get_cost(4, 3), grid.get_cost(-1, -1)];
      grid.set_cost(2, 2, 4);
      const setCost = grid.get_cost(2, 2);
      const unreachable = grid.find_path(0, 0, 4, 3);
      const startInWall = grid.find_path(4, 0, 9, 0);
      const batch = Array.from(grid.find_paths_batch(new Int32Array([0, 0, 9, 0, 0, 0, 0, 9]), true, false, 100000));
      // Elevation: a level-10 ridge that is too high to climb with max_step 3.
      const levels = new Int16Array(100);
      for (let y = 0; y < 10; y++) levels[y * 10 + 2] = 10;
      const elevation = [
        grid.has_elevation(), grid.set_elevation(levels, 3), grid.has_elevation(), grid.elevation_at(2, 0),
        grid.can_step(1, 0, 2, 0), grid.can_step(0, 0, 1, 0), grid.set_elevation(new Int16Array([0, 1]), 1),
      ];
      const afterDisable = [grid.set_elevation(new Int16Array([]), 1), grid.has_elevation(), grid.can_step(1, 0, 2, 0)];
      grid.clear();
      return {
        size, four, cut, eight, smoothed, stats, bounds, costs, setCost,
        fourWalkable: allWalkable(four), eightWalkable: allWalkable(eight), smoothedWalkable: allWalkable(smoothed),
        unreachable, startInWall, batchLength: batch.length,
        elevation, elevationAfter: [grid.elevation_at(2, 0), grid.elevation_at(99, 99)], afterDisable,
        cleared: grid.is_walkable(4, 3),
      };
    });
    expect(result.size).toEqual([10, 10]);
    expect(result.bounds).toEqual([true, false, false]);
    expect(result.costs).toEqual([1, Infinity]);
    expect(result.setCost).toBe(4);
    expect(result.four).toHaveLength(24);
    expect(result.four[0]).toEqual([0, 0]);
    expect(result.four[23]).toEqual([9, 0]);
    for (let i = 1; i < result.four.length; i++) {
      const [ax, ay] = result.four[i - 1];
      const [bx, by] = result.four[i];
      expect(Math.abs(ax - bx) + Math.abs(ay - by)).toBe(1);
    }
    expect(result.eight).toHaveLength(17);
    expect(result.cut.length).toBeLessThanOrEqual(result.eight.length);
    expect(result.smoothed.length).toBeLessThanOrEqual(result.eight.length);
    expect(result.smoothed[0]).toEqual([0, 0]);
    expect(result.smoothed[result.smoothed.length - 1][0]).toBe(9);
    expect(result.fourWalkable && result.eightWalkable && result.smoothedWalkable).toBe(true);
    // Telemetry: nodes visited / expanded; elapsed_us is 0 on wasm32 (no Instant: "not measured").
    expect(result.stats).toHaveLength(3);
    expect(result.stats[0]).toBeGreaterThan(0);
    expect(result.stats[1]).toBeGreaterThan(0);
    expect(result.stats[2]).toBe(0);
    expect(result.unreachable).toBeUndefined();
    expect(result.startInWall).toBeUndefined();
    // Two requests in one batch: at least as many cells as the single 8-way path.
    expect(result.batchLength).toBeGreaterThanOrEqual(result.eight.length * 2);
    expect(result.elevation).toEqual([false, true, true, 10, false, true, false]);
    expect(result.elevationAfter).toEqual([undefined, undefined]);
    expect(result.afterDisable).toEqual([true, false, true]);
    expect(result.cleared).toBe(true);
  });

  test('FlowField: every reachable cell is a unit vector towards the goal, the rest is zero', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const { pkg, walled } = (window as GameplayWindow).__gp;
      const grid = walled();
      const goal = [9, 0];
      const field = pkg().FlowField.build(grid, goal[0], goal[1]);
      if (!field) throw new Error('the flow field should build on a walkable goal');
      // Independent reachability on the page side (4-way flood fill).
      const seen = new Set([goal.join(',')]);
      const queue = [goal];
      for (let head = 0; head < queue.length; head++) {
        const [x, y] = queue[head];
        for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const nx = x + dx, ny = y + dy, key = `${nx},${ny}`;
          if (nx < 0 || ny < 0 || nx > 9 || ny > 9 || !grid.is_walkable(nx, ny) || seen.has(key)) continue;
          seen.add(key);
          queue.push([nx, ny]);
        }
      }
      let unreachable = 0, unit = 0, followed = 0, nonGoalReachable = 0, hops = 0;
      for (let y = 0; y < 10; y++) {
        for (let x = 0; x < 10; x++) {
          const d = Array.from(field.sample(x, y)) as number[];
          const zero = d[0] === 0 && d[1] === 0;
          if (!seen.has(`${x},${y}`)) {
            if (zero) unreachable += 1;
            continue;
          }
          if (x === goal[0] && y === goal[1]) continue;
          nonGoalReachable += 1;
          if (Math.abs(Math.hypot(d[0], d[1]) - 1) < 1e-5) unit += 1;
          // Walk the field cell by cell: it has to arrive at the goal.
          let cx = x, cy = y;
          let steps = 0;
          for (; steps < 100 && (cx !== goal[0] || cy !== goal[1]); steps++) {
            const dir = Array.from(field.sample(cx, cy)) as number[];
            const nx = cx + Math.sign(dir[0]), ny = cy + Math.sign(dir[1]);
            if ((nx === cx && ny === cy) || !grid.is_walkable(nx, ny)) break;
            cx = nx; cy = ny;
          }
          if (cx === goal[0] && cy === goal[1]) {
            followed += 1;
            hops += steps;
          }
        }
      }
      const directions = Array.from(field.directions()) as number[];
      return {
        reachable: seen.size, unreachable, nonGoalReachable, unit, followed, hops,
        directionsLength: directions.length,
        sampleGoal: Array.from(field.sample(9, 0)), sampleWall: Array.from(field.sample(4, 3)), outside: field.sample(10, 0),
        blockedGoal: pkg().FlowField.build(grid, 4, 0),
      };
    });
    expect(result.reachable).toBe(93);
    expect(result.nonGoalReachable).toBe(92);
    expect(result.unreachable).toBe(7);
    expect(result.unit).toBe(result.nonGoalReachable);
    expect(result.followed, `${result.followed}/${result.nonGoalReachable} cells flow to the goal`).toBe(result.nonGoalReachable);
    expect(result.hops).toBeGreaterThan(0);
    expect(result.directionsLength).toBe(200);
    expect(result.sampleGoal).toEqual([0, 0]);
    expect(result.sampleWall).toEqual([0, 0]);
    expect(result.outside).toBeUndefined();
    expect(result.blockedGoal).toBeUndefined();
  });

  test('Tilemap + ChunkedTilemap: blob masks and chunk bookkeeping match independent math', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      const map = new P.Tilemap(16, 16);
      for (let y = 5; y < 8; y++) for (let x = 5; x < 8; x++) map.set_tile(x, y, 1);
      map.set_tile(20, 20, 7);
      const decor = new P.Tilemap(16, 16);
      const painted = map.paint_blob(decor, '{"default":10,"by_mask":{"0":11}}', 0, 0, 31, 31);
      let isolated = 0, solid = 0;
      for (let y = 5; y < 8; y++) for (let x = 5; x < 8; x++) decor.get_tile(x, y) === 11 ? isolated++ : solid++;
      const loneTile = decor.get_tile(20, 20);
      const all = Array.from(map.tiles_in_rect(0, 0, 31, 31));
      const rule = new P.Tilemap(16, 16);
      rule.fill_rect(0, 0, 9, 9, 1);
      rule.add_rule_tile(JSON.stringify({
        name: 'wall', default_tile_id: 5,
        rules: [{ output_tile_id: 6, neighbors: [[1, 0, 'Filled'], [-1, 0, 'Empty']] }],
      }));
      const ruleApplied = [rule.apply_rule_tile(0, 0, 'wall'), rule.apply_rule_tile(5, 5, 'wall'), rule.get_tile(0, 0)];
      rule.clear_rect(0, 0, 0, 9);
      const afterClear = [rule.get_tile(0, 0), rule.get_tile(1, 0), map.has_tile(21, 21)];

      const chunked = new P.ChunkedTilemap(16, 16, 8);
      for (let y = 5; y < 8; y++) for (let x = 5; x < 8; x++) chunked.set_tile(x, y, 1);
      chunked.set_tile(20, 20, 7);
      return {
        cellSize: [map.cell_width(), map.cell_height()], count: map.tile_count(),
        // N=1 NE=2 E=4 SE=8 S=16 SW=32 W=64 NW=128.
        corner: map.blob_mask(5, 5), edge: map.blob_mask(6, 5), centre: map.blob_mask(6, 6), alone: map.blob_mask(20, 20), empty: map.blob_mask(0, 0),
        allIds: [...new Set(all.filter((_v, i) => i % 3 === 2))], allCount: all.length / 3,
        bbox: Array.from(map.bounding_box()),
        painted, isolated, solid, loneTile, decorCount: decor.tile_count(),
        world: Array.from(map.cell_to_world(3, 4)), cell: Array.from(map.world_to_cell(48, 64)),
        ruleApplied, afterClear,
        chunkSize: chunked.chunk_size(), coords: Array.from(chunked.chunk_coords(20, 20)),
        loadedBefore: chunked.loaded_count(), countBefore: chunked.tile_count(),
        visible: Array.from(chunked.visible_tiles(0, 0, 7, 7)),
        active: Array.from(chunked.active_chunks(0, 0, 7, 7)),
        unloaded: chunked.unload_far(0, 0, 7, 7, 1),
        loadedAfter: chunked.loaded_count(), farGone: chunked.is_loaded(2, 2), countAfter: chunked.tile_count(),
        removed: [chunked.remove_tile(6, 6), chunked.remove_tile(6, 6), chunked.tile_count()],
      };
    });
    expect(result.cellSize).toEqual([16, 16]);
    expect(result.count).toBe(10);
    expect(result.corner).toBe(4 + 8 + 16);
    // Top edge of the block: N and NE are empty, everything else is filled.
    expect(result.edge).toBe(4 + 8 + 16 + 32 + 64);
    expect(result.centre).toBe(255);
    expect(result.alone).toBe(0);
    expect(result.empty).toBe(0);
    expect(result.allIds.sort()).toEqual([1, 7]);
    expect(result.allCount).toBe(10);
    expect(result.bbox).toEqual([5, 5, 20, 20]);
    expect(result.painted).toBe(10);
    expect(result.decorCount).toBe(10);
    // A solid 3×3 block has no isolated cell; the lone tile at (20, 20) is the isolated one.
    expect(result.isolated).toBe(0);
    expect(result.solid).toBe(9);
    expect(result.loneTile).toBe(11);
    expect(result.world).toEqual([48, 64]);
    expect(result.cell).toEqual([3, 4]);
    // Rule tile: 6 where (right filled, left empty); where no rule matches the default id 5 is written.
    expect(result.ruleApplied).toEqual([6, 5, 6]);
    expect(result.afterClear).toEqual([undefined, 1, false]);

    expect(result.chunkSize).toBe(8);
    expect(result.coords).toEqual([2, 2]);
    expect(result.loadedBefore).toBe(2);
    expect(result.countBefore).toBe(10);
    expect(result.visible).toEqual([5, 5, 1, 6, 5, 1, 7, 5, 1, 5, 6, 1, 6, 6, 1, 7, 6, 1, 5, 7, 1, 6, 7, 1, 7, 7, 1]);
    expect(result.active).toEqual([0, 0]);
    expect(result.unloaded).toBe(1);
    expect(result.loadedAfter).toBe(1);
    expect(result.farGone).toBe(false);
    expect(result.countAfter).toBe(9);
    expect(result.removed).toEqual([true, false, 8]);
  });

  test('Localization: locales, fallback and variable substitution', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const l10n = new ((window as GameplayWindow).__gp.pkg()).Localization('en');
      l10n.register_locale('zh', '中文', false);
      l10n.register_locale('en', 'English', false);
      const added = l10n.add_table(JSON.stringify({
        name: 'ui',
        entries: {
          hello: { en: 'Hello', zh: '你好' },
          lives: { en: '{n} lives', zh: '{n} 条命' },
          greet: { en: 'Hi {player}', zh: '{player} 你好' },
          only_en: { en: 'English only' },
        },
      }));
      const zh = l10n.set_locale('zh');
      const zhHello = l10n.t('ui', 'hello');
      const zhLives = l10n.t_vars('ui', 'lives', JSON.stringify({ n: 3 }));
      const zhGreet = l10n.t_vars('ui', 'greet', JSON.stringify({ player: 'Ada' }));
      const missingIsBlank = l10n.t('ui', 'only_en');
      const missingHas = l10n.has('ui', 'only_en');
      const fallback = l10n.t_fallback('ui', 'only_en');
      const unknownLocale = l10n.set_locale('fr');
      const still = l10n.locale();
      const en = l10n.set_locale('en');
      const enHello = l10n.t('ui', 'hello');
      const enLives = l10n.t_vars('ui', 'lives', JSON.stringify({ n: 3 }));
      let badVars = false;
      try { l10n.t_vars('ui', 'lives', '{not json'); } catch { badVars = true; }
      return {
        added, tables: l10n.table_count(), localeCount: l10n.locale_count(), locales: l10n.available_locales(),
        defaultLocale: l10n.default_locale(), entries: l10n.entry_count('ui'), missingTable: l10n.entry_count('nope'),
        zh, zhHello, zhLives, zhGreet, missingIsBlank, missingHas, fallback,
        unknownLocale, still, en, enHello, enLives, badVars,
      };
    });
    expect(result.added).toBe(4);
    expect(result.tables).toBe(1);
    expect(result.localeCount).toBe(2);
    expect(result.locales).toEqual(['en', 'zh']);
    expect(result.defaultLocale).toBe('en');
    expect(result.entries).toBe(4);
    expect(result.missingTable).toBe(0);
    expect(result.zh).toBe(true);
    expect(result.zhHello).toBe('你好');
    expect(result.zhLives).toBe('3 条命');
    expect(result.zhGreet).toBe('Ada 你好');
    expect(result.missingIsBlank).toBe('');
    expect(result.missingHas).toBe(true);
    expect(result.fallback).toBe('English only');
    expect(result.unknownLocale).toBe(false);
    expect(result.still).toBe('zh');
    expect(result.en).toBe(true);
    expect(result.enHello).toBe('Hello');
    expect(result.enLives).toBe('3 lives');
    expect(result.badVars).toBe(true);
  });

  test('BehaviorTree / EnemyAi / Eqs / Perception behave as they do on the host', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      const tree = new P.BehaviorTree(JSON.stringify({
        Selector: [
          { Sequence: [{ Condition: 'CanSeeTarget' }, { Action: 'MoveToTarget' }] },
          { Action: { MoveToPoint: { point: [1, 0, 2] } } },
        ],
      }));
      tree.set_bool('can_see_target', false);
      const patrolStatus = tree.tick();
      const patrolTarget = Array.from(tree.get_vec3('move_target'));
      tree.set_bool('can_see_target', true);
      tree.set_vec3('self_pos', 0, 0, 0);
      tree.set_vec3('target_pos', 5, 0, 5);
      const chaseStatus = tree.tick();
      const chaseTarget = Array.from(tree.get_vec3('move_target'));
      const chaseName = tree.status_name();
      const unset = tree.get_bool('never_set');

      const waiter = new P.BehaviorTree(JSON.stringify({
        Sequence: [{ Action: { Wait: { secs: 0.1 } } }, { Condition: { F32Gt: { key: 'hp', value: 50 } } }],
      }));
      const waits = Array.from({ length: 6 }, () => waiter.tick());
      const failed = waiter.tick();
      waiter.set_f32('hp', 80);
      const passed = waiter.tick();
      const hp = waiter.get_f32('hp');

      const setter = new P.BehaviorTree(JSON.stringify({ Action: { SetBool: { key: 'flag', value: true } } }));
      setter.tick();
      const flag = setter.get_bool('flag');

      let rejected = '';
      try { new P.BehaviorTree('{"Bogus":1}'); } catch (error) { rejected = String(error); }

      const enemy = new P.EnemyAi(100);
      enemy.set_waypoints(new Float32Array([0, 0, 0, 4, 0, 0]));
      const patrolAction = JSON.parse(enemy.update(0.016));
      const state0 = enemy.state();
      enemy.set_target(3, 0, 0, 12, true);
      enemy.update(0.016);
      const state1 = enemy.state();
      enemy.set_target(3, 0, 0, 6, true);
      const shoot = JSON.parse(enemy.update(0.016));
      enemy.set_ammo(0);
      const seek = JSON.parse(enemy.update(0.016));
      enemy.set_cover(true, 9, 0, 9);
      enemy.update(0.016);
      const state2 = enemy.state();
      enemy.set_ammo(30);
      enemy.apply_damage(80);
      const health = enemy.health();
      const healthPercent = enemy.health_percent();
      enemy.update(0.016);
      const state3 = enemy.state();
      enemy.update(0.016);
      const state4 = enemy.state();
      enemy.apply_damage(50);
      const state5 = enemy.state();
      const deadAction = JSON.parse(enemy.update(0.016));

      const cover = new P.Eqs('cover', 0, 0, 0);
      cover.add_obstacle(0, 5, 1);
      const losBlocked = [cover.los_blocked(0, 0, 10), cover.los_blocked(10, 0, 0)];
      const covered = Array.from(cover.score_point(0, 0, 6));
      const exposed = Array.from(cover.score_point(6, 0, 0));
      const engage = new P.Eqs('engage', 0, 0, 0);
      engage.add_obstacle(0, 5, 1);
      engage.set_ranges(8, 20);
      engage.set_cover_hug(1.5);
      const candidates = new Float32Array([0, 0, 6, 10, 0, 0]);
      const all = Array.from(engage.score_points(candidates));
      const best = Array.from(engage.best(candidates) || []);
      let eqsRejected = false;
      try { engage.score_points(new Float32Array([1, 2])); } catch { eqsRejected = true; }
      let modeRejected = false;
      try { new P.Eqs('unknown', 0, 0, 0); } catch { modeRejected = true; }

      const perception = new P.Perception();
      perception.configure(120, 30, 20, 1);
      perception.set_pose(0, 0, 0, 0, 0, 1);
      const visible = perception.update(new Float32Array([0, 0, 5, 0, 0, -5, 0, 0, 40]), 0.1);
      const closest = Array.from(perception.closest_visible());
      const sees = perception.has_visible_threat();
      const visibleCount = perception.visible_count();
      const after = perception.update(new Float32Array([]), 0.5);
      const memory = perception.memory_count();
      const memoryX = perception.closest_memory()[0];
      perception.update(new Float32Array([]), 0.6);
      const forgotten = perception.memory_count();
      const noMemory = perception.closest_memory();
      return {
        patrolStatus, patrolTarget, chaseStatus, chaseTarget, chaseName, unset,
        waits, failed, passed, hp, flag, rejected,
        patrolAction, state0, state1, shoot, seek, state2, health, healthPercent, state3, state4, state5, deadAction,
        obstacleCount: cover.obstacle_count(), losBlocked, covered, exposed, allLength: all.length, best, eqsRejected, modeRejected,
        visible, closest, sees, visibleCount, after, memory, memoryX, forgotten, noMemory,
      };
    });
    // 0 = Running / 1 = Success / 2 = Failure.
    expect(result.patrolStatus).toBe(1);
    expect(result.patrolTarget).toEqual([1, 0, 2]);
    expect(result.chaseStatus).toBe(1);
    expect(result.chaseTarget).toEqual([5, 0, 5]);
    expect(result.chaseName).toBe('Success');
    expect(result.unset).toBeUndefined();
    expect(result.waits).toEqual([0, 0, 0, 0, 0, 0]);
    expect(result.failed).toBe(2);
    expect(result.passed).toBe(1);
    expect(result.hp).toBe(80);
    expect(result.flag).toBe(true);
    expect(result.rejected).not.toBe('');

    expect(result.patrolAction.type).toBe('MoveTo');
    expect(result.patrolAction.speed).toBe(2);
    expect([result.state0, result.state1, result.state2, result.state3, result.state4, result.state5])
      .toEqual(['Patrol', 'Chase', 'InCover', 'Combat', 'Flee', 'Dead']);
    expect(result.shoot).toEqual({ type: 'ShootAt', target: [3, 0, 0] });
    expect(result.seek.type).toBe('SeekCover');
    expect(result.health).toBe(20);
    expect(result.healthPercent).toBeCloseTo(0.2, 6);
    expect(result.deadAction).toEqual({ type: 'Idle' });

    expect(result.obstacleCount).toBe(1);
    expect(result.losBlocked).toEqual([true, false]);
    expect(result.covered[4]).toBe(1);
    expect(result.exposed[4]).toBe(0);
    expect(result.covered[3]).toBeGreaterThan(result.exposed[3]);
    expect(result.allLength).toBe(12);
    expect(result.best[4]).toBe(0);
    expect(result.best[0]).toBe(10);
    expect(result.eqsRejected).toBe(true);
    expect(result.modeRejected).toBe(true);

    expect(result.visible).toBe(1);
    expect(result.closest.map((v: number) => +v.toFixed(4))).toEqual([0, 0, 0, 5, 5]);
    expect(result.sees).toBe(true);
    expect(result.visibleCount).toBe(1);
    expect(result.after).toBe(0);
    expect(result.memory).toBe(1);
    expect(result.memoryX).toBe(0);
    expect(result.forgotten).toBe(0);
    expect(result.noMemory).toBeUndefined();
  });

  test('Squads: members, centre, commands and formations over multiple squads', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      const squads = new P.Squads();
      const a = squads.create_squad();
      const b = squads.create_squad();
      const added = [
        squads.add_member(a, 7, 0, 0, 0, 100, 'assault'),
        squads.add_member(a, 3, 10, 0, 0, 0, 'support'),
        squads.add_member(a, 9, 1, 1, 1, 100, 'tank'),
        squads.add_member(99, 1, 0, 0, 0, 100, 'assault'),
      ];
      const counts = [squads.member_count(a), squads.alive_count(a), squads.member_count(99)];
      const center = Array.from(squads.center(a) || []);
      const emptyCenter = squads.center(b);
      const accepted = squads.issue_command(a, JSON.stringify({ Defend: { position: [0, 0, 4] } }));
      const command = squads.command(a);
      const noCommand = squads.command(b);
      const formationDefault = squads.formation(a);
      const setV = squads.set_formation(a, 'V');
      const formationV = squads.formation(a);
      const badFormation = squads.set_formation(a, 'wedge');
      const members = Array.from(squads.members(a));
      const removed = [squads.remove_member(a, 3), squads.member_count(a), squads.remove_member(99, 1)];
      return {
        a, b, added, counts, center, emptyCenter, accepted, command, noCommand,
        formationDefault, setV, formationV, badFormation, members, removed,
        squadCount: squads.squad_count(),
      };
    });
    expect([result.a, result.b]).toEqual([0, 1]);
    expect(result.added).toEqual([true, true, false, false]);
    expect(result.counts).toEqual([2, 1, 0]);
    expect(result.center).toEqual([5, 0, 0]);
    expect(result.emptyCenter).toBeUndefined();
    expect(result.accepted).toBe(true);
    expect(JSON.parse(result.command)).toEqual({ Defend: { position: [0, 0, 4] } });
    expect(result.noCommand).toBeUndefined();
    expect(result.formationDefault).toBe('spread');
    expect(result.setV).toBe(true);
    expect(result.formationV).toBe('v');
    expect(result.badFormation).toBe(false);
    // [id, x, y, z, health, role_code] sorted by id: id 3 (support=1) before id 7 (assault=0).
    expect(result.members).toEqual([3, 10, 0, 0, 0, 1, 7, 0, 0, 0, 100, 0]);
    expect(result.removed).toEqual([true, 1, false]);
    expect(result.squadCount).toBe(2);
  });

  test('TileBatch: dirty rectangles and viewport batches match the map', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      const map = new P.Tilemap(16, 16);
      map.fill_rect(0, 0, 3, 3, 1);
      map.set_tile(5, 5, 7);
      const batch = new P.TileBatch();
      const empty = batch.take_dirty();
      batch.mark(3, 4);
      const single = Array.from(batch.take_dirty() || []);
      batch.take_dirty();
      batch.mark_rect(1, 2, 5, 6);
      batch.mark(0, 0);
      const union = Array.from(batch.take_dirty() || []);
      const all = Array.from(batch.batch_all(map));
      const viewport = Array.from(batch.batch_in_rect(map, 2, 2, 5, 5));

      const world = new P.ChunkedTilemap(16, 16, 8);
      world.set_tile(1, 1, 1);
      world.set_tile(20, 20, 2);
      const first = Array.from(batch.batch_chunked_visible(world, 0, 0, 7, 7));
      const far = Array.from(batch.batch_chunked_visible(world, 0, 0, 31, 31));
      return { empty, single, union, all, viewport, first, far, tiles: map.tile_count() };
    });
    expect(result.empty).toBeUndefined();
    // [min_x, min_y, w, h] — a single marked cell is 1×1.
    expect(result.single).toEqual([3, 4, 1, 1]);
    expect(result.union).toEqual([0, 0, 6, 7]);
    expect(result.all).toHaveLength(result.tiles * 3);
    expect(result.all).toContain(7);
    expect(result.viewport).toEqual([2, 2, 1, 3, 2, 1, 2, 3, 1, 3, 3, 1, 5, 5, 7]);
    expect(result.first).toEqual([1, 1, 1]);
    expect(result.far).toEqual([1, 1, 1, 20, 20, 2]);
  });

  test('Bvh: SAH tree answers ray casts, AABB queries and overlap pairs', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      // Three unit boxes along +x at x = 0, 2, 4 (ids 10, 11, 12).
      const ids = new Uint32Array([10, 11, 12]);
      const mins = new Float32Array([0, 0, 0, 2, 0, 0, 4, 0, 0]);
      const maxs = new Float32Array([1, 1, 1, 3, 1, 1, 5, 1, 1]);
      const bvh = new P.Bvh(ids, mins, maxs);
      const hit = Array.from(bvh.ray_cast(-2, 0.5, 0.5, 1, 0, 0, 100) || []);
      const tooShort = bvh.ray_cast(-2, 0.5, 0.5, 1, 0, 0, 1);
      const miss = bvh.ray_cast(-2, 5, 5, 1, 0, 0, 100);
      const overlap = Array.from(bvh.query_overlap_aabb(2.5, -1, -1, 4.5, 2, 2)).sort((a, b) => a - b);
      const none = Array.from(bvh.query_overlap_aabb(10, 10, 10, 11, 11, 11));
      const pairs = Array.from(bvh.overlap_pairs());
      const bounds = Array.from(bvh.bounds() || []);

      // Overlapping boxes produce a candidate pair.
      const touching = new P.Bvh(new Uint32Array([1, 2]), new Float32Array([0, 0, 0, 0.5, 0.5, 0]), new Float32Array([1, 1, 1, 1.5, 1.5, 1]));
      const touchingPairs = Array.from(touching.overlap_pairs());

      const empty = new P.Bvh(new Uint32Array([]), new Float32Array([]), new Float32Array([]));
      const emptyState = [empty.item_count(), empty.ray_cast(0, 0, 0, 1, 0, 0, 10), empty.bounds()];

      let rejected = false;
      try { new P.Bvh(new Uint32Array([1, 2]), new Float32Array([0, 0, 0]), new Float32Array([1, 1, 1, 2, 2, 2])); } catch { rejected = true; }
      return {
        counts: [bvh.item_count(), bvh.node_count() > 0], hit, tooShort, miss, overlap, none, pairs, bounds, touchingPairs,
        emptyState, rejected,
      };
    });
    expect(result.counts).toEqual([3, true]);
    expect(result.hit[0]).toBe(10);
    expect(result.hit[1]).toBeCloseTo(2, 5);
    expect(result.tooShort).toBeUndefined();
    expect(result.miss).toBeUndefined();
    expect(result.overlap).toEqual([11, 12]);
    expect(result.none).toEqual([]);
    expect(result.pairs).toEqual([]);
    expect(result.bounds).toEqual([0, 0, 0, 5, 1, 1]);
    expect(result.touchingPairs).toEqual([1, 2]);
    expect(result.emptyState).toEqual([0, undefined, undefined]);
    expect(result.rejected).toBe(true);
  });

  test('TiledNav: a large world bakes per tile and paths across tile seams', async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
      const P = (window as GameplayWindow).__gp.pkg();
      // 96 m × 32 m ground strip in 2 m steps; world tiles are 32 m.
      const length = 96, depth = 32, step = 2;
      const vertices: number[] = [];
      const indices: number[] = [];
      for (let iz = 0; iz < depth / step; iz++) {
        for (let ix = 0; ix < length / step; ix++) {
          const x0 = -length / 2 + ix * step;
          const z0 = -depth / 2 + iz * step;
          const x1 = x0 + step;
          const z1 = z0 + step;
          const base = vertices.length / 3;
          vertices.push(x0, 0, z0, x1, 0, z0, x1, 0, z1, x0, 0, z1);
          indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
        }
      }
      const tiled = new P.TiledNav(
        new Float32Array(vertices),
        new Uint32Array(indices),
        new Uint8Array([]),
        '{"cell_size":0.5}',
        32,
      );
      const stats = Array.from(tiled.stats());
      const path = Array.from(tiled.find_path(-45, 0, 0, 45, 0, 0));
      const pathState = [tiled.path_length(), tiled.path_partial()];
      const projected = Array.from(tiled.project_point(40, 0, 0) || []);
      const tiles = [tiled.tile_index_at(-45, 0), tiled.tile_index_at(45, 0)];
      const pairs = Array.from(tiled.portal_pairs());
      const portal = Array.from(tiled.portal_points(1, 0));

      const empty = new P.TiledNav(new Float32Array([]), new Uint32Array([]), new Uint8Array([]), '', 16);
      const emptyState = [empty.stats()[0], Array.from(empty.find_path(0, 0, 0, 1, 0, 1)), empty.path_partial(), empty.project_point(0, 0, 0), empty.tile_index_at(0, 0)];
      return {
        size: [tiled.tiles_x(), tiled.tiles_z()], tileSize: tiled.tile_size(), origin: Array.from(tiled.origin()),
        stats, path, pathState, projected, tiles, pairs, portal, emptyState,
      };
    });
    expect(result.size).toEqual([4, 2]);
    expect(result.tileSize).toBe(32);
    expect(result.origin).toEqual([-64, -32]);
    expect(result.stats).toHaveLength(6);
    expect(result.stats[0]).toBe(8);
    expect(result.stats[1]).toBeGreaterThanOrEqual(4);
    expect(result.stats[2]).toBe(0);
    expect(result.stats[4]).toBeGreaterThan(0);
    expect(result.stats[5]).toBeGreaterThanOrEqual(4);
    expect(result.path.length).toBeGreaterThanOrEqual(6);
    expect(result.pathState[1]).toBe(false);
    expect(result.pathState[0]).toBeGreaterThan(88);
    expect(result.path[0]).toBeCloseTo(-45, 1);
    expect(result.path[result.path.length - 3]).toBeCloseTo(45, 1);
    // Row-major tile index = tz * tiles_x + tx; the strip sits at tz = 1.
    expect(result.projected[0]).toBe(7);
    expect(result.tiles).toEqual([4, 7]);
    expect(result.pairs.length % 2).toBe(0);
    expect(result.pairs.length).toBeGreaterThanOrEqual(8);
    expect(result.portal.length).toBeGreaterThan(0);
    expect(result.portal.length % 3).toBe(0);
    expect(result.emptyState).toEqual([0, [], true, undefined, undefined]);
  });

  test('Physics2d: falls, rests on static ground, joints hold, triggers report enter/stay/exit', async ({ page }) => {
    await open(page);
    const result = await page.evaluate((STEP: number) => {
      const P = (window as GameplayWindow).__gp.pkg();
      const world = new P.Physics2d();
      world.set_gravity(0, -9.8);
      const added = [world.add_body(1, 2, 0, -0.5), world.add_box(1, 20, 1)];
      const ball = 2;
      const ballAdded = [world.add_body(ball, 0, 0, 5), world.add_circle(ball, 0.5)];
      const start = Array.from(world.position(ball));
      const firstStep = world.step(STEP);
      const afterOne = Array.from(world.position(ball));
      for (let i = 0; i < 600; i++) world.step(STEP);
      const rest = Array.from(world.position(ball));
      const restVelocity = Array.from(world.velocity(ball));
      const contacts = world.contacts().length;
      const positions = Array.from(world.positions());
      const counts = [world.body_count(), world.collider_count()];
      // Zero gravity scale suspends a body.
      world.set_mass(ball, 1, 0);
      world.set_position(ball, 0, 5);
      for (let i = 0; i < 120; i++) world.step(STEP);
      const suspended = Array.from(world.position(ball));

      // Trigger: static box at the origin, a second static box moves in from 5 m away.
      const triggers = new P.Physics2d();
      triggers.add_body(1, 2, 0, 0);
      triggers.add_box(1, 2, 2);
      triggers.set_trigger(1, true);
      triggers.add_body(2, 2, 5, 0);
      triggers.add_box(2, 2, 2);
      triggers.step(STEP);
      const far = Array.from(triggers.trigger_events());
      triggers.set_position(2, 0, 0);
      triggers.step(STEP);
      const enter = Array.from(triggers.trigger_events());
      triggers.step(STEP);
      const stay = Array.from(triggers.trigger_events());
      triggers.set_position(2, 9, 0);
      triggers.step(STEP);
      const exit = Array.from(triggers.trigger_events());

      // A distance joint keeps a dynamic body tied to a static anchor instead of free-falling.
      const joints = new P.Physics2d();
      joints.set_gravity(0, -9.8);
      joints.add_body(1, 2, 0, 6);
      joints.add_body(2, 0, 1, 6);
      const jointAdded = joints.add_joint(0, 1, 2, 1, 1);
      for (let i = 0; i < 120; i++) joints.step(STEP);
      const anchor = Array.from(joints.position(1));
      const bob = Array.from(joints.position(2));
      const jointDistance = Math.hypot(anchor[0] - bob[0], anchor[1] - bob[1]);
      joints.remove_joints_of(2);
      for (let i = 0; i < 120; i++) joints.step(STEP);
      const freeDistance = Math.hypot(anchor[0] - joints.position(2)[0], anchor[1] - joints.position(2)[1]);

      // Invalid ids / codes are rejected without throwing.
      const rejected = [
        world.add_body(7, 9, 0, 0), world.add_body(7, 0, 0, 0), world.add_body(7, 2, 1, 1),
        world.add_box(8, 1, 1), world.add_circle(8, 1), world.set_material(8, 0, 0), world.set_trigger(8, true),
        world.set_mass(8, 1, 1), world.set_velocity(8, 1, 0), world.position(8), world.velocity(8),
        world.set_position(8, 0, 0), world.remove_body(7), world.remove_body(7), world.body_count(),
      ];
      let jointRejected = false;
      try { world.add_joint(5, 1, 2, 1, 1); } catch { jointRejected = true; }
      const jointMissing = world.add_joint(0, 1, 99, 1, 1);
      return {
        added, ballAdded, start, firstStep, afterOne, rest, restVelocity, contacts, positions, counts, suspended,
        far, enter, stay, exit, jointAdded, jointDistance, freeDistance, bobY: bob[1],
        rejected, jointRejected, jointMissing,
      };
    }, STEP);
    expect(result.added).toEqual([true, true]);
    expect(result.ballAdded).toEqual([true, true]);
    expect(result.start).toEqual([0, 5]);
    expect(result.firstStep).toBe(2);
    expect(result.afterOne[1]).toBeLessThan(5);
    expect(result.afterOne[0]).toBe(0);
    // Floor top is y = 0, radius 0.5 → rests at 0.5 (the same number as the host test).
    expect(Math.abs(result.rest[1] - 0.5)).toBeLessThan(0.01);
    expect(result.rest[0]).toBe(0);
    expect(Math.abs(result.restVelocity[1])).toBeLessThan(0.05);
    expect(result.contacts).toBe(8);
    expect(result.positions).toHaveLength(6);
    expect(result.positions[0]).toBe(1);
    expect(result.positions[3]).toBe(2);
    expect(result.counts).toEqual([2, 2]);
    expect(result.suspended).toEqual([0, 5]);

    expect(result.far).toEqual([]);
    expect(result.enter).toEqual([1, 2, 0]);
    expect(result.stay).toEqual([1, 2, 1]);
    expect(result.exit).toEqual([1, 2, 2]);

    // Tied: within reach of the anchor after 2 s (free fall would be ~19 m away).
    expect(result.jointAdded).toBe(true);
    expect(result.jointDistance).toBeGreaterThan(0.3);
    expect(result.jointDistance).toBeLessThan(2);
    expect(result.bobY).toBeLessThan(6);
    expect(result.freeDistance).toBeGreaterThan(5);

    expect(result.rejected).toEqual([false, true, false, false, false, false, false, false, false, undefined, undefined, false, true, false, 2]);
    expect(result.jointRejected).toBe(true);
    expect(result.jointMissing).toBe(false);
  });

  test('NavMesh + Crowd: a triangle mesh bakes into a walkable navmesh and agents walk it', async ({ page }) => {
    await open(page);
    const result = await page.evaluate((STEP: number) => {
      const P = (window as GameplayWindow).__gp.pkg();
      // 20 m × 20 m ground split into 8×8 quads (128 triangles), as in the host test.
      const vertices: number[] = [];
      const indices: number[] = [];
      for (let j = 0; j < 8; j++) {
        for (let i = 0; i < 8; i++) {
          const x0 = -10 + (20 * i) / 8, x1 = -10 + (20 * (i + 1)) / 8;
          const z0 = -10 + (20 * j) / 8, z1 = -10 + (20 * (j + 1)) / 8;
          const base = vertices.length / 3;
          vertices.push(x0, 0, z0, x1, 0, z0, x1, 0, z1, x0, 0, z1);
          indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
        }
      }
      const v = new Float32Array(vertices);
      const idx = new Uint32Array(indices);
      const mesh = new P.NavMesh(v, idx, new Uint8Array([]), '{"cell_size":0.25}');
      const counts = [mesh.polygon_count(), mesh.vertex_count()];
      const walkable = [mesh.is_walkable(0, 0, 0, 1), mesh.is_walkable(0, 50, 0, 1)];
      const path = Array.from(mesh.find_path(-8, 0, -8, 8, 0, 8)) as number[];
      const points: [number, number, number][] = [];
      for (let i = 0; i + 2 < path.length; i += 3) points.push([path[i], path[i + 1], path[i + 2]]);
      const length = mesh.path_length();
      const partial = mesh.path_partial();
      const ray = Array.from(mesh.raycast(-8, 0, -8, 8, 0, 8));
      const nearest = Array.from(mesh.find_nearest(0, 0, 0) || []);
      // Marking every triangle as blocked yields an empty navmesh.
      const blocked = new P.NavMesh(v, idx, new Uint8Array(128).fill(1), '');
      const blockedResult = [
        blocked.polygon_count(),
        Array.from(blocked.find_path(0, 0, 0, 1, 0, 0)),
        blocked.path_partial(),
        blocked.find_nearest(0, 0, 0),
        blocked.is_walkable(0, 0, 0, 5),
        Array.from(blocked.raycast(0, 0, 0, 1, 0, 0)),
      ];
      const rejected = (areas: Uint8Array, config: string) => {
        try { new P.NavMesh(v, idx, areas, config); return ''; } catch (error) { return String(error); }
      };
      const rejections = [
        rejected(new Uint8Array([]), '{"cell_size":0}'),
        rejected(new Uint8Array([]), '{not json'),
        rejected(new Uint8Array([]), '{"cell_siez":1}'),
        rejected(new Uint8Array([]), '{"cell_size":0.25,"agent_radius":0.5,"region_min_size":4}').length,
      ];
      let badIndices = false;
      try { new P.NavMesh(v, new Uint32Array([0, 1]), new Uint8Array([]), ''); } catch { badIndices = true; }

      const crowd = new P.Crowd();
      const ids = [crowd.add_agent(-8, 0, -8, 3.5, 0.5), crowd.add_agent(-8, 0, 8, 3.5, 0.5)];
      const idle = Array.from(crowd.states());
      const targets = [crowd.set_target(0, 8, 0, 8), crowd.set_target(1, 8, 0, -8), crowd.set_target(7, 0, 0, 0)];
      const moving = Array.from(crowd.states());
      const start = Array.from(crowd.positions()) as number[];
      for (let i = 0; i < 300; i++) crowd.update(mesh, STEP);
      const end = Array.from(crowd.positions()) as number[];
      const moved = (i: number) => Math.hypot(end[i * 3] - start[i * 3], end[i * 3 + 2] - start[i * 3 + 2]);
      return {
        counts, walkable, points, length, partial, ray, nearest, blockedResult, rejections, badIndices,
        ids, idle, targets, moving, end, moved: [moved(0), moved(1)],
        removed: [crowd.remove_agent(0), crowd.agent_count()],
      };
    }, STEP);
    expect(result.counts[0]).toBeGreaterThan(0);
    expect(result.counts[1]).toBeGreaterThan(0);
    expect(result.walkable).toEqual([true, false]);
    expect(result.points.length).toBeGreaterThanOrEqual(2);
    expect(result.partial).toBe(false);
    const first = result.points[0];
    const last = result.points[result.points.length - 1];
    expect(Math.abs(first[0] + 8)).toBeLessThan(0.3);
    expect(Math.abs(first[2] + 8)).toBeLessThan(0.3);
    expect(Math.abs(last[0] - 8)).toBeLessThan(0.3);
    expect(Math.abs(last[2] - 8)).toBeLessThan(0.3);
    // The straight line is 16√2 ≈ 22.63: a path can never be shorter than it.
    expect(result.length).toBeGreaterThanOrEqual(22.6);
    expect(result.ray).toEqual([-1, 1, 0, 0, 0]);
    expect(result.nearest).toHaveLength(4);
    expect(Math.abs(result.nearest[1])).toBeLessThan(0.5);
    expect(Math.abs(result.nearest[3])).toBeLessThan(0.5);
    expect(result.blockedResult).toEqual([0, [], false, undefined, false, [-1, 0, 0, 0, 0]]);
    expect(result.rejections[0]).not.toBe('');
    expect(result.rejections[1]).not.toBe('');
    expect(result.rejections[2]).not.toBe('');
    expect(result.rejections[3]).toBe(0);
    expect(result.badIndices).toBe(true);

    expect(result.ids).toEqual([0, 1]);
    expect(result.idle).toEqual([0, 0]);
    expect(result.targets).toEqual([true, true, false]);
    expect(result.moving).toEqual([1, 1]);
    // 5 s × 3.5 m/s = 17.5 m of travel: each agent covers at least half the diagonal.
    expect(result.moved[0]).toBeGreaterThan(8);
    expect(result.moved[1]).toBeGreaterThan(8);
    expect(Math.abs(result.end[1])).toBeLessThan(1);
    expect(Math.abs(result.end[4])).toBeLessThan(1);
    expect(result.removed).toEqual([true, 1]);
  });

  test('the demo simulation runs on wasm: flow-field crowd, behavior-tree hero, physics, tiles', async ({ page }) => {
    const errors = await open(page);
    const start = await page.evaluate(() => (window as GameplayWindow).__gameplay!.summary());
    expect(start.agents.arrived).toBe(0);
    expect(start.agents.total).toBe(48);
    expect(start.hero.see).toBe(false);

    // 15 s of fixed ticks without any input: the crowd reaches the goal, the bodies settle.
    const settled = await page.evaluate(() => (window as GameplayWindow).__gameplay!.step(900));
    expect(settled.agents.moved).toBe(settled.agents.total);
    expect(settled.agents.inWall, JSON.stringify(settled.agents)).toBe(0);
    expect(settled.agents.arrived, JSON.stringify(settled.agents)).toBe(settled.agents.total);
    expect(settled.physics.bodies).toBe(18);
    expect(settled.physics.colliders).toBe(18);
    expect(settled.physics.maxSpeed, 'bodies should be at rest').toBeLessThan(0.05);
    expect(settled.physics.minY, 'no body may fall through the floor').toBeGreaterThan(0);
    expect(settled.physics.phases).toEqual(expect.arrayContaining([0, 1]));
    expect(settled.tiles.blobChecked).toBe(settled.grid.wallCells);
    expect(settled.tiles.blobMismatch).toBe(0);
    expect(settled.tiles.paintedIsolated).toBe(settled.tiles.isolated);
    expect(settled.chunked.loaded).toBe(settled.chunked.expected);
    expect(settled.chunked.visible).toBe(settled.chunked.tilesInFirstChunkArea);
    expect(settled.crowd.polygons).toBeGreaterThan(0);
    expect(settled.crowd.pathPartial).toBe(false);
    expect(settled.crowd.pathPoints).toBeGreaterThanOrEqual(2);
    expect(settled.crowd.moved).toBe(settled.crowd.total);
    expect(settled.i18n.arrived).toBe('48 / 48 已到达');

    // Without sight the selector falls through to MoveToPoint: the hero ends up at the patrol point.
    expect(settled.hero.status).toBe('Success');
    expect(settled.hero.see).toBe(false);
    expect(settled.hero.moveTarget).toEqual([settled.grid.patrol[0], settled.grid.patrol[1]]);
    expect(settled.hero.smoothedCells).toBeLessThanOrEqual(settled.hero.pathCells);
    expect(settled.hero.distanceToPatrol, 'hero should have reached the patrol point').toBeLessThan(0.5);

    // Sight flips the selector: the hero now walks an A* path to the seen target.
    const chased = await page.evaluate(() => {
      const gameplay = (window as GameplayWindow).__gameplay!;
      gameplay.target(2.5, 2.5);
      gameplay.see(true);
      return gameplay.step(1);
    });
    expect(chased.hero.see).toBe(true);
    expect(chased.hero.moveTarget).toEqual([2.5, 2.5]);
    expect(chased.hero.pathCells).toBeGreaterThan(1);
    const arrived = await page.evaluate(() => (window as GameplayWindow).__gameplay!.step(900));
    expect(arrived.hero.see).toBe(true);
    expect(Math.hypot(arrived.hero.x - 2.5, arrived.hero.y - 2.5), 'hero should have reached the seen target').toBeLessThan(0.5);

    // A new flow goal pulls the whole crowd across the map again.
    const regoaled = await page.evaluate(() => {
      const gameplay = (window as GameplayWindow).__gameplay!;
      const [px, py] = gameplay.summary().grid.patrol;
      return { ok: gameplay.setGoal(px, py), after: gameplay.step(2400) };
    });
    expect(regoaled.ok).toBe(true);
    expect(regoaled.after.agents.arrived, JSON.stringify(regoaled.after.agents)).toBe(regoaled.after.agents.total);
    expect(regoaled.after.agents.inWall).toBe(0);
    expect(regoaled.after.grid.goal).toEqual(regoaled.after.grid.patrol);
    // Goals out of bounds or inside walls are refused.
    const refused = await page.evaluate(() => {
      const gameplay = (window as GameplayWindow).__gameplay!;
      return [gameplay.setGoal(-1, -1), gameplay.setGoal(0, 0)];
    });
    expect(refused).toEqual([false, false]);

    // Re-running the same seed reproduces the same world and the same outcome.
    const replay = await page.evaluate(() => {
      const gameplay = (window as GameplayWindow).__gameplay!;
      gameplay.reset();
      return gameplay.step(900);
    });
    expect(replay.grid).toEqual(settled.grid);
    expect(replay.agents).toEqual(settled.agents);
    expect(replay.hero).toEqual(settled.hero);
    expect(replay.physics).toEqual(settled.physics);

    // The language toggle goes through the Localization table.
    await page.keyboard.press('l');
    const toggled = await page.evaluate(() => (window as GameplayWindow).__gameplay!.summary());
    expect(toggled.i18n.locale).toBe('en');
    expect(toggled.i18n.arrived).toBe('48 / 48 arrived');

    expect(errors).toEqual([]);
  });
});
