//! Local-space prop kits for the four hidden Heist workshops.
use super::{HALF_PI, PI, Part, Quat, Shape, Tex, V3, cuboid, cyl, matt, orb};
use crate::heist_rooms::{self, DOOR_X, FRONT, HEIGHT, Room, WIDTH};
use crate::looks::Surface;
const INK: u32 = 0x26363c;
const BRASS: u32 = 0xe9ae48;
const MILK: u32 = 0xffe5ac;
const WOOD: u32 = 0x995738;
const PAINT: [u32; 4] = [0xb66a20, 0xb9465d, 0x207c72, 0x465c91];

fn block(size: [f32; 3], at: [f32; 3], colour: u32) -> Part {
    cuboid(size[0], size[1], size[2], matt(colour), at[0], at[1], at[2]).bevel(0.035)
}

pub fn sliding_panel() -> Vec<Part> {
    let mut v = vec![block(
        [WIDTH, HEIGHT, 0.24],
        [0., HEIGHT / 2., 0.],
        0x31545a,
    )];
    for side in [-1., 1.] {
        let z = side * 0.145;
        for x in [-1.29, 1.29] {
            v.push(block([0.12, 3.12, 0.06], [x, 1.58, z], 0xbab898));
        }
        for y in [0.22, 3.07] {
            v.push(block([2.79, 0.18, 0.065], [0., y, z], 0xd5bb83));
        }
        v.push(block([0.74, 0.74, 0.065], [0., 1.48, z], INK).turn(0., 0., PI * 0.25));
        let front = z + side * 0.052;
        v.push(orb(0.17, matt(BRASS), 0., 1.38, front).stretch(1., 0.77, 0.22));
        for (x, y) in [(-0.19, 1.54), (0., 1.63), (0.19, 1.54)] {
            v.push(orb(0.076, matt(MILK), x, y, front).stretch(1., 1.2, 0.40));
        }
    }
    v
}

fn trunk(v: &mut Vec<Part>, at: [f32; 3], size: [f32; 3], colour: u32) {
    let [x, y, z] = at;
    let [w, h, d] = size;
    v.push(block(size, at, colour));
    for side in [-1., 1.] {
        v.push(block(
            [0.09, h + 0.018, d + 0.02],
            [x + side * w * 0.31, y, z],
            INK,
        ));
    }
    v.push(block(
        [w + 0.015, 0.055, d + 0.015],
        [x, y + h * 0.18, z],
        BRASS,
    ));
    v.push(block(
        [0.18, 0.20, 0.06],
        [x, y + h * 0.12, z + d * 0.5],
        MILK,
    ));
}

fn timber_spool() -> Surface {
    matt(0xffdb9e).material(Tex::Wood, 1.)
}

fn door_frame(v: &mut Vec<Part>, surface: Surface) {
    // Keep the jambs behind the sliding wall and outside the clear opening.
    for x in [DOOR_X - WIDTH * 0.5 - 0.09, DOOR_X + WIDTH * 0.5 + 0.09] {
        v.push(cuboid(0.18, HEIGHT, 0.07, surface, x, HEIGHT * 0.5, FRONT - 0.28).bevel(0.025));
        v.push(block([0.19, 0.22, 0.075], [x, 0.13, FRONT - 0.285], INK));
    }
    v.push(cuboid(3.2, 0.16, 0.50, surface, DOOR_X, HEIGHT + 0.04, FRONT).bevel(0.035));
}

fn stitch_fittings(v: &mut Vec<Part>) {
    let pegboard = matt(0xd0a37d).textured(Tex::StitchPegboard);
    v.push(block([4.78, 0.92, 0.11], [0., 1.50, -3.28], INK));
    v.push(Part::new(Shape::Quad { w: 4.60, h: 0.78 }, pegboard).at(0., 1.50, -3.219));

    let enamel = Surface::shiny(0x365b55, 0xffffff, 10.);
    let x = -2.08;
    let z = -2.52;
    v.push(cyl(0.20, 0.22, 0.064, 16, enamel, x, 1.024, z).bevel(0.015));
    for (start, end) in [
        (V3::new(x, 1.05, z), V3::new(x - 0.13, 1.44, z - 0.06)),
        (
            V3::new(x - 0.13, 1.44, z - 0.06),
            V3::new(x + 0.19, 1.81, z - 0.08),
        ),
    ] {
        let delta = end - start;
        let mid = (start + end) * 0.5;
        v.push(
            cuboid(0.055, delta.len(), 0.05, enamel, mid.x, mid.y, mid.z).turn(
                0.,
                0.,
                (-delta.x).atan2(delta.y),
            ),
        );
        v.push(orb(0.047, matt(BRASS), end.x, end.y, end.z));
    }
    v.push(cyl(0.072, 0.17, 0.17, 20, enamel, x + 0.24, 1.74, z - 0.08).turn(0., 0., 0.36));
    v.push(
        cyl(
            0.14,
            0.14,
            0.018,
            20,
            matt(0xffe7ad).unlit(),
            x + 0.27,
            1.66,
            z - 0.08,
        )
        .turn(0., 0., 0.36),
    );
}

fn honey_fittings(v: &mut Vec<Part>, timber: Surface) {
    // Cream tile and honeycomb end panels behind the preserving counter.
    v.push(cuboid(4.82, 0.92, 0.15, matt(0xf0ce9d), 0., 1.49, -3.31).bevel(0.02));
    for row in 0..3 {
        v.push(block(
            [4.80, 0.019, 0.01],
            [0., 1.23 + row as f32 * 0.25, -3.231],
            0xc29c68,
        ));
    }
    for col in -6..=6 {
        v.push(block(
            [0.016, 0.89, 0.01],
            [col as f32 * 0.34, 1.49, -3.23],
            0xc29c68,
        ));
    }
    v.push(cuboid(4.91, 0.065, 0.33, timber, 0., 1.925, -3.26).bevel(0.018));
    for side in [-1., 1.] {
        for (x, y) in [(2.62, 1.26), (2.88, 1.42), (2.62, 1.56), (2.88, 1.72)] {
            for (r, colour, z) in [(0.18, 0xa46631, -3.38), (0.123, 0xf7c46a, -3.36)] {
                v.push(cyl(r, r, 0.023, 6, matt(colour), x * side, y, z).turn(HALF_PI, 0., 0.));
            }
        }
    }
    let brass = Surface::shiny(0xd58d34, 0xffffff, 12.);
    v.push(cyl(0.14, 0.05, 0.11, 16, brass, -2.14, 2.04, -2.65));
    v.push(orb(0.062, matt(0xffe0a3).unlit(), -2.14, 1.976, -2.65));
}

fn radio_fittings(v: &mut Vec<Part>) {
    let lining = matt(0x839c9d).material(Tex::Corrugated, 1.);
    for x in [-1.6, 0., 1.6] {
        v.push(cuboid(1.59, 0.95, 0.10, lining, x, 1.47, -3.32));
    }
    // Patch leads run behind the equipment, capped by a signal strip.
    v.push(block([4.90, 0.08, 0.11], [0., 1.92, -3.22], INK));
    v.push(cuboid(
        4.14,
        0.026,
        0.018,
        matt(0x86d3ce).unlit(),
        0.,
        1.92,
        -3.155,
    ));
    for (x, colour) in [
        (-2.20, 0xda843f),
        (-2.05, 0x4c777a),
        (1.94, 0xad5a50),
        (2.12, 0x5f9e9b),
    ] {
        v.push(cyl(0.026, 0.026, 0.58, 8, matt(colour), x, 1.59, -3.214));
        v.push(orb(0.048, matt(INK), x, 1.88, -3.214));
    }
}

fn depot_fittings(v: &mut Vec<Part>, steel: Surface) {
    v.push(cuboid(
        4.90,
        0.92,
        0.12,
        matt(0x6d8197).material(Tex::Corrugated, 1.),
        0.,
        1.49,
        -3.32,
    ));
    for x in [-2.35, -0.80, 0.80, 2.35] {
        v.push(cuboid(0.075, 0.93, 0.075, steel, x, 1.49, -3.22).bevel(0.012));
    }
    // The metal lip carries alternating painted hazard tabs.
    v.push(cuboid(4.84, 0.12, 0.04, steel, 0., 0.93, -2.206));
    for step in 0..16 {
        let x = -2.25 + step as f32 * 0.30;
        v.push(block([0.14, 0.096, 0.014], [x, 0.93, -2.18], 0xe7b64a).turn(0., 0., -0.36));
    }
    for x in [-2.10, 2.10] {
        v.push(block([0.65, 0.15, 0.26], [x, 1.90, -3.10], INK));
        v.push(cuboid(
            0.47,
            0.045,
            0.15,
            matt(0xc6e1ff).unlit(),
            x,
            1.80,
            -3.10,
        ));
    }
}

fn workshop(i: usize) -> Vec<Part> {
    let mut v = Vec::new();
    let paint = PAINT[i];
    let bench = match i {
        0 => matt(0xd7a06a).material(Tex::Wood, 0.9),
        1 => matt(0xf1b379).material(Tex::Wood, 0.65),
        2 => matt(0x677f81).material(Tex::Metal, 0.85),
        _ => matt(0x8096b0).material(Tex::Metal, 0.8),
    };
    let runner = match i {
        0 => matt(0xcd9b67).material(Tex::Wood, 0.5),
        1 => matt(0xc67a81).material(Tex::Fabric, 1.0),
        2 => matt(0x547c75).material(Tex::Concrete, 0.8),
        _ => matt(0x5d6b83).material(Tex::Concrete, 0.8),
    };
    let frame = match i {
        0 => matt(0xc69b67).material(Tex::Wood, 0.55),
        1 => matt(0xd7a473).material(Tex::Wood, 0.65),
        2 => matt(0x7e9591).material(Tex::Metal, 0.8),
        _ => matt(0x71849f).material(Tex::Metal, 0.8),
    };
    door_frame(&mut v, frame);
    match i {
        0 => honey_fittings(&mut v, bench),
        1 => stitch_fittings(&mut v),
        2 => radio_fittings(&mut v),
        _ => depot_fittings(&mut v, frame),
    }
    for (x, width) in [(-3.125, 1.05), (1.925, 3.45)] {
        v.push(block([width, HEIGHT, 0.5], [x, 1.6, FRONT], 0x31545a));
        v.push(block([width, 0.2, 0.54], [x, 3.09, FRONT], 0xd5bb83));
        for side in [-1., 1.] {
            v.push(block(
                [0.15, HEIGHT, 0.56],
                [x + side * (width * 0.5 - 0.095), 1.6, FRONT],
                0xbab898,
            ));
        }
    }
    v.push(cuboid(
        6.96,
        0.03,
        6.52,
        matt(0x794733).no_shadow(),
        0.,
        0.021,
        -0.20,
    ));
    v.push(cuboid(
        4.1,
        0.018,
        3.38,
        runner.no_shadow(),
        0.,
        0.046,
        0.12,
    ));
    for x in [-1.90, 1.90] {
        v.push(cuboid(
            0.065,
            0.008,
            3.37,
            matt(MILK).no_shadow(),
            x,
            0.058,
            0.12,
        ));
    }
    v.push(block([5.16, 1.18, 0.16], [0., 2.52, -3.3], INK));
    v.push(
        Part::new(
            Shape::Quad { w: 4.95, h: 1.12 },
            matt(0xffffff).textured(Tex::HeistRoom(i as u8)).unlit(),
        )
        .at(0., 2.52, -3.208),
    );
    for side in [-1., 1.] {
        trunk(&mut v, [side * 2.92, 0.59, -0.2], [1., 1.10, 1.55], paint);
        v.push(block([0.40, 1.05, 0.22], [side * 2.95, 2.12, -3.35], INK));
        v.push(
            cuboid(
                0.24,
                0.83,
                0.15,
                matt(0xffda83).unlit(),
                side * 2.95,
                2.12,
                -3.22,
            )
            .bevel(0.06),
        );
    }
    // A continuous counter with inset drawers supports the collection.
    v.push(block([4.8, 0.87, 1.15], [0., 0.45, -2.85], INK));
    v.push(cuboid(4.85, 0.13, 1.25, bench, 0., 0.925, -2.85).bevel(0.055));
    for x in [-1.56, 0., 1.56] {
        let drawer = Surface::shiny([0x9a6036, 0xab475a, 0x367872, 0x465b79][i], 0xffffff, 8.);
        v.push(cuboid(1.44, 0.63, 0.055, drawer, x, 0.47, -2.26).bevel(0.035));
        v.push(block([0.43, 0.07, 0.055], [x, 0.58, -2.21], BRASS));
        match i {
            0 => {
                for (dx, height, amber) in [(-0.34, 0.67, 0xc97a1f), (0.34, 0.53, 0xe4a03e)] {
                    let x = x + dx;
                    let r = if height > 0.6 { 0.27 } else { 0.235 };
                    let y = 1.0 + height * 0.5;
                    let glass = Surface::shiny(amber, 0xffe8c1, 21.);
                    v.push(cyl(r, r, height, 24, glass, x, y, -2.78).bevel(0.046));
                    v.push(
                        cyl(
                            r + 0.012,
                            r + 0.012,
                            0.084,
                            24,
                            matt(BRASS),
                            x,
                            1.0 + height,
                            -2.78,
                        )
                        .bevel(0.016),
                    );
                    v.push(cyl(
                        r + 0.005,
                        r + 0.005,
                        0.19,
                        24,
                        matt(MILK),
                        x,
                        y - 0.03,
                        -2.78,
                    ));
                    v.push(
                        cyl(0.093, 0.093, 0.015, 6, matt(WOOD), x, y - 0.03, -2.764 + r)
                            .turn(HALF_PI, 0., 0.),
                    );
                }
            }
            1 => {
                for mut p in crate::looks::teddy() {
                    if p.surface.color != 0x24160c {
                        p.surface = p.surface.textured(Tex::Fabric).repeating(3., 2.);
                    }
                    v.push(p.inside(V3::new(x - 0.18, 1.38, -2.78), Quat::IDENTITY, 1.35));
                }
                for (r, h, y, c) in [
                    (0.18, 0.46, 1.27, paint),
                    (0.23, 0.06, 1.04, MILK),
                    (0.23, 0.06, 1.52, MILK),
                ] {
                    let surface = if c == paint {
                        matt(0xbd5864).textured(Tex::StitchThread).repeating(3., 1.)
                    } else {
                        timber_spool()
                    };
                    v.push(cyl(r, r, h, 20, surface, x + 0.43, y, -2.78).bevel(0.012));
                }
            }
            2 => {
                v.push(block([1.39, 0.81, 0.64], [x, 1.41, -2.83], INK));
                v.push(block([0.83, 0.59, 0.04], [x - 0.16, 1.42, -2.5], 0x134c50));
                for (k, h) in [0.12, 0.24, 0.41, 0.18, 0.31, 0.14].into_iter().enumerate() {
                    v.push(cuboid(
                        0.064,
                        h,
                        0.02,
                        matt(0x75f0ca).unlit(),
                        x - 0.44 + k as f32 * 0.11,
                        1.18 + h / 2.,
                        -2.463,
                    ));
                }
                v.push(block(
                    [0.89, 0.055, 0.06],
                    [x - 0.13, 1.79, -2.48],
                    0x748780,
                ));
                for (k, colour) in [0xd38143, 0xb8dd95, 0xb8dd95].into_iter().enumerate() {
                    v.push(orb(
                        0.023,
                        matt(colour).unlit(),
                        x + 0.18 + k as f32 * 0.105,
                        1.12,
                        -2.49,
                    ));
                }
                for y in [1.25, 1.58] {
                    v.push(
                        cyl(0.115, 0.115, 0.08, 16, matt(BRASS), x + 0.46, y, -2.47)
                            .turn(HALF_PI, 0., 0.),
                    );
                }
            }
            _ => {
                trunk(
                    &mut v,
                    [x, 1.30, -2.78],
                    [1.30, 0.59, 0.75],
                    if x == 0. { WOOD } else { paint },
                );
                v.push(block([0.41, 0.14, 0.09], [x, 1.65, -2.78], INK));
                v.push(block(
                    [0.32, 0.20, 0.016],
                    [x + 0.18, 1.39, -2.394],
                    0xefe1bb,
                ));
                for k in 0..4 {
                    v.push(block(
                        [0.022, 0.11, 0.008],
                        [x + 0.104 + k as f32 * 0.045, 1.39, -2.383],
                        INK,
                    ));
                }
            }
        }
    }
    v
}

fn place(v: &mut Vec<Part>, site: Room, kit: Vec<Part>) {
    let rot = Quat::from_euler_xyz(0., if site.facing < 0. { PI } else { 0. }, 0.);
    v.extend(kit.into_iter().map(|p| p.inside(site.at(0., 0.), rot, 1.)));
}

pub fn dress(v: &mut Vec<Part>, teams: usize) {
    for (i, site) in heist_rooms::rooms(teams).into_iter().enumerate() {
        place(v, site, workshop(i));
    }
    for (i, site) in heist_rooms::cargo_sites(teams).into_iter().enumerate() {
        let mut kit = Vec::new();
        trunk(
            &mut kit,
            [-0.68, 0.58, 0.],
            [1.30, 1.14, 1.15],
            PAINT[i % 4],
        );
        for y in [0.46, 1.36] {
            trunk(&mut kit, [0.68, y, 0.], [1.30, 0.88, 1.15], WOOD);
        }
        place(v, site, kit);
    }
}
