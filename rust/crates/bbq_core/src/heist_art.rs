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

fn stitch_fittings(v: &mut Vec<Part>) {
    let timber = matt(0xd7a473).material(Tex::Wood, 0.65);
    let pegboard = matt(0xd0a37d).textured(Tex::StitchPegboard);
    // The jambs sit against the existing wall faces, along the edges of its opening.
    for x in [DOOR_X - WIDTH * 0.5 - 0.09, DOOR_X + WIDTH * 0.5 + 0.09] {
        v.push(cuboid(0.18, HEIGHT, 0.07, timber, x, HEIGHT * 0.5, FRONT - 0.28).bevel(0.025));
        v.push(block([0.19, 0.22, 0.075], [x, 0.13, FRONT - 0.285], INK));
    }
    v.push(cuboid(3.2, 0.16, 0.50, timber, DOOR_X, HEIGHT + 0.04, FRONT).bevel(0.035));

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

fn workshop(i: usize) -> Vec<Part> {
    let mut v = Vec::new();
    let paint = PAINT[i];
    let stitch = i == 1;
    let bench = if stitch {
        matt(0xf1b379).material(Tex::Wood, 0.65)
    } else {
        matt(WOOD)
    };
    let runner = if stitch {
        matt(0xc67a81).material(Tex::Fabric, 1.0)
    } else {
        matt(paint)
    };
    if stitch {
        stitch_fittings(&mut v);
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
        let drawer = if stitch {
            Surface::shiny(0xab475a, 0xffffff, 8.)
        } else {
            matt(paint)
        };
        v.push(cuboid(1.44, 0.63, 0.055, drawer, x, 0.47, -2.26).bevel(0.035));
        v.push(block([0.43, 0.07, 0.055], [x, 0.58, -2.21], BRASS));
        match i {
            0 => {
                for dx in [-0.34, 0.34] {
                    let x = x + dx;
                    v.push(cyl(0.29, 0.29, 0.67, 16, matt(0xd97b13), x, 1.34, -2.78).bevel(0.07));
                    v.push(cyl(0.30, 0.30, 0.12, 16, matt(BRASS), x, 1.73, -2.78));
                    v.push(cyl(0.297, 0.297, 0.30, 16, matt(MILK), x, 1.34, -2.78));
                    v.push(
                        cyl(0.12, 0.12, 0.02, 6, matt(WOOD), x, 1.34, -2.48).turn(HALF_PI, 0., 0.),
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
