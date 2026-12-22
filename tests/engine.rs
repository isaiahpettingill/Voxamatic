use voxamatic::{display::*, model::*, physics::World, script::Game};
fn block(n: i32, join: Join) -> Scene {
    let mut a = Asset::new("Block", n, true);
    for x in 0..n {
        for y in 0..n {
            for z in 0..n {
                a.paint.push(([x, y, z], PALETTE[5]));
            }
        }
    }
    Scene {
        assets: vec![a],
        objects: vec![Placement {
            transform: Default::default(),
            asset: 0,
            at: [0; 3],
            dynamic: false,
            join,
        }],
        camera: [0; 3],
        meta: Default::default(),
    }
}
#[test]
fn all_join_modes_conserve_volume() {
    for (join, count) in [
        (Join::Solid, 0),
        (Join::Chunk, 8),
        (Join::Slice, 8),
        (Join::Voxel, 512),
    ] {
        let mut w = World::new(&block(8, join)).unwrap();
        assert_eq!(w.strike(1, [2; 3], 20), count);
        assert_eq!(
            w.entities.values().map(|e| e.cells.len()).sum::<usize>(),
            512
        );
        assert_eq!(w.entities.contains_key(&1), count == 0);
        if join == Join::Slice {
            assert!(w.entities.values().all(|e| e
                .cells
                .keys()
                .all(|p| p[1] == e.cells.keys().next().unwrap()[1])))
        }
    }
}
#[test]
fn local_damage_respects_budget_and_remainder() {
    let mut w = World::new(&block(16, Join::Voxel)).unwrap();
    assert_eq!(w.strike(1, [0; 3], 32), 0);
    assert_eq!(w.entities[&1].cells.len(), 4096);
    assert_eq!(w.strike(1, [0; 3], 0), 1);
    assert_eq!(w.entities[&1].cells.len(), 4095);
    w.step();
}
#[test]
fn placement_is_independent_of_display() {
    let mut scene = block(8, Join::Solid);
    scene.objects[0].at = [-2000, 0, 3000];
    scene.objects.push(Placement {
        transform: Default::default(),
        asset: 0,
        at: [-2000, 16, 3000],
        dynamic: true,
        join: Join::Solid,
    });
    let mut w = World::new(&scene).unwrap();
    for _ in 0..90 {
        w.step();
    }
    assert!(w.contact(1, 2));
    assert!((w.position(&w.entities[&2])[1] - 8.).abs() < 0.1);
    let mut f = Frame::new(View::default());
    let e = &w.entities[&2];
    f.draw(&e.cells, w.position(e), 2, false);
    assert!(!f.ids.contains(&2));
    let mut f = Frame::new(View {
        center: w.position(e),
        ..Default::default()
    });
    f.draw(&e.cells, w.position(e), 2, false);
    assert!(f.ids.contains(&2));
}
#[test]
fn links_are_live_and_acyclic() {
    let mut s = Scene::sample();
    s.assets[1].brush([2, 3, 4], Some([1, 2, 3]));
    assert_eq!(s.compile().unwrap()[3][&[2, 11, 4]], [1, 2, 3]);
    let path = std::env::temp_dir().join(format!("vox-{}.json", std::process::id()));
    s.save(&path).unwrap();
    assert_eq!(Scene::load(&path).unwrap(), s);
    std::fs::remove_file(path).unwrap();
    s.assets[3].parts[0].at = [9, 0, 0];
    assert!(s.compile().is_err());
    s.assets[3].parts[0] = Part {
        transform: Default::default(),
        asset: 3,
        at: [0; 3],
    };
    assert!(s.compile().is_err());
}
#[test]
fn wasm_budget_and_exports() {
    let s = block(8, Join::Solid);
    let module = |source: &str| Game::new(&s, &wat::parse_str(source).unwrap());
    assert!(module("(module)").is_err());
    assert!(module("(module (memory 300) (func (export \"update\")))").is_err());
    let mut g = module("(module (func (export \"update\") (loop br 0)))").unwrap();
    assert!(g.step(0, 0).is_err());
}
#[test]
fn c_demo_walk_break_jump_and_spawn() {
    let mut g = Game::new(&Scene::sample(), include_bytes!("../examples/pier.wasm")).unwrap();
    for _ in 0..24 {
        g.step(8, 0).unwrap();
    }
    let w = g.world();
    let x = w.position(&w.entities[&1])[0];
    assert!(x > 1., "x={x}");
    g.step(64, 0).unwrap();
    assert_eq!(g.world().entities.len(), 60);
    g.step(512, 0).unwrap();
    assert!(g.world().velocity(1).unwrap()[1] > 20.);
    g.step(128, 0).unwrap();
    assert_eq!(g.world().entities.len(), 61);
}
#[test]
fn screen_plane_round_trip() {
    let v = View::default();
    let p = v.project([14., -4., 37.]);
    let q = v.plane(p[0], p[1], -4.);
    assert!((q[0] - 14.).abs() < 0.001 && (q[2] - 37.).abs() < 0.001);
}
#[test]
fn validate_shader() {
    let module = naga::front::wgsl::parse_str(include_str!("../src/voxel.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}
#[test]
fn cartridge_round_trip() {
    use voxamatic::cartridge::*;
    let mut scene = Scene::sample();
    scene.meta = Metadata {
        title: "Test cart".into(),
        author: "Maker".into(),
        license: "MIT".into(),
    };
    let cover = preview(&scene).unwrap();
    let code = include_bytes!("../examples/pier.wasm");
    let bytes = Cartridge::pack(&scene, code, &cover).unwrap();
    let game = Cartridge::read(&bytes).unwrap();
    assert_eq!(scene, game.scene);
    assert_eq!(game.wasm, code);
    assert_eq!(game.cover, cover);
    assert!(Cartridge::read(&bytes[..bytes.len() / 2]).is_err());
    assert!(Cartridge::pack(&scene, code, b"invalid").is_err());
}
#[test]
fn smooth_and_snap() {
    let mut scene = block(8, Join::Solid);
    scene.objects[0].dynamic = true;
    let mut w = World::new(&scene).unwrap();
    w.motion(1, [24., 0., 0.], false);
    w.step();
    let e = &w.entities[&1];
    assert!((w.visible_position(e, 0.5, false)[0] - 0.2).abs() < 0.001);
    assert_eq!(w.visible_position(e, 0.5, true)[0], 0.);
}

#[test]
fn repeated_smash_near_debris() {
    let mut g = Game::new(&Scene::sample(), include_bytes!("../examples/pier.wasm")).unwrap();
    for _ in 0..24 {
        g.step(8, 0).unwrap();
    }
    g.step(64, 0).unwrap();
    assert_eq!(g.world().entities.len(), 60);
    g.step(0, 0).unwrap();
    g.step(64, 0).unwrap();
}

#[test]
fn old_scripts_can_strike_solid_fragments_without_spending_fracture_budget() {
    let scene = block(8, Join::Voxel);
    let code = wat::parse_str(
        r#"(module
(import "env" "vox" (func $vox (param i32 i32 i32 i32 i32 i32) (result i32)))
(func (export "update") (local $id i32)
(drop (call $vox (i32.const 8)(i32.const 1)(i32.const 3)(i32.const 3)(i32.const 3)(i32.const 16)))
(local.set $id (i32.const 2))
(loop $repeat
(drop (call $vox (i32.const 8)(local.get $id)(i32.const 3)(i32.const 3)(i32.const 3)(i32.const 16)))
(local.set $id (i32.add (local.get $id)(i32.const 1)))
(br_if $repeat (i32.le_s (local.get $id)(i32.const 513))))
))"#,
    )
    .unwrap();
    let mut g = Game::new(&scene, &code).unwrap();
    g.step(0, 0).unwrap();
    assert_eq!(g.world().entities.len(), 512);
}

fn scheduled(wat_body: &str) -> Game {
    let code=wat::parse_str(format!(r#"(module
    (import "env" "vox" (func $v (param i32 i32 i32 i32 i32 i32) (result i32)))
    (func $call (param i32 i32) (result i32)
       (call $v (local.get 0) (local.get 1) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)))
    {wat_body})"#)).unwrap();
    Game::new(&block(8, Join::Solid), &code).unwrap()
}
#[test]
fn large_host_call_burst_has_no_weighted_quota() {
    let mut g = scheduled(
        r#"(func (export "update") (local $n i32)
      (loop $more
        (drop (call $call (i32.const 2) (i32.const 0)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $more (i32.lt_s (local.get $n) (i32.const 10000))))
      (drop (call $call (i32.const 9) (local.get $n))))"#,
    );
    g.step(0, 0).unwrap();
    assert_eq!(g.world().camera[0], 10000.);
}
#[test]
fn suspension_preserves_result_and_does_not_replay_spawn() {
    let mut g = scheduled(
        r#"(func (export "update")
     (drop (call $call (i32.const 9) (call $call (i32.const 6)(i32.const 0)))))"#,
    );
    let slice = Some(std::time::Duration::ZERO);
    g.frame(0, 0, 1., slice).unwrap();
    assert_eq!(g.world().entities.len(), 2);
    assert_eq!(g.world().tick, 0);
    g.frame(0, 0, 0., slice).unwrap();
    assert_eq!(g.world().camera[0], 2.);
    g.frame(0, 0, 0., None).unwrap();
    assert_eq!((g.world().entities.len(), g.world().tick), (2, 1));
}
#[test]
fn input_and_priority_batches_precede_physics() {
    let mut g = scheduled(
        r#"
    (func (export "input")
       (drop (call $call (i32.const 9) (call $call (i32.const 1)(i32.const 0)))))
    (func (export "update")
       (drop (call $call (i32.const 777)(i32.const 4)))
       (drop (call $call (i32.const 521)(i32.const 3)))
       (drop (call $call (i32.const 265)(i32.const 1)))
       (drop (call $call (i32.const 265)(i32.const 2))))"#,
    );
    g.frame(64, 64, 0., None).unwrap();
    assert_eq!(g.world().camera[0], 64.);
    assert_eq!(g.world().tick, 0);
    let slice = Some(std::time::Duration::ZERO);
    g.frame(64, 0, 1., slice).unwrap();
    for _ in 0..4 {
        g.frame(64, 0, 0., slice).unwrap();
    }
    for expected in [1., 2., 3.] {
        g.frame(64, 0, 0., slice).unwrap();
        assert_eq!(g.world().camera[0], expected);
        assert_eq!(g.world().tick, 0);
    }
    g.frame(8, 8, 0., slice).unwrap();
    g.frame(8, 0, 0., slice).unwrap();
    assert_eq!(g.world().camera[0], 8.);
    assert_eq!(g.world().tick, 0);
    g.frame(8, 0, 0., None).unwrap();
    assert_eq!(g.world().tick, 1);
    assert_eq!(g.world().camera[0], 4.);
}

#[test]
fn snake_growth_boost_pause_and_retry() {
    let scene = Scene::snake();
    let mut g = Game::new(&scene, include_bytes!("../examples/starter.wasm")).unwrap();
    let head = |game: &Game| game.world().position(&game.world().entities[&1]);
    let hud = |game: &Game| game.hud().iter().map(|g| g.ch).collect::<String>();
    g.step(0, 0).unwrap();
    assert!(hud(&g).contains("WASD"));
    // Four boosted moves pick up the cherry and double its value.
    for _ in 0..19 {
        g.step(8 | 512, 0).unwrap();
    }
    assert_eq!(head(&g), [8., 0., 0.]);
    assert_eq!(g.world().entities.len(), scene.objects.len() + 5);
    assert!(hud(&g).contains("SCORE20BEST20"));
    g.step(1024, 0).unwrap();
    for _ in 0..30 {
        g.step(0, 0).unwrap();
    }
    assert_eq!(head(&g), [8., 0., 0.]);
    assert!(hud(&g).contains("PAUSED"));
    g.step(1024, 0).unwrap();
    for _ in 0..105 {
        g.step(0, 0).unwrap();
    }
    assert!(hud(&g).contains("CRASH"));
    g.step(512, 0).unwrap();
    assert!(hud(&g).contains("SCORE0BEST20"));
    assert_eq!(g.world().entities.len(), scene.objects.len());
    assert_eq!(head(&g), [-24., 0., 0.]);
}

#[test]
fn snake_buffers_corners_and_ignores_reversals() {
    let mut g = Game::new(&Scene::snake(), include_bytes!("../examples/starter.wasm")).unwrap();
    g.step(8, 0).unwrap();
    for key in [2, 1, 2] {
        g.frame(key, key, 0., None).unwrap();
    }
    for _ in 0..28 {
        g.step(0, 0).unwrap();
    }
    assert_eq!(g.world().position(&g.world().entities[&1]), [-24., 0., -8.]);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn source_save_does_not_overwrite_external_edits() {
    use voxamatic::project::Project;
    let dir = tempfile::tempdir().unwrap();
    let p = Project::create(dir.path(), "assemblyscript").unwrap();
    let text = p.source_text().unwrap();
    assert!(text.contains("Snake"));
    p.write_source(&text, "// changed").unwrap();
    assert!(p.write_source(&text, "// stale").is_err());
    assert_eq!(p.source_text().unwrap(), "// changed");
}

#[test]
fn cube_symmetries_preserve_grid_and_center() {
    let mut variants = std::collections::HashSet::new();
    let mut pending = vec![Transform::default()];
    while let Some(t) = pending.pop() {
        if !variants.insert(t) {
            continue;
        }
        for axis in 0..3 {
            assert_eq!(t.turn(axis, 4), t);
            assert_eq!(t.flip(axis).flip(axis), t);
            pending.push(t.turn(axis, 1));
            pending.push(t.flip(axis));
        }
        for n in SIZES {
            let p = [0, n - 1, n / 2];
            assert!(inside(t.apply(p, n), n));
            assert_eq!(t.inverse().apply(t.apply(p, n), n), p);
        }
    }
    assert_eq!(variants.len(), 48);
    assert!(serde_json::from_str::<Transform>("[1,-1,3]").is_err());
    assert!(serde_json::from_str::<Transform>("[-128,2,3]").is_err());
    let legacy: Part = serde_json::from_str(r#"{"asset":0,"at":[0,0,0]}"#).unwrap();
    assert!(legacy.transform.identity());
}

#[test]
fn nested_turns_and_flips_survive_save_and_damage() {
    let mut scene = block(8, Join::Slice);
    scene.assets[0].paint = vec![
        ([0, 0, 1], PALETTE[3]),
        ([1, 0, 1], PALETTE[4]),
        ([0, 2, 1], PALETTE[5]),
    ];
    let mut pair = Asset::new("Composite", 16, false);
    pair.parts.push(Part {
        asset: 0,
        at: [8, 0, 0],
        transform: Transform::default().flip(0),
    });
    scene.assets.push(pair);
    scene.objects[0].asset = 1;
    scene.objects[0].transform = Transform::default().turn(2, 1);
    let scene: Scene = serde_json::from_slice(&serde_json::to_vec(&scene).unwrap()).unwrap();
    let mut w = World::new(&scene).unwrap();
    assert_eq!(w.entities[&1].cells[&[15, 15, 1]], PALETTE[3]);
    assert_eq!(w.strike(1, [15, 15, 1], 0), 1);
    assert_eq!(w.entities[&1].cells.len(), 1);
    assert!(w.set_transform(1, Transform::default()));
    assert_eq!(w.entities[&1].cells[&[15, 2, 1]], PALETTE[5]);
    assert_eq!(w.entities[&1].cells.len(), 1);
    assert_eq!(w.entities[&2].cells.len(), 2);
}

#[test]
fn snake_uses_one_head_in_four_directions() {
    let scene = Scene::snake();
    assert_eq!(scene.assets.len(), 8);
    let base = scene.compile().unwrap();
    for (i, key) in [8, 4, 2, 1].into_iter().enumerate() {
        let mut game = Game::new(&scene, include_bytes!("../examples/starter.wasm")).unwrap();
        game.step(key, key).unwrap();
        let head = &game.world().entities[&1];
        assert_eq!(head.asset, 0);
        assert_eq!(head.transform, Transform::default().turn(1, i as i32));
        assert_eq!(head.cells, head.transform.orient(&base[0], 8));
        assert_eq!(game.view().unwrap()[0], 45f32.to_radians());
    }
}

#[test]
fn mirrored_collider_supports_body_on_new_side() {
    let mut s = block(8, Join::Solid);
    s.assets[0].paint.retain(|(p, _)| p[0] < 3 && p[1] == 0);
    let mut drop = Asset::new("Drop", 8, false);
    drop.paint.push(([0, 0, 0], PALETTE[1]));
    s.assets.push(drop);
    s.objects.push(Placement {
        asset: 1,
        at: [6, 4, 4],
        dynamic: true,
        join: Join::Solid,
        transform: Default::default(),
    });
    let mut w = World::new(&s).unwrap();
    assert!(w.set_transform(1, Transform::default().flip(0)));
    for _ in 0..60 {
        w.step();
    }
    assert!(w.contact(1, 2));
    assert!((w.position(&w.entities[&2])[1] - 1.).abs() < 0.1);
}
