// Run with cargo bench --bench physics. Exclude scene compilation and drawing.
use std::{hint::black_box, time::Instant};
use voxamatic::{
    model::{Asset, Join, Scene},
    physics::World,
};

fn floor() -> World {
    let mut scene = Scene::sample();
    scene.objects.clear();
    let mut cube = Asset::new("Block", 8, true);
    for x in 0..8 {
        for z in 0..8 {
            for y in 0..8 {
                cube.paint.push(([x, y, z], [255; 3]));
            }
        }
    }
    scene.assets = vec![cube];
    let mut world = World::new(&scene).unwrap();
    for x in -8..8 {
        for z in -8..8 {
            world.spawn(0, [x * 8, -8, z * 8], false, None);
        }
    }
    world
}
fn main() {
    for scene in ["Snake", "Pier", "Stack", "Debris"] {
        let mut samples = Vec::new();
        for _ in 0..5 {
            let mut w = match scene {
                "Snake" => World::new(&Scene::snake()).unwrap(),
                "Pier" => World::new(&Scene::sample()).unwrap(),
                "Stack" => {
                    let mut w = floor();
                    for x in -4..4 {
                        for z in -4..4 {
                            for y in 0..4 {
                                w.spawn(0, [x * 10, y * 9 + 1, z * 10], true, None);
                            }
                        }
                    }
                    w
                }
                _ => {
                    let mut w = floor();
                    let id = w.spawn(0, [0, 4, 0], false, Some(Join::Voxel));
                    assert_eq!(w.strike(id, [4; 3], 16), 512);
                    w
                }
            };
            for i in 0..120 {
                let start = Instant::now();
                if scene == "Snake" {
                    w.teleport(1, [i % 32, 0, 0]);
                }
                w.step();
                samples.push(start.elapsed().as_nanos());
                black_box(&w);
            }
        }
        samples.sort_unstable();
        let us = |ns: u128| ns as f64 / 1000.;
        println!(
            "{scene:8} mean {:8.2} us   p50 {:8.2} us   p95 {:8.2} us",
            us(samples.iter().sum::<u128>() / samples.len() as u128),
            us(samples[samples.len() / 2]),
            us(samples[samples.len() * 95 / 100])
        );
    }
}
