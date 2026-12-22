// Editable starter assets. The first five placements are the snake and fruit.
use crate::model::{Asset, Join, Placement, Scene, PALETTE};

impl Scene {
    pub fn orchard() -> Self {
        let mut assets = vec![];
        for heading in ["East", "South", "West", "North", "Coil"] {
            let mut a = Asset::new(heading, 8, false);
            for x in 0..8 {
                for z in 0..8 {
                    if (x == 0 || x == 7) && (z == 0 || z == 7) {
                        continue;
                    }
                    let (u, v) = match heading {
                        "South" => (z, x),
                        "West" => (7 - x, z),
                        "North" => (7 - z, x),
                        _ => (x, z),
                    };
                    for y in 0..=if heading == "Coil" { 4 } else { 5 } {
                        let col = if y == 0 {
                            [30, 125, 97]
                        } else if heading == "Coil" {
                            if y == 4 && (2..6).contains(&x) && (2..6).contains(&z) {
                                PALETTE[7]
                            } else {
                                [83, 196, 110]
                            }
                        } else if y == 5 && u >= 6 && (v == 2 || v == 5) {
                            PALETTE[0]
                        } else {
                            [177, 235, 85]
                        };
                        a.paint.push(([x, y, z], col));
                    }
                    if heading != "Coil"
                        && (4..=6).contains(&u)
                        && (1..=6).contains(&v)
                        && v != 3
                        && v != 4
                    {
                        a.paint
                            .push(([x, 6, z], if u == 6 { PALETTE[0] } else { PALETTE[3] }));
                    }
                }
            }
            assets.push(a);
        }
        for gold in [false, true] {
            let mut a = Asset::new(if gold { "Sun pear" } else { "Cherry" }, 8, false);
            for x in 1..7 {
                for z in 1..7 {
                    for y in 0..6 {
                        let square = |n: i32| n * n;
                        if square(2 * x - 7) + square(2 * z - 7) + square(2 * y - 5) > 44 {
                            continue;
                        }
                        let col = if x == 2 && z == 4 && y >= 4 {
                            PALETTE[3]
                        } else if gold {
                            if y < 2 {
                                PALETTE[5]
                            } else {
                                PALETTE[6]
                            }
                        } else if y < 2 {
                            PALETTE[4]
                        } else {
                            [255, 60, 98]
                        };
                        a.paint.push(([x, y, z], col));
                    }
                }
            }
            a.paint.push(([4, 6, 3], PALETTE[4]));
            for x in 4..7 {
                a.paint.push(([x, 7, 3], PALETTE[7]));
            }
            assets.push(a);
        }
        let mut spark = Asset::new("Pollen", 8, false);
        for x in 0..2 {
            for z in 0..2 {
                spark.paint.push(([x, 0, z], PALETTE[6]));
            }
        }
        assets.push(spark);
        for (name, col) in [
            ("Lagoon", [43, 83, 107]),
            ("Reef", [51, 98, 120]),
            ("Rim", [90, 215, 211]),
        ] {
            let mut tile = Asset::new(name, 8, true);
            for x in 0..8 {
                for z in 0..8 {
                    if name == "Rim" && z >= 2 {
                        continue;
                    }
                    for y in 0..3 {
                        tile.paint
                            .push(([x, y, z], if y == 2 { col } else { PALETTE[0] }));
                    }
                }
            }
            assets.push(tile);
        }
        let mut side = assets[10].clone();
        side.name = "Side".into();
        for (p, _) in &mut side.paint {
            p.swap(0, 2);
        }
        assets.push(side);
        let mut objects = vec![];
        let mut put = |asset, x, y, z| {
            objects.push(Placement {
                asset,
                at: [x, y, z],
                dynamic: false,
                join: Join::Solid,
            })
        };
        for i in 0..4 {
            put(if i == 0 { 0 } else { 4 }, -24 - 8 * i, 0, 0);
        }
        put(5, 8, 0, 0);
        for x in -8i32..8 {
            for z in -5..5 {
                put(8 + (x + z).rem_euclid(2) as usize, x * 8, -3, z * 8);
            }
            for z in [-42, 40] {
                put(10, x * 8, -2, z);
            }
        }
        for z in -5..5 {
            for x in [-66, 64] {
                put(11, x, -2, z * 8);
            }
        }
        Self {
            assets,
            objects,
            camera: [0, 1, 0],
            meta: crate::cartridge::Metadata {
                title: "Orchard Rush".into(),
                ..Default::default()
            },
        }
    }
}
