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
        last_id: 0,
        palette: vec![],
        score: Default::default(),
        assets: vec![a],
        objects: vec![Placement {
            info: Default::default(),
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
        while w.pending_fragments() > 0 {
            w.step();
        }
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
fn local_damage_preserves_remainder() {
    let mut w = World::new(&block(16, Join::Voxel)).unwrap();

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
        info: Default::default(),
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
    assert_eq!(w.position(&w.entities[&2])[1], 8);
    let mut f = Frame::new(View::default());
    let e = &w.entities[&2];
    f.draw(&e.cells, w.position(e).map(|x| x as f32), 2, false);
    assert!(!f.ids.contains(&2));
    let mut f = Frame::new(View {
        center: w.position(e).map(|x| x as f32),
        ..Default::default()
    });
    f.draw(&e.cells, w.position(e).map(|x| x as f32), 2, false);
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
    assert!(x > 1, "x={x}");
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
fn smooth_grid_motion_and_teleport() {
    let mut scene = block(8, Join::Solid);
    scene.objects[0].dynamic = true;
    let mut w = World::new(&scene).unwrap();
    w.motion(1, [24., 0., 0.], false);
    for tick in 1..=60 {
        w.step();
        let e = &w.entities[&1];
        assert_eq!(e.at[0], (tick * 24 + 30) / 60);
        for alpha in [0., 0.25, 0.5, 0.75, 1.] {
            assert!(w.visible_position(e, alpha)[0] <= e.at[0]);
        }
    }
    assert!(w.teleport(1, [-125, 4, 5]));
    assert_eq!(w.visible_position(&w.entities[&1], 0.25), [-125, 4, 5]);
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
    assert_eq!(
        g.world().entities.len() + g.world().pending_fragments(),
        512
    );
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
    assert!(hud(&g).contains("MOVE TO START"));
    // Four boosted moves pick up the cherry and double its value.
    for _ in 0..24 {
        g.step(8 | 64, 0).unwrap();
    }
    assert_eq!(head(&g), [8, 0, 0]);
    assert_eq!(g.world().entities.len(), scene.objects.len() + 1);
    assert_eq!(g.world().effects.voxels.len(), 12);
    assert!(hud(&g).contains("SCORE20BEST20"));
    g.step(1024, 0).unwrap();
    for _ in 0..30 {
        g.step(0, 0).unwrap();
    }
    assert_eq!(head(&g), [8, 0, 0]);
    assert!(hud(&g).contains("PAUSED"));
    g.step(1024, 0).unwrap();
    for _ in 0..105 {
        g.step(0, 0).unwrap();
    }
    assert!(hud(&g).contains("CRASH"));
    g.step(64, 0).unwrap();
    assert!(hud(&g).contains("SCORE0BEST20"));
    assert_eq!(g.world().entities.len(), scene.objects.len());
    assert_eq!(head(&g), [-24, 0, 0]);
}

#[test]
fn snake_buffers_corners_and_ignores_reversals() {
    let mut g = Game::new(&Scene::snake(), include_bytes!("../examples/starter.wasm")).unwrap();
    g.step(8, 0).unwrap();
    for key in [2, 1, 2] {
        g.frame(key, key, 0., None).unwrap();
    }
    for _ in 0..41 {
        g.step(0, 0).unwrap();
    }
    assert_eq!(g.world().position(&g.world().entities[&1]), [-24, 0, -8]);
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
    assert_eq!(scene.assets.len(), 7);
    let base = scene.compile().unwrap();
    for (i, key) in [8, 4, 2, 1].into_iter().enumerate() {
        let mut game = Game::new(&scene, include_bytes!("../examples/starter.wasm")).unwrap();
        game.step(key, key).unwrap();
        let head = &game.world().entities[&1];
        assert_eq!(head.asset, 0);
        assert_eq!(head.transform, Transform::default().turn(1, i as i32));
        assert_eq!(head.cells, head.transform.orient(&base[0], 8));
    }
}

#[test]
fn snake_steering_follows_the_rotated_board() {
    let scene = Scene::snake();
    for turns in 0..4 {
        for (key, expected) in [(1, (0, -1)), (2, (-1, 0)), (4, (0, 1)), (8, (1, 0))] {
            let mut g = Game::new(&scene, include_bytes!("../examples/starter.wasm")).unwrap();
            for _ in 0..turns {
                g.step(512, 0).unwrap();
                g.step(0, 0).unwrap();
            }
            g.step(key, 0).unwrap();
            let [yaw, pitch, zoom] = g.view().unwrap();
            assert_eq!(yaw, (90. * turns as f32).to_radians());
            let view = View {
                yaw,
                pitch,
                zoom,
                ..View::default()
            };
            let start = view.project([-24., 0., 0.]);
            let head = g.world().position(&g.world().entities[&1]);
            let end = view.project(head.map(|v| v as f32));
            let dx = (end[0] - start[0]).round() as i32;
            let dy = (end[1] - start[1]).round() as i32;
            assert_eq!((dx.signum(), dy.signum()), expected);
        }
    }
    let mut g = Game::new(&scene, include_bytes!("../examples/starter.wasm")).unwrap();
    g.step(256, 0).unwrap();
    g.step(256, 0).unwrap();
    assert_eq!(g.view().unwrap()[0], 270f32.to_radians());
    g.step(512, 0).unwrap();
    assert_eq!(g.view().unwrap()[0], 0.);
    g.step(2048, 0).unwrap();
    assert_eq!(g.view().unwrap()[0], 45f32.to_radians());
}

#[test]
fn mirrored_collider_supports_body_on_new_side() {
    let mut s = block(8, Join::Solid);
    s.assets[0].paint.retain(|(p, _)| p[0] < 3 && p[1] == 0);
    let mut drop = Asset::new("Drop", 8, false);
    drop.paint.push(([0, 0, 0], PALETTE[1]));
    s.assets.push(drop);
    s.objects.push(Placement {
        info: Default::default(),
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
    assert_eq!(w.position(&w.entities[&2])[1], 1);
}

#[test]
fn projectile_sweeps_holes_and_nearest_target() {
    let mut scene = block(8, Join::Solid);
    // A shot starts at [4,4,4], passes through a hole and crosses two
    // occupied cells in one tick. The nearer target has the larger ID.
    let mut wall = Asset::new("Wall", 8, false);
    wall.paint.push(([0, 0, 0], PALETTE[2]));
    scene.assets.push(wall);
    for at in [[6, 4, 5], [11, 4, 4], [8, 4, 4]] {
        scene.objects.push(Placement {
            at,
            asset: 1,
            ..scene.objects[0].clone()
        });
    }
    let mut world = World::new(&scene).unwrap();
    let id = world.shoot(1, [480, 0, 0], PALETTE[3]);
    assert_eq!(world.effects.visible(1.).next().unwrap().at, [4; 3]);
    world.step();
    let impact = &world.effects.hits[&id];
    assert_eq!(impact.target, 4);
    assert_eq!(impact.local, [0; 3]);
    assert_eq!(world.effects.visible(1.).count(), 0);
    world.step();
    assert!(world.effects.hits.is_empty());
}

#[test]
fn projectile_tracks_fractional_travel_and_expires() {
    let mut w = World::new(&block(8, Join::Solid)).unwrap();
    w.shoot(1, [-17, 0, 0], [1, 2, 3]);
    for _ in 0..60 {
        w.step();
    }
    let shot = w.effects.visible(1.).next().unwrap();
    assert_eq!(shot.at, [-13, 4, 4]);
    assert_eq!(shot.color, [1, 2, 3]);
    for _ in 60..180 {
        w.step();
    }
    assert_eq!(w.effects.visible(1.).count(), 0);
}

#[test]
fn effect_and_world_text_live_for_one_complete_tick() {
    let wasm=wat::parse_str(r#"(module
      (import "env" "vox" (func $v (param i32 i32 i32 i32 i32 i32)(result i32)))
      (func (export "input")
       (drop (call $v (i32.const 24)(i32.const -4)(i32.const 2)(i32.const 3)(i32.const 66051)(i32.const 0)))
       (drop (call $v (i32.const 28)(i32.const 0)(i32.const 0)(i32.const 1)(i32.const 65)(i32.const 255))))
      (func (export "update")))"#).unwrap();
    let mut g = Game::new(&block(8, Join::Solid), &wasm).unwrap();
    g.frame(8, 8, 0., None).unwrap();
    g.step(8, 0).unwrap();
    let fx = &g.world().effects.voxels;
    assert_eq!(fx[0].at, [-4, 2, 3]);
    assert_eq!(fx[0].color, [1, 2, 3]);
    assert!(fx.iter().any(|v| v.at == [2, 6, 1]));
    assert_eq!(g.world().entities.len(), 1);
    g.step(8, 0).unwrap();
    assert!(g.world().effects.voxels.is_empty());
}

#[test]
fn snake_moves_through_grid_instead_of_jumping_a_tile() {
    let mut g = Game::new(&Scene::snake(), include_bytes!("../examples/starter.wasm")).unwrap();
    let mut x = -24;
    for _ in 0..14 {
        g.step(8, 0).unwrap();
        let next = g.world().entities[&1].at[0];
        assert!((0..=1).contains(&(next - x)));
        x = next;
    }
    assert_eq!(x, -16);
}

#[test]
fn large_strike_and_cleanup_preserve_authored_bodies() {
    let mut w = World::new(&block(16, Join::Voxel)).unwrap();
    w.debris_lifetime = 2;
    for i in 1..=4097 {
        assert_ne!(w.spawn(0, [8000 + i * 16, 0, 0], false, None), 0);
    }
    assert_eq!(w.strike(1, [0; 3], 32), 4096);
    assert_eq!(w.pending_fragments(), 4096);
    w.step();
    assert!(w.pending_fragments() > 0 && w.pending_fragments() < 4096);
    while w.pending_fragments() > 0 {
        w.step();
    }
    w.step();
    w.step();
    assert_eq!(w.entities.len(), 4097);
    assert_eq!(w.entities.keys().next(), Some(&2));
}
#[test]
fn distant_world_and_animation() {
    let mut s = block(8, Join::Solid);
    s.assets.push(s.assets[0].clone());
    s.assets[0].frames = vec![(1, 2), (0, 1)];
    s.objects[0].dynamic = true;
    s.objects[0].at = [100_000_001, 0, 0];
    let mut w = World::new(&s).unwrap();
    w.motion(1, [60., 0., 0.], false);
    w.step();
    assert_eq!(w.entities[&1].at[0], 100_000_001);
    w.camera = [100_000_001., 0., 0.];
    assert!(w.animate(1, 0));
    for (i, asset) in [1, 1, 0, 1].into_iter().enumerate() {
        w.step();
        assert_eq!(w.entities[&1].asset, asset);
        assert_eq!(w.entities[&1].at[0], 100_000_002 + i as i32);
    }
}
#[test]
fn trajectory_falls_and_expires() {
    let mut w = World::new(&block(8, Join::Solid)).unwrap();
    let shot = w.shoot(1, [60, 0, 0], PALETTE[0]);
    assert!(w.effects.trajectory(shot, 120, 11));
    for _ in 0..10 {
        w.step();
    }
    assert_eq!(w.effects.visible(1.).next().unwrap().at, [14, 3, 4]);
    w.step();
    assert!(w.effects.visible(1.).next().is_none());
}

#[test]
fn tracker_cartridge_and_old_scene_compatibility() {
    let mut s = Scene::snake();
    s.score.patches[0].wave[1] = 13;
    s.score.songs[0].order.push(0);
    let cover = voxamatic::cartridge::preview(&s).unwrap();
    let cart = voxamatic::cartridge::Cartridge::pack(
        &s,
        include_bytes!("../examples/starter.wasm"),
        &cover,
    )
    .unwrap();
    assert_eq!(
        voxamatic::cartridge::Cartridge::read(&cart)
            .unwrap()
            .scene
            .score,
        s.score
    );
    let mut old = serde_json::to_value(&s).unwrap();
    old.as_object_mut().unwrap().remove("score");
    serde_json::from_value::<Scene>(old)
        .unwrap()
        .compile()
        .unwrap();
    s.score.songs[0].order.push(123);
    assert!(s.compile().is_err());
}

#[test]
fn due_updates_do_not_wait_for_background_queue() {
    let mut g = scheduled(
        r#"
    (func (export "update")
        (drop (call $call (i32.const 777)(i32.const 42)))
        (drop (call $call (i32.const 9)(i32.const 7))))"#,
    );
    let slice = Some(std::time::Duration::ZERO);
    g.frame(0, 0, 1., slice).unwrap();
    for _ in 0..3 {
        g.frame(0, 0, 0., slice).unwrap();
    }
    assert_eq!(g.world().tick, 1);
    g.frame(0, 0, 1., slice).unwrap();
    assert_eq!(g.world().camera[0], 7.);
    g.frame(0, 0, 0., None).unwrap();
    assert_eq!(g.world().camera[0], 42.);
}

#[test]
fn fixed_scene_resumes_collision_after_teleport_and_removal() {
    let mut scene = block(8, Join::Solid);
    scene.assets[0].paint.retain(|(p, _)| p[1] == 2);
    let mut particle = Asset::new("Particle", 8, false);
    particle.paint.push(([0; 3], PALETTE[1]));
    scene.assets.push(particle);
    let mut w = World::new(&scene).unwrap();
    for x in 1..=32 {
        w.teleport(1, [x, 0, 0]);
        w.step();
    }
    let id = w.spawn(1, [35, 9, 3], true, None);
    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.entities[&id].at, [35, 3, 3]);
    assert!(w.contact(id, 1));
    assert!(w.remove(id));
    w.step();
    assert!(!w.contact(1, 0));
    // Reorient an offset cuboid after Rapier has already seen the old shape.
    assert!(w.set_transform(1, Transform::default().flip(1)));
    w.step();
    let id = w.spawn(1, [35, 9, 3], true, None);
    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.entities[&id].at, [35, 6, 3]);
    assert!(w.contact(id, 1));
}

#[test]
fn fast_voxel_cannot_cross_one_voxel_wall() {
    let mut scene = block(8, Join::Solid);
    scene.assets[0].paint.retain(|(p, _)| p[0] == 5);
    let mut ball = Asset::new("Ball", 8, false);
    ball.paint.push(([0; 3], PALETTE[1]));
    scene.assets.push(ball);
    let mut w = World::new(&scene).unwrap();
    let id = w.spawn(1, [0, 4, 4], true, None);
    w.motion(id, [512., 0., 0.], false);
    for _ in 0..4 {
        w.step();
        assert!(w.entities[&id].at[0] <= 4);
    }
}

#[test]
fn persistent_ids_survive_deletes_and_reordering() {
    let mut s = Scene::snake();
    s.assign_ids().unwrap();
    let last = s.last_id;
    s.objects.pop();
    s.objects.remove(1);
    s.objects.reverse();
    let mut extra = s.objects[0].clone();
    extra.info.id = 0;
    extra.info.name = "gate".into();
    s.objects.push(extra);
    s.assign_ids().unwrap();
    let mut world = World::new(&s).unwrap();
    assert!(!world.entities.contains_key(&2));
    assert_eq!(world.names[&name_key("gate")], last + 1);
    assert_eq!(world.spawn(0, [0; 3], false, None), last + 2);
    s.objects[0].info.id = 1;
    assert!(s.compile().is_err());
}
