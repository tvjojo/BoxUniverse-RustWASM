// Ported from BoxUniverse (Apache-2.0, same authors), 2026-12-13; copied verbatim, crate paths rewritten.
use glam::Vec2;
use boxengine_tilemap::*;

#[test]
fn tilemap_set_get_remove() {
    let mut tm = Tilemap::new(Vec2::new(16.0, 16.0));
    let pos = CellPos::new(3, 4);
    tm.set_tile(pos, Tile::new(42));
    assert!(tm.has_tile(pos));
    assert_eq!(tm.get_tile(pos).unwrap().tile_id, 42);
    let removed = tm.remove_tile(pos);
    assert!(removed.is_some());
    assert!(!tm.has_tile(pos));
}

#[test]
fn tilemap_fill_and_clear_rect() {
    let mut tm = Tilemap::new(Vec2::new(32.0, 32.0));
    tm.fill_rect(CellPos::new(0, 0), CellPos::new(4, 4), Tile::new(1));
    assert_eq!(tm.tile_count(), 25);
    tm.clear_rect(CellPos::new(0, 0), CellPos::new(2, 2));
    assert_eq!(tm.tile_count(), 25 - 9);
}

#[test]
fn tilemap_bounding_box() {
    let mut tm = Tilemap::new(Vec2::new(1.0, 1.0));
    assert!(tm.get_bounding_box().is_none());
    tm.set_tile(CellPos::new(-5, 3), Tile::new(1));
    tm.set_tile(CellPos::new(10, -2), Tile::new(2));
    let (min, max) = tm.get_bounding_box().unwrap();
    assert_eq!(min, CellPos::new(-5, -2));
    assert_eq!(max, CellPos::new(10, 3));
}

#[test]
fn tilemap_world_cell_conversion() {
    let tm = Tilemap::new(Vec2::new(64.0, 64.0));
    let world = tm.cell_to_world(CellPos::new(2, 3));
    assert_eq!(world, Vec2::new(128.0, 192.0));
    let cell = tm.world_to_cell(Vec2::new(130.0, 195.0));
    assert_eq!(cell, CellPos::new(2, 3));
}

#[test]
fn tilemap_get_tiles_in_range() {
    let mut tm = Tilemap::new(Vec2::new(1.0, 1.0));
    for x in 0..10 {
        for y in 0..10 {
            tm.set_tile(CellPos::new(x, y), Tile::new((x * 10 + y) as u32));
        }
    }
    let nearby = tm.get_tiles_in_range(CellPos::new(5, 5), 2);
    assert_eq!(nearby.len(), 25);
}

#[test]
fn cell_pos_neighbors() {
    let pos = CellPos::new(0, 0);
    let n = pos.neighbors();
    assert_eq!(n.len(), 4);
    assert!(n.contains(&CellPos::new(-1, 0)));
    assert!(n.contains(&CellPos::new(1, 0)));
}

#[test]
fn cell_pos_diagonal_neighbors() {
    let pos = CellPos::new(5, 5);
    let n = pos.neighbors_with_diagonals();
    assert_eq!(n.len(), 8);
}

#[test]
fn tile_builder_chain() {
    let tile = Tile::new(7)
        .with_color(1.0, 0.0, 0.0, 1.0)
        .with_flip_x(true)
        .with_flip_y(true)
        .with_collider(TileColliderType::Grid);
    assert_eq!(tile.tile_id, 7);
    assert_eq!(tile.color, [1.0, 0.0, 0.0, 1.0]);
    assert!(tile.flags.flip_x);
    assert!(tile.flags.flip_y);
    assert_eq!(tile.collider_type, TileColliderType::Grid);
}

#[test]
fn tile_palette_lookup() {
    let mut palette = TilePalette::new("terrain", Vec2::new(32.0, 32.0));
    palette.add_tile(TileBase::new("grass", 1));
    palette.add_tile(TileBase::new("stone", 2));
    palette.add_tile(TileBase::new("water", 3));
    assert!(palette.get_tile(1).is_some());
    assert!(palette.get_tile(3).is_some());
    assert!(palette.get_tile(99).is_none());
}

#[test]
fn rule_tile_resolution() {
    let mut rule_tile = RuleTile::new("auto_grass", 1);
    rule_tile.add_rule(
        Rule::new(2)
            .with_neighbor(0, 1, RuleTileCondition::Filled)
            .with_neighbor(0, -1, RuleTileCondition::Empty),
    );
    let mut tm = Tilemap::new(Vec2::new(32.0, 32.0));
    tm.set_tile(CellPos::new(0, 0), Tile::new(1));
    tm.set_tile(CellPos::new(0, 1), Tile::new(1));
    let result = rule_tile.resolve(CellPos::new(0, 0), &tm);
    assert_eq!(result, 2);
}

#[test]
fn tilemap_builder_with_rules() {
    let rule_tile = RuleTile::new("water", 10);
    let tm = TilemapBuilder::new(Vec2::new(16.0, 16.0))
        .add_rule_tile(rule_tile)
        .build();
    assert!(tm.get_rule_tile("water").is_some());
    assert!(tm.get_rule_tile("fire").is_none());
}
