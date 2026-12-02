//! What the yard looks like, as plain data (see `looks`). Copied from `buildWorld`, the bar,
//! the BBQ, smoko and the chest in the browser game's `public/index.html`.
//!
//! Positions are world positions unless a function says a list is "local" (relative to a point
//! the game moves or turns, like the clothesline head or the chest lid).

#[path = "heist_art.rs"]
mod heist_art;
pub use heist_art::sliding_panel;
use crate::items::DildoVariant;
use crate::looks::{self, Part, Shape, Surface, Tex};
use crate::rng::Rng;
use crate::vec::{Quat, V3, cross};
use crate::yard::{
    BAR, CHEST_SPOTS, DECOR_ESKIES, HOUSE_DEPTH, HOUSE_HEIGHT, HOUSE_X_HALF, HOUSE_Z_CENTRE,
    MEAT_TABLE, MOWER_X, MOWER_Z, POOL_DEPTH, POOL_X0, POOL_X1, POOL_Z0, POOL_Z1, SMOKO_X, SMOKO_Z,
    TANK_BODY_HEIGHT, TANK_LADDER_BOTTOM_Z, TANK_LADDER_TOP_Z, TANK_RADIUS, TANK_TOP, TANK_X,
    TANK_Z, TRAMP_H, TRAMP_R, TRAMP_X, TRAMP_Z, WATER_Y,
};
use crate::{YARD_HALF_X as W, YARD_HALF_Z as D};

const PI: f32 = std::f32::consts::PI;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
const Y: V3 = V3::new(0.0, 1.0, 0.0);

/// Where the clothesline's turning head sits, and where the chest lid hinges (local to the chest).
pub const HOIST_AT: V3 = V3::new(0.0, 2.2, 3.0);
pub const CHEST_PIVOT: V3 = V3::new(0.0, 0.55, -0.4);
/// The esky's hinge: the back edge of its rim.
pub const ESKY_PIVOT: V3 = V3::new(0.0, 0.64, -0.47);
/// The fence is 1.8 m tall.
pub const FENCE_H: f32 = 1.8;

/// One of the yard's openable eskies.
#[derive(Clone, Debug)]
pub struct Esky {
    pub at: V3,
    pub turn: f32,
    pub base: Vec<Part>,
    pub lid: Vec<Part>,
}

/// Everything the yard is made of.
#[derive(Clone, Debug, Default)]
pub struct YardLook {
    /// Always there.
    pub world: Vec<Part>,
    /// The turning part of the clothesline, local to `HOIST_AT`.
    pub hoist_head: Vec<Part>,
    /// The bar counter (and its sign posts).
    pub bar: Vec<Part>,
    /// Cheeky mode's sign, tags and drinks on the bar; family mode's soft-drinks stand instead.
    pub bar_grog: Vec<Part>,
    pub bar_soft: Vec<Part>,
    /// Empty stubbies and bottle caps on the lawn (Cheeky mode only).
    pub litter: Vec<Part>,
    /// The BBQ, the prep table, the meat on both.
    pub bbq: Vec<Part>,
    /// The smoko pole, umbrella, esky and signs (the pad and chairs depend on the player count).
    pub smoko: Vec<Part>,
    /// The chest box (local to the chest's own spot and turn).
    pub chest_base: Vec<Part>,
    /// The lid, local to `chest_pivot`.
    pub chest_lid: Vec<Part>,
    /// Where the lid hinges (`CHEST_PIVOT` for the old wooden chest, `ESKY_PIVOT` for the esky).
    pub chest_pivot: V3,
    /// The yard's other eskies (polished look): they open too, but hold nothing yet. Each is
    /// (spot, turn, base parts, lid parts, hinge).
    pub eskies: Vec<Esky>,
    /// Magpies on the fence (polished look): where, which way they face, and the model.
    pub magpies: Vec<(V3, f32)>,
    /// Clouds: where each one starts, and its puffs (local).
    pub clouds: Vec<(V3, Vec<Part>)>,
}

/// Separate little groups that turn or sway without moving their supporting yard geometry.
#[derive(Clone, Debug, Default)]
pub struct BackyardWindParts {
    pub umbrella_shade: Vec<Part>,
    pub pinwheel_blades: Vec<Part>,
    pub clothesline_hangers: Vec<Part>,
    pub sprinkler_rotor: Vec<Part>,
    pub sprinkler_trail: Vec<Part>,
}

fn matt(c: u32) -> Surface {
    Surface::matt(c)
}

fn mix_color(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift| {
        let x = ((a >> shift) & 0xffu32) as f32;
        let y = ((b >> shift) & 0xffu32) as f32;
        (x + (y - x) * t.clamp(0.0, 1.0)).round() as u32
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

fn cuboid(w: f32, h: f32, d: f32, s: Surface, x: f32, y: f32, z: f32) -> Part {
    Part::new(Shape::Cuboid { w, h, d }, s).at(x, y, z)
}

#[allow(clippy::too_many_arguments)] // the shapes are written out like the browser game's calls
fn cyl(top: f32, bottom: f32, h: f32, seg: u32, s: Surface, x: f32, y: f32, z: f32) -> Part {
    Part::new(
        Shape::Cylinder {
            top,
            bottom,
            h,
            seg,
            caps: true,
        },
        s,
    )
    .at(x, y, z)
}

fn torus(r: f32, tube: f32, rad: u32, tub: u32, arc: f32, s: Surface) -> Part {
    Part::new(
        Shape::Torus {
            r,
            tube,
            radial: rad,
            tubular: tub,
            arc,
        },
        s,
    )
}

/// A thin rod from `a` to `b` (the browser game's lines).
pub fn rod(a: V3, b: V3, thickness: f32, s: Surface) -> Part {
    let d = b - a;
    let len = d.len();
    let dir = d.normalised();
    // turn +y onto the direction
    let axis = cross(Y, dir);
    let rot = if axis.len() < 1e-6 {
        if dir.y >= 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_axis_angle(V3::new(1.0, 0.0, 0.0), PI)
        }
    } else {
        Quat::from_axis_angle(axis, Y.dot(dir).clamp(-1.0, 1.0).acos())
    };
    let mut p = cyl(thickness / 2.0, thickness / 2.0, len, 4, s, 0.0, 0.0, 0.0);
    p.pos = (a + b) * 0.5;
    p.rot = rot;
    p
}

/// Move a list of parts into a group at `at`, turned by `rot` and scaled by `k`.
pub fn place(parts: Vec<Part>, at: V3, rot: Quat, k: f32) -> Vec<Part> {
    parts.into_iter().map(|p| p.inside(at, rot, k)).collect()
}

fn turn_y(a: f32) -> Quat {
    Quat::from_axis_angle(Y, a)
}

/// Give every part of a model one colour (the steaks on the grill are darker).
fn recolour(parts: Vec<Part>, color: u32) -> Vec<Part> {
    parts
        .into_iter()
        .map(|mut p| {
            p.surface.color = color;
            p
        })
        .collect()
}

/// The paling fence panel for a run of `len` metres.
fn fence(len: f32, horizontal: bool, x: f32, z: f32) -> Part {
    let s = matt(0xffffff)
        .textured(Tex::Paling)
        .repeating(len / 2.0, 1.0);
    let (w, d) = if horizontal { (len, 0.1) } else { (0.1, len) };
    cuboid(w, FENCE_H, d, s, x, 0.9, z)
}

/// A chair at the smoko pad, facing +z (turn it to face the middle). Local to the chair.
fn orb(r: f32, s: Surface, x: f32, y: f32, z: f32) -> Part {
    Part::new(Shape::Sphere { r, ws: 14, hs: 10 }, s).at(x, y, z)
}

/// How the palette is set (the S1 style experiment): how far plain colours fade towards grey
/// (negative = more vivid) and the lawn's colour strength. Stored as `f32` bits.
static PALETTE_FADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3e0f5c29); // 0.14
static LAWN_SAT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f800000); // 1.0

pub fn set_palette(fade: f32, lawn_sat: f32) {
    PALETTE_FADE.store(fade.to_bits(), std::sync::atomic::Ordering::Relaxed);
    LAWN_SAT.store(lawn_sat.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The sun-baked palette (step 2c): every plain colour is washed a touch towards dust and warmed,
/// so the yard reads as faded, sun-beaten paint rather than fresh plastic. Textured, see-through,
/// glowing and unlit parts (water, signs, lines) are left alone, and so are the bright things
/// that must stay easy to spot (the Chest and the other eskies, drinks, flags, team colours).
pub fn sun_bake(parts: Vec<Part>) -> Vec<Part> {
    parts
        .into_iter()
        .map(|mut p| {
            let sf = &mut p.surface;
            if sf.tex.is_some_and(|t| !t.is_material())
                || sf.unlit
                || sf.additive
                || sf.alpha < 1.0
                || sf.emissive != 0
            {
                return p;
            }
            let ch = |s: u32| ((sf.color >> s) & 0xff) as f32;
            let (r, g, b) = (ch(16), ch(8), ch(0));
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            let k = f32::from_bits(PALETTE_FADE.load(std::sync::atomic::Ordering::Relaxed)); // how much of the colour fades towards grey
            let mix = |c: f32, w: f32| ((c + (lum - c) * k) * w).clamp(0.0, 255.0).round() as u32;
            sf.color = (mix(r, 1.05) << 16) | (mix(g, 1.0) << 8) | mix(b, 0.9);
            p
        })
        .collect()
}

/// The fence in leaning, uneven sections (step 2c): about 3 m each, a little different in height
/// and shade, each leaning a hair, with a gap now and then. Only the picture changes: the
/// collider is still the straight line of the yard's edge.
fn fence_styled(len: f32, horizontal: bool, x: f32, z: f32, rng: &mut Rng) -> Vec<Part> {
    let n = (len / 3.1).round().max(1.0) as usize;
    let sec = len / n as f32;
    let mut v = Vec::new();
    for i in 0..n {
        let t = -len / 2.0 + sec * (i as f32 + 0.5);
        let h = FENCE_H + rng.range(-0.12, 0.08);
        let tint = [0xf2ece4u32, 0xe6dccf, 0xdad0c2, 0xeee6d8, 0xd2c8bb][rng.index(5)];
        let (w, d) = if horizontal {
            (sec - 0.04, 0.1)
        } else {
            (0.1, sec - 0.04)
        };
        let s = matt(tint).textured(Tex::Paling).repeating(sec / 2.0, 1.0);
        let (cx, cz) = if horizontal { (x + t, z) } else { (x, z + t) };
        let lean = rng.range(-0.035, 0.035);
        let roll = rng.range(-0.012, 0.012);
        let boards = (sec / 0.14).round().max(4.0) as u32;
        // A few sections get one missing, snapped-short, or loose board. This coordinate hash
        // does not consume the world-generation stream or change any gameplay boundary.
        let hash = x.to_bits().rotate_left(7)
            ^ z.to_bits().rotate_right(11)
            ^ (i as u32).wrapping_mul(0x9e37_79b9);
        let pick = hash % 47;
        let damage = if pick < 3 {
            (pick + 1) * 64 + ((hash / 47) % boards)
        } else {
            0
        };
        let part = Part::new(
            Shape::PalingPanel {
                w,
                h,
                d,
                boards,
                damage,
            },
            s,
        )
        .at(cx, h / 2.0, cz);
        // lean sideways (toward or away from the yard) and tip a hair along the run
        let part = if horizontal {
            part.turn(lean, 0.0, roll)
        } else {
            part.turn(roll, 0.0, lean)
        };
        v.push(part);
        // a fat post at each join
        let post_phase = ((i * 7 + if horizontal { 3 } else { 8 }) % 11) as f32 / 10.0;
        let post_h = FENCE_H + 0.1 + (post_phase - 0.5) * 0.08;
        let post = cuboid(
            0.16,
            post_h,
            0.16,
            matt(0x7a5e3f).material(Tex::Wood, 1.5),
            if horizontal { cx + sec / 2.0 } else { cx },
            post_h / 2.0,
            if horizontal { cz } else { cz + sec / 2.0 },
        );
        // Posts echo the neighbouring paling run's slight lean, so the line does not look ruler-straight.
        v.push(if horizontal {
            post.turn(lean * 0.5, 0.0, roll * 0.5)
        } else {
            post.turn(roll * 0.5, 0.0, lean * 0.5)
        });
    }
    v
}

/// Rails and old fixings on the yard-facing side of the paling fence. The gameplay fence stays
/// the same straight collider; these small details are only part of the picture.
fn fence_battens() -> Vec<Part> {
    let timber = matt(0x826143).material(Tex::Wood, 2.0);
    let iron = matt(0x554a3c).material(Tex::Metal, 1.0);
    let mut v = Vec::new();
    for (horizontal, len, cx, cz, inward) in [
        (true, 2.0 * W, 0.0, -D - 0.05, 1.0),
        (true, 2.0 * W, 0.0, D + 0.05, -1.0),
        (false, 2.0 * D, -W - 0.05, 0.0, 1.0),
        (false, 2.0 * D, W + 0.05, 0.0, -1.0),
    ] {
        for y in [0.46_f32, 1.30] {
            let (x, z) = if horizontal {
                (cx, cz + inward * 0.085)
            } else {
                (cx + inward * 0.085, cz)
            };
            let (w, d) = if horizontal {
                (len, 0.055)
            } else {
                (0.055, len)
            };
            v.push(
                cuboid(w, 0.075, d, timber, x, y, z)
                    .bevel(0.008)
                    .weathered(),
            );
            // Four pairs of dark nail heads give the long rail enough scale and join detail.
            for fraction in [-0.36_f32, -0.12, 0.12, 0.36] {
                let along = len * fraction;
                let (nx, nz, turn) = if horizontal {
                    (cx + along, z + inward * 0.031, (HALF_PI, 0.0, 0.0))
                } else {
                    (x + inward * 0.031, cz + along, (0.0, 0.0, HALF_PI))
                };
                v.push(cyl(0.016, 0.016, 0.008, 8, iron, nx, y, nz).turn(turn.0, turn.1, turn.2));
            }
        }
    }
    v
}

/// Tufts of dry grass and weeds (step 2c), thickest along the fence lines and the edges of the
/// worn paths. Visual only.
fn weeds(rng: &mut Rng) -> Vec<Part> {
    let mut v = Vec::new();
    let dry = [0xcdb86e_u32, 0xb9a45c, 0xd8c47a];
    let green = [0x7f9a4a_u32, 0x6c8a3e];
    for n in 0..170 {
        let near_fence = n % 2 == 0;
        let (x, z) = if near_fence {
            match rng.index(4) {
                0 => (rng.range(-W + 0.5, W - 0.5), -D + rng.range(0.2, 1.3)),
                1 => (rng.range(-W + 0.5, W - 0.5), D - rng.range(0.2, 1.3)),
                2 => (-W + rng.range(0.2, 1.3), rng.range(-D + 0.5, D - 0.5)),
                _ => (W - rng.range(0.2, 1.3), rng.range(-D + 0.5, D - 0.5)),
            }
        } else {
            (rng.range(-W + 2.0, W - 2.0), rng.range(-D + 2.0, D - 2.0))
        };
        if (POOL_X0 - 0.6..POOL_X1 + 0.6).contains(&x)
            && (POOL_Z0 - 0.6..POOL_Z1 + 0.6).contains(&z)
        {
            continue;
        }
        let c = if rng.chance(0.78) {
            dry[rng.index(3)]
        } else {
            green[rng.index(2)]
        };
        // a tuft is a few thin cones fanned out
        let blades = 3 + rng.index(3);
        for _ in 0..blades {
            // every blade is the same little cone, made taller or thinner by scaling it, so
            // all the tufts share one mesh (and one material per colour) and are drawn together
            let (h, r) = (rng.range(0.16, 0.42), rng.range(0.025, 0.05));
            let (a, tilt) = (rng.range(0.0, 2.0 * PI), rng.range(0.1, 0.5));
            v.push(
                Part::new(
                    Shape::Cone {
                        r: 0.04,
                        h: 0.3,
                        seg: 4,
                    },
                    matt(c),
                )
                .at(
                    x + rng.range(-0.08, 0.08),
                    h / 2.0,
                    z + rng.range(-0.08, 0.08),
                )
                .turn(tilt * a.cos(), 0.0, tilt * a.sin())
                .stretch(r / 0.04, h / 0.3, r / 0.04)
                .no_shadow_part(),
            );
        }
    }
    v
}

/// A leaf outline lying flat on the ground (x across, z along).
const LEAF: &[(f32, f32)] = &[
    (0.0, -0.5),
    (0.22, -0.22),
    (0.26, 0.08),
    (0.0, 0.5),
    (-0.26, 0.08),
    (-0.22, -0.22),
];

/// A fallen gum leaf or a strip of bark at `(x, z)`, turned by `yaw`. Same shape for every leaf
/// (stretched per leaf) so they all share one mesh.
fn litter_piece(kind: u32, x: f32, z: f32, yaw: f32, size: f32, colour: u32) -> Part {
    let flat = if kind == 0 {
        // a long thin gum leaf
        Part::new(Shape::Poly(LEAF), matt(colour).both_sides().no_shadow())
            .at(0.0, 0.016, 0.0)
            .turn(-HALF_PI, 0.0, 0.0)
            .stretch(0.13 * size, 0.38 * size, 1.0)
    } else {
        // a curled strip of bark: a thin flat box, one end a little lifted
        Part::new(
            Shape::Cuboid {
                w: 0.08,
                h: 0.014,
                d: 0.5,
            },
            matt(colour).material(Tex::Bark, 2.0).no_shadow(),
        )
        .at(0.0, 0.016, 0.0)
        .turn(0.12, 0.0, 0.0)
        .stretch(size, 1.0, size)
    };
    flat.inside(V3::new(x, 0.0, z), turn_y(yaw), 1.0)
}

/// Fallen leaves and bark (step 2c, A1.6): thickest along the fences, where the wind from the
/// trees outside drops them, thinning out onto the lawn; and a litter patch under every tree.
/// Flat, tiny, no shadow, and clear of the pool. Visual only.
fn leaf_litter(trees: &[(f32, f32)], seed: u64) -> Vec<Part> {
    let mut rng = Rng::new(seed ^ 0x1EAF);
    let leaf_cols = [
        0x6f6f3a_u32,
        0x5f5f30,
        0x8a7a3e,
        0x7e5e32,
        0x56442a,
        0x9a7438,
    ];
    let bark_cols = [0x9a8460_u32, 0x8a7656, 0x7a766a];
    let mut v = Vec::new();
    let clear = |x: f32, z: f32| {
        let in_pool = (POOL_X0 - 0.5..POOL_X1 + 0.5).contains(&x)
            && (POOL_Z0 - 0.5..POOL_Z1 + 0.5).contains(&z);
        !in_pool
    };
    // along the fences: the closer to the fence, the more
    for n in 0..170 {
        let along = rng.range(0.0, 1.0);
        let off = rng.range(0.0, 1.0).powi(2) * 3.2 + 0.15;
        let (x, z) = match n % 4 {
            0 => (-W + 0.3 + along * (2.0 * W - 0.6), -D + off),
            1 => (-W + 0.3 + along * (2.0 * W - 0.6), D - off),
            2 => (-W + off, -D + 0.3 + along * (2.0 * D - 0.6)),
            _ => (W - off, -D + 0.3 + along * (2.0 * D - 0.6)),
        };
        if !clear(x, z) {
            continue;
        }
        let kind = if rng.chance(0.2) { 1 } else { 0 };
        let col = if kind == 1 {
            bark_cols[rng.index(3)]
        } else {
            leaf_cols[rng.index(6)]
        };
        v.push(litter_piece(
            kind,
            x,
            z,
            rng.range(0.0, PI),
            rng.range(0.7, 1.3),
            col,
        ));
    }
    // a scatter on the open lawn (a few leaves that blew further in)
    for _ in 0..20 {
        let (x, z) = (rng.range(-W + 4.0, W - 4.0), rng.range(-D + 4.0, D - 4.0));
        if clear(x, z) {
            let col = leaf_cols[rng.index(6)];
            v.push(litter_piece(
                0,
                x,
                z,
                rng.range(0.0, PI),
                rng.range(0.7, 1.2),
                col,
            ));
        }
    }
    // under each tree (mostly out in the paddock, but they show over the fence)
    for (tx, tz) in trees {
        for _ in 0..4 {
            let (a, d) = (rng.range(0.0, 2.0 * PI), rng.range(0.0, 1.0).sqrt() * 3.4);
            let (x, z) = (tx + a.cos() * d, tz + a.sin() * d);
            let kind = if rng.chance(0.15) { 1 } else { 0 };
            let col = if kind == 1 {
                bark_cols[rng.index(3)]
            } else {
                leaf_cols[rng.index(6)]
            };
            v.push(litter_piece(
                kind,
                x,
                z,
                rng.range(0.0, PI),
                rng.range(0.8, 1.4),
                col,
            ));
        }
    }
    v
}

/// Little things lying about that tell a story (step 2c): a cricket set, a dog bowl, thongs by the
/// back door, a washing basket (and, in Cheeky mode, `grog_litter`). Visual only; kept off the
/// paths.
fn clutter(_rng: &mut Rng) -> Vec<Part> {
    let mut v = Vec::new();
    // cricket stumps and a bat, left leaning
    let (cx, cz) = (17.0f32, 10.0f32);
    for dx in [-0.11f32, 0.0, 0.11] {
        v.push(
            cyl(0.016, 0.016, 0.72, 6, matt(0xd8c08a), cx + dx, 0.36, cz).turn(
                0.0,
                0.0,
                if dx == 0.0 { 0.0 } else { dx * 0.5 },
            ),
        );
    }
    v.push(cuboid(
        0.12,
        0.02,
        0.02,
        matt(0xb8a070),
        cx - 0.05,
        0.73,
        cz,
    ));
    v.push(cuboid(0.11, 0.5, 0.035, matt(0xcfae78), cx + 0.5, 0.2, cz + 0.2).turn(0.0, 0.4, 1.2));
    v.push(
        cyl(
            0.017,
            0.017,
            0.28,
            6,
            matt(0x2a2a2a),
            cx + 0.78,
            0.1,
            cz + 0.28,
        )
        .turn(0.0, 0.4, 1.2),
    );
    // Faded chalk creases mark out the little pitch; they are paint only, with no collision.
    for z in [cz - 0.52, cz + 0.52] {
        v.push(cuboid(
            1.65,
            0.006,
            0.028,
            matt(0xe7dfc8).no_shadow(),
            cx,
            0.009,
            z,
        ));
    }
    for x in [cx - 0.82, cx + 0.82] {
        v.push(cuboid(
            0.028,
            0.006,
            0.30,
            matt(0xe7dfc8).no_shadow(),
            x,
            0.009,
            cz - 0.52,
        ));
    }
    // the dog bowl and a bone
    v.push(cyl(
        0.19,
        0.15,
        0.08,
        14,
        matt(0xc0392b),
        -14.0,
        0.04,
        -19.5,
    ));
    v.push(cyl(
        0.14,
        0.14,
        0.01,
        14,
        matt(0x6b4a2a),
        -14.0,
        0.083,
        -19.5,
    ));
    v.push(cuboid(0.18, 0.04, 0.05, matt(0xf1eadb), -13.5, 0.025, -19.2).turn(0.0, 0.5, 0.0));
    // a pair of thongs by the back door, one kicked over
    for (k, (x, z, flip)) in [(3.6f32, -23.5f32, 0.0f32), (4.2, -23.2, 0.6)]
        .into_iter()
        .enumerate()
    {
        v.push(
            Part::new(
                Shape::Sphere {
                    r: 0.12,
                    ws: 10,
                    hs: 6,
                },
                matt([0xe8443a, 0x2f8ee8][k]),
            )
            .at(x, 0.012, z)
            .stretch(1.0, 0.1, 2.1)
            .turn(0.0, 0.3 + flip, 0.0),
        );
    }
    // a washing basket on its side near the hoist, with a sock beside it
    v.push(cyl(0.26, 0.22, 0.34, 12, matt(0x3fa9a0), 2.6, 0.2, 6.2).turn(HALF_PI, 0.6, 0.0));
    v.push(cuboid(0.12, 0.02, 0.07, matt(0xf1f1ee), 3.2, 0.012, 6.6).turn(0.0, 0.8, 0.0));
    v
}

/// A one-off, fence-mounted backyard cricket scoreboard: timber frame, chalk paint and
/// sun-faded hardware. It is scenery only and sits outside the normal run of play.
fn cricket_scoreboard() -> Vec<Part> {
    let timber = matt(0x806044).material(Tex::Wood, 1.4);
    let metal = matt(0x8d9189).material(Tex::Metal, 1.0);
    let (x, y, z) = (40.32f32, 2.70f32, 10.0f32);
    let yaw = -HALF_PI; // the written face looks back into the yard
    let mut v = vec![
        cuboid(2.8, 1.34, 0.16, timber, x, y, z)
            .bevel(0.035)
            .weathered()
            .turn(0.0, yaw, 0.0),
        Part::new(
            Shape::Quad { w: 2.56, h: 1.10 },
            matt(0xffffff).textured(Tex::CricketBoard),
        )
        .at(40.22, y, z)
        .turn(0.0, yaw, 0.0),
    ];
    // Two bent strap hinges pin the board back to the paling fence.
    for dz in [-0.91f32, 0.91] {
        v.push(cuboid(0.08, 0.48, 0.05, metal, 40.35, 1.88, z + dz).turn(0.0, yaw, 0.0));
        v.push(orb(0.035, matt(0x665b48), 40.19, y + 0.47, z + dz));
        v.push(orb(0.035, matt(0x665b48), 40.19, y - 0.47, z + dz));
    }
    v
}

/// Empty stubbies and bottle caps in the grass (Cheeky mode only: no alcohol in family mode).
fn grog_litter(rng: &mut Rng) -> Vec<Part> {
    let mut v = Vec::new();
    for _ in 0..7 {
        let (x, z) = (rng.range(-W + 3.0, W - 3.0), rng.range(-D + 3.0, D - 3.0));
        if (POOL_X0 - 1.0..POOL_X1 + 1.0).contains(&x)
            && (POOL_Z0 - 1.0..POOL_Z1 + 1.0).contains(&z)
        {
            continue;
        }
        v.push(cyl(0.032, 0.032, 0.2, 8, matt(0x6a4a1a), x, 0.034, z).turn(
            0.0,
            rng.range(0.0, PI),
            HALF_PI,
        ));
        v.push(
            cyl(0.016, 0.016, 0.07, 6, matt(0x6a4a1a), x + 0.13, 0.03, z).turn(
                0.0,
                rng.range(0.0, PI),
                HALF_PI,
            ),
        );
        let (cx2, cz2) = (x + rng.range(-1.0, 1.0), z + rng.range(-1.0, 1.0));
        v.push(cyl(0.017, 0.017, 0.006, 8, matt(0xc9ced3), cx2, 0.004, cz2));
    }
    v
}

/// The red sauce bottle and the yellow mustard bottle, standing on the outdoor table (step 2c).
fn table_bottles() -> Vec<Part> {
    let mut v = Vec::new();
    for (x, z, body, cap) in [
        (6.55f32, -16.2f32, 0xd6291e_u32, 0xf4f1e8_u32),
        (6.8, -16.35, 0xf4c20d, 0xd6291e),
    ] {
        v.push(cyl(0.04, 0.045, 0.17, 10, matt(body), x, 0.885, z));
        v.push(cyl(0.017, 0.04, 0.05, 10, matt(body), x, 0.995, z));
        v.push(cyl(0.012, 0.014, 0.035, 8, matt(cap), x, 1.035, z));
        v.push(
            cyl(0.041, 0.041, 0.07, 10, matt(0xfaf6e6), x, 0.885, z + 0.003).stretch(1.0, 1.0, 1.0),
        );
    }
    // A pair of old barbecue tongs left beside the sauces on the picnic table.
    let steel = matt(0x777f82).material(Tex::Metal, 1.2);
    let grip = matt(0x8e563b).material(Tex::Wood, 1.4);
    for side in [-1.0f32, 1.0] {
        v.push(rod(
            V3::new(6.15 + side * 0.04, 0.84, -16.92),
            V3::new(6.48 + side * 0.10, 0.85, -16.62),
            0.018,
            steel,
        ));
        v.push(rod(
            V3::new(6.15 + side * 0.04, 0.84, -16.92),
            V3::new(6.00 + side * 0.06, 0.85, -17.05),
            0.032,
            grip,
        ));
    }
    v.push(rod(
        V3::new(6.56, 0.85, -16.54),
        V3::new(6.64, 0.85, -16.48),
        0.02,
        steel,
    ));
    v
}

/// The house in the step 2c look: faded cream paint, a roofline that is a little uneven, and a
/// veranda whose roof sags in the middle.
fn rain_tank_and_ladder(polished: bool) -> Vec<Part> {
    let mut v = Vec::new();
    let metal = |colour| {
        let s = matt(colour);
        if polished {
            s.material(Tex::Metal, 1.35)
        } else {
            s
        }
    };
    let tank = metal(0x9eafa3);
    let zinc = metal(0x858d89);
    let dark = matt(0x56645e);
    let body = cyl(
        TANK_RADIUS,
        TANK_RADIUS,
        TANK_BODY_HEIGHT,
        24,
        tank,
        TANK_X,
        TANK_BODY_HEIGHT * 0.5,
        TANK_Z,
    )
    .bevel(0.07);
    v.push(if polished { body.weathered() } else { body });
    v.push(
        cyl(
            1.35,
            1.35,
            0.10,
            24,
            metal(0x87958c),
            TANK_X,
            TANK_BODY_HEIGHT + 0.05,
            TANK_Z,
        )
        .bevel(0.035),
    );
    // Folded horizontal seams, a slightly raised lid lip, and the outlet on the exposed east face.
    for y in [0.28f32, 0.72, 1.36, 2.02, 2.70, 3.22, 3.46] {
        v.push(
            torus(1.29, 0.023, 6, 24, 2.0 * PI, zinc)
                .at(TANK_X, y, TANK_Z)
                .turn(HALF_PI, 0.0, 0.0),
        );
    }
    v.push(rod(
        V3::new(TANK_X + 1.26, 0.50, TANK_Z),
        V3::new(TANK_X + 1.58, 0.50, TANK_Z),
        0.07,
        zinc,
    ));
    v.push(rod(
        V3::new(TANK_X + 1.58, 0.50, TANK_Z),
        V3::new(TANK_X + 1.58, 0.50, TANK_Z + 0.23),
        0.07,
        zinc,
    ));
    v.push(cyl(
        0.04,
        0.04,
        0.12,
        8,
        metal(0xb28d55),
        TANK_X + 1.58,
        0.62,
        TANK_Z + 0.12,
    ));
    // Subtle rain streaks and a little faded inspection plate make the tank look used, not new.
    for (x, y, h) in [
        (-0.44f32, 2.64f32, 0.38f32),
        (0.28, 2.35, 0.24),
        (0.52, 1.72, 0.31),
    ] {
        v.push(cuboid(
            0.035,
            h,
            0.008,
            matt(0x765947).no_shadow(),
            TANK_X + x,
            y - h * 0.5,
            TANK_Z + 1.26,
        ));
    }
    v.push(cuboid(
        0.45,
        0.25,
        0.035,
        matt(0xddd1ae),
        TANK_X - 0.52,
        2.88,
        TANK_Z + 1.27,
    ));
    v.push(cuboid(
        0.27,
        0.035,
        0.045,
        matt(0x557469),
        TANK_X - 0.52,
        2.90,
        TANK_Z + 1.30,
    ));

    // A steep but walkable set of ladder rungs: the narrow sloped support follows these rails,
    // so normal movement walks up it and lands on the tank's circular lid.
    let (bottom_z, top_z) = (TANK_LADDER_BOTTOM_Z, TANK_LADDER_TOP_Z);
    let rail_y = 0.08;
    for side in [-0.46f32, 0.46] {
        v.push(rod(
            V3::new(TANK_X + side, rail_y, bottom_z),
            V3::new(TANK_X + side, TANK_TOP + 0.03, top_z),
            0.045,
            zinc,
        ));
    }
    for i in 1..=11 {
        let t = i as f32 / 12.0;
        let z = bottom_z + (top_z - bottom_z) * t;
        let y = rail_y + (TANK_TOP - rail_y) * t;
        v.push(cuboid(0.91, 0.055, 0.075, zinc, TANK_X, y, z).bevel(0.012));
        if i == 3 || i == 7 || i == 11 {
            for side in [-0.46f32, 0.46] {
                v.push(cuboid(
                    0.055,
                    0.045,
                    0.09,
                    dark,
                    TANK_X + side,
                    y,
                    z + 0.035,
                ));
            }
        }
    }
    // The top pair of hooks bolts the ladder to the tank rim.
    for side in [-0.46f32, 0.46] {
        v.push(rod(
            V3::new(TANK_X + side, TANK_TOP + 0.04, top_z),
            V3::new(TANK_X + side, TANK_TOP + 0.04, TANK_Z + 1.43),
            0.035,
            zinc,
        ));
    }
    v
}

fn house_styled() -> Vec<Part> {
    let roof = matt(0xfffaf2)
        .textured(Tex::PostcardRoof)
        .repeating(5.0, 1.0);
    let mut v = vec![
        cuboid(
            HOUSE_X_HALF * 2.0,
            HOUSE_HEIGHT,
            HOUSE_DEPTH,
            matt(0xffffff)
                .textured(Tex::PostcardSiding)
                .repeating(6.0, 2.0),
            0.0,
            HOUSE_HEIGHT * 0.5,
            HOUSE_Z_CENTRE,
        ),
        // two roof slabs, one a hair lower and tilted so the ridge is not dead straight
        cuboid(41.0, 0.16, 4.9, roof, 0.0, 5.62, -27.4).turn(0.445, 0.0, 0.006),
        cuboid(41.0, 0.16, 4.9, shade_surface(roof, 0.94), 0.0, 5.62, -31.6)
            .turn(-0.445, 0.0, -0.004),
    ];
    // Enamel sign fixed to the weatherboards above the centre of the verandah.
    let sign_z = HOUSE_Z_CENTRE + HOUSE_DEPTH * 0.5;
    v.push(cuboid(8.6, 1.16, 0.10, matt(0x67442d), 0.0, 3.57, sign_z + 0.06));
    v.push(Part::new(
        Shape::Quad { w: 8.4, h: 1.05 },
        matt(0xffffff).textured(Tex::PostcardBbq).unlit().no_shadow(),
    ).at(0.0, 3.57, sign_z + 0.12));
    // A modest ridge cap and rolled Colorbond gutters make the roof read as a built roof,
    // while staying entirely above/behind the existing playable yard and collision shapes.
    let galv = matt(0x858e8c).material(Tex::Metal, 1.3);
    v.push(cuboid(
        41.2,
        0.12,
        0.22,
        matt(0x46766c),
        0.0,
        5.78,
        -29.5,
    ));
    for z in [-24.96f32, -34.04] {
        v.push(cuboid(40.8, 0.11, 0.16, galv, 0.0, 4.34, z));
        // short brackets, regularly spaced but not over-detailed at game distance
        for x in (-18..=18).step_by(6) {
            v.push(cuboid(
                0.055,
                0.12,
                0.20,
                matt(0x6f7775).material(Tex::Metal, 1.2),
                x as f32,
                4.25,
                z,
            ));
        }
    }
    // Subtle oxidation streaks on the accessible rear roof edge help the metal feel used,
    // without changing its profile or the walkable collision surface.
    let rust = matt(0x875744).see_through(0.38).no_shadow();
    for x in [-13.8f32, -4.1, 7.7, 15.2] {
        v.push(cuboid(0.045, 0.31, 0.012, rust, x, 4.18, -25.02).turn(0.0, 0.0, 0.045));
    }
    // Downpipes hug the gable ends. The last elbow points away from the weatherboards.
    for (x, side) in [(-19.62f32, -1.0f32), (19.62, 1.0)] {
        v.push(cuboid(0.11, 3.95, 0.11, galv, x, 2.32, -24.98));
        v.push(rod(
            V3::new(x, 0.38, -24.98),
            V3::new(x + side * 0.20, 0.28, -24.98),
            0.055,
            galv,
        ));
        for y in [0.8f32, 2.0, 3.25] {
            v.push(cuboid(
                0.17,
                0.045,
                0.15,
                matt(0x737b79).material(Tex::Metal, 1.2),
                x,
                y,
                -24.98,
            ));
        }
    }
    // A slim sill drip and dark reveal give the existing windows a little depth.
    for x in [-15.0f32, -9.0, -4.0, 8.0, 13.5] {
        v.push(cuboid(1.78, 0.08, 0.18, matt(0xd1c4a7), x, 1.70, -25.43));
        v.push(cuboid(
            0.025,
            0.54,
            0.006,
            matt(0x9b8667).no_shadow(),
            x + 0.62,
            2.18,
            -25.425,
        ));
    }
    for (i, x) in [-15.0f32, -9.0, -4.0, 8.0, 13.5].into_iter().enumerate() {
        let wob = ((i * 3 % 5) as f32 - 2.0) * 0.012;
        v.push(cuboid(1.9, 1.5, 0.06, matt(0x477e76), x, 2.5, -25.47).turn(0.0, 0.0, wob));
        v.push(cuboid(1.6, 1.2, 0.08, matt(0x2d4b66), x, 2.5, -25.44).turn(0.0, 0.0, wob));
    }
    v.push(cuboid(1.1, 2.2, 0.08, matt(0x7a4b2e), 3.0, 1.1, -25.44));
    // the flyscreen door over it
    v.push(cuboid(1.2, 2.3, 0.03, matt(0x9aa09c), 3.0, 1.15, -25.38));
    v.push(cuboid(
        1.0,
        2.1,
        0.01,
        matt(0xdfe6e3).see_through(0.3).both_sides(),
        3.0,
        1.15,
        -25.36,
    ));
    // the veranda: posts and a roof that sags in the middle (five stretches, the middle lowest)
    let (vz, vd) = (-24.8f32, 1.5f32);
    let posts = [-17.5f32, -9.0, 0.0, 9.0, 17.5];
    for (i, x) in posts.iter().enumerate() {
        let lean = ((i * 7 % 5) as f32 - 2.0) * 0.012;
        v.push(
            cuboid(0.15, 3.0, 0.15, matt(0x466c62), *x, 1.5, vz + vd / 2.0).turn(lean, 0.0, -lean),
        );
    }
    for i in 0..4 {
        let (x0, x1) = (posts[i], posts[i + 1]);
        let sag = |x: f32| 3.05 - 0.28 * (1.0 - (x / 18.0).powi(2)).max(0.0);
        let (y0, y1) = (sag(x0), sag(x1));
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let ang = ((y1 - y0) / (x1 - x0)).atan();
        v.push(
            cuboid(
                len + 0.1,
                0.1,
                vd + 0.2,
                matt(0xf2d9a2),
                mx,
                my,
                vz + vd / 2.0,
            )
            .turn(0.0, 0.0, ang),
        );
        v.push(
            cuboid(
                len + 0.1,
                0.05,
                vd + 0.25,
                roof,
                mx,
                my + 0.08,
                vz + vd / 2.0,
            )
            .turn(0.12, 0.0, ang),
        );
    }
    // Broad readable trims; no fine noise or new texture assets.
    for z in [-25.42, -33.58] {
        v.push(cuboid(40.4, 0.20, 0.14, matt(0xf4e4c6), 0.0, 4.55, z));
    }
    for x in [-19.9, 19.9] {
        v.push(cuboid(0.16, 4.5, 0.16, matt(0xe6d2aa), x, 2.25, -25.43));
    }
    // A low painted footing, meter box and a small louvred vent give the wall a few practical
    // details without introducing new collision or changing the house footprint.
    v.push(cuboid(
        39.8,
        0.20,
        0.24,
        matt(0xbeb39d).material(Tex::Concrete, 0.8),
        0.0,
        0.10,
        -25.49,
    ));
    v.push(cuboid(
        0.56,
        0.76,
        0.11,
        matt(0xddd9c9).material(Tex::Metal, 1.8),
        5.35,
        1.18,
        -25.43,
    ));
    v.push(cuboid(
        0.42,
        0.60,
        0.025,
        matt(0xc9c8b9),
        5.35,
        1.18,
        -25.36,
    ));
    v.push(cuboid(0.10, 0.10, 0.02, matt(0x587667), 5.35, 1.27, -25.34));
    for y in [0.95f32, 1.02, 1.09] {
        v.push(cuboid(0.25, 0.018, 0.02, matt(0x777b72), -18.0, y, -25.36));
    }
    for x in [-15.0, -9.0, -4.0, 8.0, 13.5] {
        v.push(cuboid(0.065, 1.22, 0.04, matt(0xf8eddb), x, 2.5, -25.37));
        v.push(cuboid(1.65, 0.065, 0.04, matt(0xf8eddb), x, 2.5, -25.37));
        v.push(cuboid(2.02, 0.12, 0.20, matt(0xd6c29b), x, 1.72, -25.39));
    }
    // A couple of dusty rain runs and chipped paint below the sills break up the long wall.
    // They are deliberately low contrast and sit on the decorative face of the house.
    for (x, h, c) in [
        (-14.62f32, 0.25f32, 0xb9ae99u32),
        (-14.48, 0.16, 0xd2c6b0),
        (-8.72, 0.20, 0xbdb29e),
        (8.36, 0.28, 0xc7baa2),
        (13.04, 0.18, 0xb8aa91),
    ] {
        v.push(cuboid(
            0.035,
            h,
            0.006,
            matt(c).no_shadow(),
            x,
            1.53 - h * 0.5,
            -25.535,
        ));
    }
    // Two small Colorbond whirlybirds make the roofline read as an inhabited Australian home.
    let zinc = matt(0xa6aaa4).material(Tex::Metal, 1.2);
    for (x, z, y) in [(-16.0f32, -29.5f32, 6.1f32), (15.0, -29.5, 6.0)] {
        v.push(cyl(0.045, 0.055, 0.50, 8, zinc, x, y - 0.25, z));
        v.push(
            torus(0.28, 0.025, 8, 16, 2.0 * PI, zinc)
                .at(x, y, z)
                .turn(HALF_PI, 0.0, 0.0),
        );
        v.push(
            Part::new(
                Shape::Sphere {
                    r: 0.20,
                    ws: 10,
                    hs: 6,
                },
                zinc,
            )
            .at(x, y + 0.08, z)
            .stretch(1.0, 0.55, 1.0),
        );
        for a in 0..6 {
            let ang = a as f32 * PI / 3.0;
            v.push(
                cuboid(
                    0.25,
                    0.018,
                    0.055,
                    shade_surface(zinc, 0.90),
                    x + ang.cos() * 0.13,
                    y + 0.06,
                    z + ang.sin() * 0.13,
                )
                .turn(0.0, -ang, 0.0),
            );
        }
    }
    v.extend(rain_tank_and_ladder(true));
    v
}

fn shade_surface(s: Surface, k: f32) -> Surface {
    let mut s = s;
    s.color = looks::shade(s.color, k);
    s
}

/// A chunky, sun-faded plastic chair (the step 2c look): thick legs that splay a little, a
/// slatted back, chunky arms, a tilt and a bent leg that differ for every `i`.
pub fn chair_styled(i: usize) -> Vec<Part> {
    let fades = [0x5f8fcf, 0x6d97d2, 0x5784c4, 0x7aa0d6];
    let fab = matt(fades[i % 4]).material(Tex::Plastic, 2.5);
    let frame = matt(0xb8bdc0).material(Tex::Plastic, 3.0);
    let dark = matt(0x8c9296);
    let f = (i % 5) as f32;
    let mut v = vec![
        // seat, with a thick front lip
        cuboid(0.56, 0.07, 0.52, fab, 0.0, 0.44, 0.0),
        cuboid(0.56, 0.1, 0.06, fab, 0.0, 0.43, 0.26),
    ];
    // a back made of three fat slats, leaning back
    for k in 0..3 {
        v.push(
            cuboid(
                0.52,
                0.12,
                0.04,
                fab,
                0.0,
                0.62 + k as f32 * 0.15,
                -0.25 - k as f32 * 0.025,
            )
            .turn(-0.2, 0.0, 0.0),
        );
    }
    for x in [-0.25f32, 0.25] {
        v.push(cuboid(0.05, 0.5, 0.05, frame, x, 0.7, -0.27).turn(-0.2, 0.0, 0.0));
        // chunky arm rests
        v.push(cuboid(0.07, 0.05, 0.4, frame, x * 1.12, 0.62, 0.0));
        v.push(cuboid(0.05, 0.2, 0.05, frame, x * 1.12, 0.52, 0.17));
    }
    // fat legs, splayed outwards; one of them is a little bent, differently on each chair
    for (n, (x, z)) in [(-0.24f32, -0.2f32), (0.24, -0.2), (-0.24, 0.2), (0.24, 0.2)]
        .into_iter()
        .enumerate()
    {
        let bend = if n == (i % 4) { 0.05 + f * 0.01 } else { 0.0 };
        v.push(
            cyl(0.032, 0.04, 0.44, 8, frame, x * 1.08, 0.22, z * 1.1).turn(
                z * 0.12 + bend,
                0.0,
                -x * 0.14,
            ),
        );
        v.push(cyl(0.045, 0.045, 0.03, 8, dark, x * 1.15, 0.015, z * 1.2));
    }
    // a bit of grime where the seat meets the back
    v.push(cuboid(0.4, 0.012, 0.1, matt(0x6f7f8a), 0.0, 0.482, -0.2));
    // each chair sits a little crooked
    let tilt = ((i * 7 % 9) as f32 - 4.0) * 0.007;
    looks::mark_hero(place(
        v,
        V3::ZERO,
        Quat::from_euler_xyz(tilt, 0.0, -tilt * 1.4),
        1.0,
    ))
}

/// The outdoor table (the step 2c look): fat warped timber planks running its length in slightly
/// different browns, wood grain, nail heads, beer rings, a spill, chunky splayed legs and a
/// stretcher. The top is at 0.8 m, like the old table, so its collider still fits.
fn table_styled() -> Vec<Part> {
    let (tx, tz) = (6.0f32, -16.5f32);
    let woods = [0xb98a52u32, 0xc79a61, 0xb08048, 0xcfa56d, 0xbd8f58];
    let wood = |c: u32| matt(c).material(Tex::Wood, 1.3);
    let mut v = Vec::new();
    for (k, c) in woods.iter().enumerate() {
        let warp = ((k * 5 % 7) as f32 - 3.0) * 0.004;
        let z = tz - 0.4 + k as f32 * 0.2;
        v.push(cuboid(2.0, 0.1, 0.192, wood(*c), tx, 0.75 + warp, z).turn(
            warp * 3.0,
            warp * 1.5,
            0.0,
        ));
        // the planks end a little uneven, with darker end grain
        v.push(cuboid(
            0.05,
            0.1,
            0.192,
            wood(looks::shade(*c, 0.78)),
            tx + 1.0 + warp * 4.0,
            0.75 + warp,
            z,
        ));
    }
    // battens under the top (across it), with a nail head in every plank over them
    for x in [-0.7f32, 0.7] {
        v.push(cuboid(0.1, 0.07, 0.95, wood(0x7a5a38), tx + x, 0.66, tz));
        for k in 0..5 {
            v.push(cyl(
                0.013,
                0.013,
                0.006,
                6,
                matt(0x2b2b2b),
                tx + x,
                0.802,
                tz - 0.4 + k as f32 * 0.2 + 0.03,
            ));
        }
    }
    // beer rings and a spill on the top
    for (x, z) in [(-0.5f32, 0.1f32), (0.3, -0.25), (0.62, 0.3)] {
        v.push(
            torus(0.045, 0.004, 4, 16, 2.0 * PI, matt(0x7b5a33))
                .at(tx + x, 0.803, tz + z)
                .turn(HALF_PI, 0.0, 0.0),
        );
    }
    v.push(
        Part::new(Shape::Disc { r: 0.12, seg: 12 }, matt(0x9a7442))
            .at(tx - 0.2, 0.803, tz - 0.3)
            .turn(-HALF_PI, 0.0, 0.0)
            .stretch(1.6, 1.0, 1.0),
    );
    // chunky legs splayed outwards, and a stretcher between the long sides
    for (a, b) in [(-0.9f32, -0.4f32), (0.9, -0.4), (-0.9, 0.4), (0.9, 0.4)] {
        v.push(
            cuboid(0.12, 0.72, 0.12, wood(0x8a6538), tx + a, 0.36, tz + b).turn(
                b * 0.1,
                0.0,
                -a * 0.06,
            ),
        );
    }
    v.push(cuboid(1.8, 0.07, 0.07, wood(0x7a5a38), tx, 0.22, tz - 0.4));
    v.push(cuboid(1.8, 0.07, 0.07, wood(0x7a5a38), tx, 0.2, tz + 0.4));
    v
}

/// Step 2c: give the plain parts a surface texture by what they look like: browns become timber
/// and mid greys become worn metal. Parts that already have a picture, glow, are see-through or
/// unlit are left alone, and so is anything very dark or very light (tyres, paint, signs).
pub fn texture_pass(parts: Vec<Part>) -> Vec<Part> {
    parts
        .into_iter()
        .map(|mut p| {
            let sf = &mut p.surface;
            if sf.tex.is_some() || sf.unlit || sf.additive || sf.alpha < 1.0 || sf.emissive != 0 {
                return p;
            }
            let ch = |s: u32| ((sf.color >> s) & 0xff) as i32;
            let (r, g, b) = (ch(16), ch(8), ch(0));
            let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
            let brown = r > g
                && g > b
                && r - b > 30
                && (0x50..0xe8).contains(&mx)
                && (mx - mn) * 10 < mx * 7;
            let grey = mx - mn < 16 && (0x70..0xe0).contains(&mx);
            if brown {
                sf.tex = Some(Tex::Wood);
                sf.uv_per_m = 1.4;
            } else if grey {
                sf.tex = Some(Tex::Metal);
                sf.uv_per_m = 1.2;
            }
            p
        })
        .collect()
}

/// The BBQ (the step 2c look): chunky and cartoony, with oversized wheels, a big rounded hood,
/// stubby knobs and a slightly crooked stance, and lots of wear on the surface: grease, burn
/// marks, bolts and a bit of rust. Same footprint as the old one (the collider is unchanged) and
/// the same cooking surface height (1.23 m), so the food still sits right.
fn bbq_styled() -> Vec<Part> {
    // Dazza cooks from the north side (the fence side), so the knobs, the hood handle and the
    // open side face him: the whole thing is built facing the yard and turned half way round
    let (bx, bz) = (-6.0f32, -18.0f32);
    let v = place(
        bbq_styled_facing_yard(),
        V3::new(-bx, 0.0, -bz),
        Quat::IDENTITY,
        1.0,
    );
    place(v, V3::new(bx, 0.0, bz), turn_y(PI), 1.0)
}

fn bbq_styled_facing_yard() -> Vec<Part> {
    let silver = matt(0xb4bcc0).material(Tex::Metal, 1.5);
    let steel = matt(0x8a9298).material(Tex::Metal, 1.5);
    let dark = matt(0x2a2d31).material(Tex::Metal, 1.5);
    let red = matt(0xa23929).material(Tex::Metal, 1.2);
    let (bx, bz) = (-6.0f32, -18.0f32);
    let mut v = vec![
        // cabinet and shelf
        cuboid(1.3, 0.62, 0.62, silver, bx, 0.5, bz),
        cuboid(1.18, 0.05, 0.5, dark, bx, 0.3, bz),
        // the firebox the plate sits on, a little wider at the top
        cuboid(1.42, 0.34, 0.72, steel, bx, 0.98, bz),
        cuboid(1.5, 0.08, 0.78, dark, bx, 1.19, bz),
        // the side tray, a bit too short on one side
        cuboid(0.5, 0.05, 0.46, dark, bx + 0.98, 0.9, bz + 0.02),
        cuboid(0.05, 0.4, 0.05, steel, bx + 1.18, 0.7, bz + 0.2),
        // the gas bottle, with a valve and a stripe
        cyl(0.16, 0.16, 0.55, 12, matt(0xd9dfe0), -7.05, 0.28, -18.0),
        cyl(0.07, 0.07, 0.05, 8, matt(0xb33a2c), -7.05, 0.58, -18.0),
        cyl(0.165, 0.165, 0.06, 12, matt(0x4a7fc0), -7.05, 0.32, -18.0),
    ];
    // stubby legs
    for (x, z) in [
        (-0.55f32, -0.25f32),
        (0.55, -0.25),
        (-0.55, 0.25),
        (0.55, 0.25),
    ] {
        v.push(cyl(0.05, 0.065, 0.22, 8, steel, bx + x, 0.12, bz + z));
    }
    // oversized wheels at the back (one a touch bigger: nothing is exactly even)
    for (sx, r) in [(-1.0f32, 0.26f32), (1.0, 0.24)] {
        v.push(
            cyl(r, r, 0.1, 16, matt(0x1b1c1e), bx + sx * 0.7, r, bz - 0.3).turn(0.0, 0.0, HALF_PI),
        );
        v.push(
            cyl(
                r * 0.5,
                r * 0.5,
                0.115,
                10,
                steel,
                bx + sx * 0.7,
                r,
                bz - 0.3,
            )
            .turn(0.0, 0.0, HALF_PI),
        );
        v.push(cyl(0.03, 0.03, 0.13, 6, dark, bx + sx * 0.7, r, bz - 0.3).turn(0.0, 0.0, HALF_PI));
    }
    // Individual steel bars sit just above the plate and just below the resting food.
    for z in [-0.28f32, -0.13, 0.02, 0.17, 0.29] {
        v.push(rod(
            V3::new(bx - 0.61, 1.216, bz + z),
            V3::new(bx + 0.61, 1.216, bz + z),
            0.022,
            silver,
        ));
    }
    // The rounded lid sits further back and higher so the grate remains visible beneath it.
    let hood_z = bz - 0.55;
    v.push(
        Part::new(
            Shape::Capsule {
                r: 0.34,
                len: 1.0,
                cap: 6,
                radial: 12,
            },
            red,
        )
        .at(bx + 0.03, 1.62, hood_z)
        .turn(0.0, 0.0, HALF_PI)
        .stretch(1.0, 1.0, 0.8),
    );
    // Raised enamel thermometer on the side visible from the yard. Layer the face
    // just beyond the curved hood so the needle stays legible from the approach.
    let face_z = hood_z - 0.29;
    for (radius, depth, surface, z) in [
        (0.145, 0.065, dark, face_z + 0.021),
        (0.121, 0.014, matt(0xffedc8), face_z - 0.016),
    ] {
        v.push(cyl(radius, radius, depth, 20, surface, bx, 1.64, z).turn(HALF_PI, 0.0, 0.0));
    }
    let ink_z = face_z - 0.028;
    for angle in [-1.14_f32, 0.0, 1.14] {
        let tick = |r: f32| V3::new(bx + r * angle.sin(), 1.64 + r * angle.cos(), ink_z);
        v.push(rod(tick(0.075), tick(0.101), 0.009, dark));
    }
    v.push(rod(
        V3::new(bx, 1.62, ink_z),
        V3::new(bx - 0.052, 1.692, ink_z),
        0.012,
        red,
    ));
    // Two compact hinges make the raised lid read as attached to the firebox.
    for x in [-0.48f32, 0.48] {
        v.push(cyl(0.055, 0.055, 0.16, 10, steel, bx + x, 1.31, bz - 0.34).turn(0.0, 0.0, HALF_PI));
        v.push(cyl(0.023, 0.023, 0.19, 8, dark, bx + x, 1.31, bz - 0.34).turn(0.0, 0.0, HALF_PI));
        v.push(rod(
            V3::new(bx + x, 1.34, bz - 0.34),
            V3::new(bx + x, 1.70, hood_z),
            0.035,
            dark,
        ));
    }
    // A straight steel grip and short standoffs read clearly against the red hood.
    for x in [-0.20f32, 0.20] {
        v.push(rod(
            V3::new(bx + x, 1.76, bz - 0.25),
            V3::new(bx + x, 1.86, bz - 0.20),
            0.028,
            steel,
        ));
    }
    v.push(rod(
        V3::new(bx - 0.25, 1.86, bz - 0.20),
        V3::new(bx + 0.25, 1.86, bz - 0.20),
        0.042,
        dark,
    ));
    // Five shallow black slots sit on the lid's crown as simple heat vents.
    for x in [-0.25f32, -0.13, 0.0, 0.13, 0.25] {
        v.push(cuboid(0.11, 0.02, 0.04, dark, bx + x, 1.965, hood_z));
    }
    v.push(cyl(0.05, 0.05, 0.06, 8, steel, bx - 0.66, 1.4, bz - 0.4).turn(0.0, 0.0, HALF_PI));
    v.push(cyl(0.05, 0.05, 0.06, 8, steel, bx + 0.7, 1.4, bz - 0.4).turn(0.0, 0.0, HALF_PI));
    // stubby control knobs on the front, each a little different
    for (k, x) in [-0.42f32, -0.12, 0.18, 0.46].into_iter().enumerate() {
        v.push(
            cyl(
                0.065,
                0.075,
                0.09,
                10,
                red,
                bx + x,
                0.66 + (k as f32 - 1.5) * 0.008,
                bz + 0.34,
            )
            .turn(HALF_PI, 0.0, k as f32 * 0.4),
        );
        v.push(cuboid(0.012, 0.045, 0.012, dark, bx + x, 0.66, bz + 0.395));
    }
    // wear: grease and burn marks on the plate, heat staining on the firebox, bolts and rust
    for (x, z, w, d, c) in [
        (-0.45f32, 0.12f32, 0.35f32, 0.2f32, 0x4b3a22u32),
        (0.2, -0.15, 0.5, 0.26, 0x3b2f1c),
        (0.55, 0.2, 0.22, 0.18, 0x15110c),
        (-0.15, 0.25, 0.18, 0.1, 0x0c0a08),
    ] {
        v.push(cuboid(w, 0.004, d, matt(c), bx + x, 1.234, bz + z));
    }
    v.push(cuboid(1.3, 0.2, 0.012, matt(0x57493a), bx, 1.0, bz + 0.364)); // heat stain
    for (x, y) in [(-0.6f32, 0.26f32), (0.6, 0.26), (-0.6, 0.74), (0.6, 0.74)] {
        v.push(
            cyl(
                0.022,
                0.022,
                0.015,
                6,
                matt(0x6d747a),
                bx + x,
                y,
                bz + 0.315,
            )
            .turn(HALF_PI, 0.0, 0.0),
        );
    }
    for (x, y, w) in [
        (-0.5f32, 0.22f32, 0.22f32),
        (0.35, 0.2, 0.3),
        (0.58, 0.55, 0.12),
    ] {
        v.push(cuboid(w, 0.1, 0.012, matt(0x9a5a2a), bx + x, y, bz + 0.318)); // rust
    }
    // Old, sun-faded maker and service stickers on the cabinet front; little worn marks
    // suggest labels without adding new readable text to the yard.
    v.push(cuboid(
        0.22,
        0.13,
        0.008,
        matt(0xcbbd91),
        bx - 0.39,
        0.55,
        bz + 0.326,
    ));
    v.push(cuboid(
        0.16,
        0.11,
        0.008,
        matt(0x9eafa1),
        bx + 0.42,
        0.55,
        bz + 0.326,
    ));
    v.push(cuboid(
        0.12,
        0.012,
        0.004,
        matt(0x82775c),
        bx - 0.39,
        0.57,
        bz + 0.333,
    ));
    v.push(cuboid(
        0.075,
        0.009,
        0.004,
        matt(0x82775c),
        bx - 0.39,
        0.54,
        bz + 0.333,
    ));
    v.push(cuboid(
        0.085,
        0.009,
        0.004,
        matt(0x64746b),
        bx + 0.42,
        0.56,
        bz + 0.333,
    ));
    // Cooked-on sauce and grease have run down the lip below the grill plate.
    for (x, h, c) in [
        (-0.22f32, 0.045f32, 0x553322),
        (0.27, 0.07, 0x704126),
        (0.5, 0.035, 0x47301f),
    ] {
        v.push(cuboid(
            0.025,
            h,
            0.006,
            matt(c),
            bx + x,
            1.105 - h * 0.5,
            bz + 0.367,
        ));
    }
    // weld seam down the middle of the cabinet
    v.push(cuboid(
        0.02,
        0.6,
        0.012,
        matt(0x7e868b),
        bx + 0.1,
        0.5,
        bz + 0.316,
    ));
    v
}

/// A magpie, absurdly big-headed, built in two pieces so the head can turn to watch you. The body
/// stands on the origin (its feet at y = 0) facing +z; the head hangs on `neck`.
pub struct MagpieModel {
    pub body: Vec<Part>,
    pub head: Vec<Part>,
    pub neck: V3,
}

pub fn magpie() -> MagpieModel {
    // not pure black: a deep blue-black with a glossy sheen, so the shape reads in shadow
    let black = Surface::shiny(0x262b35, 0x7a8494, 28.0);
    let white = matt(0xf6f6f0);
    let beak = matt(0xdcdcd0);
    let mut body = vec![
        orb(0.15, black, 0.0, 0.22, 0.0).stretch(1.0, 0.95, 1.25),
        orb(0.13, white, 0.0, 0.33, -0.02).stretch(1.0, 0.5, 1.1),
        // the tail, with a white base
        cuboid(0.11, 0.03, 0.26, black, 0.0, 0.2, -0.27).turn(0.3, 0.0, 0.0),
        cuboid(0.12, 0.032, 0.09, white, 0.0, 0.225, -0.17).turn(0.3, 0.0, 0.0),
    ];
    for sx in [-1.0f32, 1.0] {
        body.push(orb(0.1, black, sx * 0.13, 0.25, -0.04).stretch(0.45, 0.9, 1.5));
        body.push(orb(0.045, white, sx * 0.15, 0.3, -0.06).stretch(0.4, 0.8, 1.6));
        body.push(cyl(0.012, 0.012, 0.14, 6, black, sx * 0.05, 0.07, 0.02));
        body.push(cuboid(0.05, 0.015, 0.08, black, sx * 0.05, 0.008, 0.045));
    }
    let mut head = vec![
        orb(0.2, black, 0.0, 0.12, 0.04),
        orb(0.125, white, 0.0, 0.235, -0.06).stretch(1.0, 0.42, 1.0),
        // the big beak, with a dark tip
        Part::new(
            Shape::Cone {
                r: 0.055,
                h: 0.22,
                seg: 8,
            },
            beak,
        )
        .at(0.0, 0.1, 0.25)
        .turn(HALF_PI, 0.0, 0.0),
        Part::new(
            Shape::Cone {
                r: 0.022,
                h: 0.06,
                seg: 6,
            },
            matt(0x2a2a2a),
        )
        .at(0.0, 0.1, 0.355)
        .turn(HALF_PI, 0.0, 0.0),
    ];
    for sx in [-1.0f32, 1.0] {
        head.push(orb(0.058, white, sx * 0.1, 0.17, 0.14));
        head.push(orb(0.036, matt(0x7a2e12), sx * 0.108, 0.17, 0.18));
        head.push(orb(0.019, black, sx * 0.112, 0.17, 0.2));
        head.push(orb(0.007, white, sx * 0.116 + 0.004, 0.178, 0.212));
    }
    MagpieModel {
        body: looks::mark_hero(body),
        head: looks::mark_hero(head),
        neck: V3::new(0.0, 0.36, 0.08),
    }
}

/// Where the magpies sit on the fence (x, z) and which way they face (a turn about y; they
/// start off facing into the yard).
pub const MAGPIE_SPOTS: [(f32, f32, f32); 2] = [(14.0, D + 0.05, PI), (-W - 0.05, 8.0, HALF_PI)];

pub fn chair() -> Vec<Part> {
    let fr = matt(0x2a2a2a);
    let fab = matt(0x1f6fd1);
    let mut v = vec![
        cuboid(0.52, 0.05, 0.46, fab, 0.0, 0.44, 0.0),
        cuboid(0.52, 0.52, 0.05, fab, 0.0, 0.72, -0.24).turn(-0.18, 0.0, 0.0),
    ];
    for (x, z) in [(-0.24, -0.2), (0.24, -0.2), (-0.24, 0.2), (0.24, 0.2)] {
        v.push(cyl(0.018, 0.018, 0.44, 6, fr, x, 0.22, z));
    }
    for x in [-0.28, 0.28] {
        v.push(cuboid(0.05, 0.04, 0.42, fr, x, 0.62, 0.0));
    }
    v.push(cyl(0.04, 0.04, 0.03, 10, matt(0xd63a2f), 0.28, 0.645, 0.12));
    v
}

/// The smoko pad: a flat disc that is `radius` metres across from the middle (the zone's size).
pub fn smoko_pad(radius: f32) -> Part {
    Part::new(
        Shape::Disc { r: 1.0, seg: 40 },
        matt(0xffffff)
            .textured(Tex::SmokoPad)
            .repeating(3.0, 3.0)
            .no_shadow(),
    )
    // a clear 2 cm above the lawn and its dirt patches, so they never flicker against each other
    .at(SMOKO_X, 0.02, SMOKO_Z)
    .turn(-HALF_PI, 0.0, 0.0)
    .stretch(radius, radius, 1.0)
}

/// A shaky tree: trunk plus three rough balls of leaves.
/// A tapered limb from `a` to `b`, `r0` thick at the bottom and `r1` at the top.
fn limb(a: V3, b: V3, r0: f32, r1: f32, seg: u32, s: Surface) -> Part {
    let mut p = rod(a, b, 1.0, s);
    let len = (b - a).len();
    p.shape = Shape::Cylinder {
        top: r1,
        bottom: r0,
        h: len,
        seg,
        caps: true,
    };
    p
}

/// A gum tree in the step 2c look: a pale, streaky, peeling trunk with a little bend, that forks
/// into two or three limbs reaching up and out; each limb ends in a loose crown of olive and
/// grey-green leaf clumps, a few hanging lower like drooping gum leaves. No two are the same:
/// some are tall and spindly, some short and spreading.
/// A gum tree whose leaves are dusted towards dry khaki (`dust` 0 = as normal, 1 = the far,
/// sun-baked trees out in the paddock).
fn gum_tree_dusty(rng: &mut Rng, x: f32, z: f32, dust: f32) -> Vec<Part> {
    let ironbark = rng.chance(0.34);
    let bark = matt(if ironbark { 0x66584a } else { 0xe5dbca }).material(Tex::Bark, 1.0);
    // sun-bleached gum greens: olive, sage and blue-grey, a few darker
    let leaves = [
        0x78966e_u32,
        0x91a57e,
        0x83a08a,
        0x708d65,
        0x8fa68b,
        0x617f59,
        0x9eae87,
    ];
    let tall = rng.range(0.0, 1.0);
    let h = 5.5 + tall * 4.5;
    let r = 0.2 + rng.range(0.0, 0.14);
    // Use a position-derived stream for silhouette accents so adding an occasional twin trunk
    // cannot reshuffle the yard's seeded tree positions or the rest of its scenery.
    let mut silhouette =
        Rng::new((x.to_bits() as u64).rotate_left(23) ^ z.to_bits() as u64 ^ 0xA11C_E6A1);
    let mut v = Vec::new();
    // the trunk, in two bent sections
    let lean_scale = if silhouette.chance(0.2) {
        silhouette.range(1.7, 2.2)
    } else {
        1.0
    };
    let lean = V3::new(
        silhouette.range(-0.5, 0.5) * lean_scale,
        0.0,
        silhouette.range(-0.5, 0.5) * lean_scale,
    );
    let base = V3::new(x, 0.0, z);
    let mid = V3::new(x, h * 0.35, z) + lean * 0.5;
    let fork = V3::new(x, h * 0.55, z) + lean;
    v.push(limb(base, mid, r * 1.25, r, 9, bark));
    v.push(limb(mid, fork, r, r * 0.85, 9, bark));
    // a root flare at the ground
    v.push(
        Part::new(
            Shape::Cone {
                r: r * 2.1,
                h: 0.5,
                seg: 9,
            },
            bark,
        )
        .at(x, 0.25, z),
    );
    // Dry surface roots extend from the flare into the lawn. Dark ironbark ridges and pale
    // ribbon-gum flakes read as two species from a distance without a texture-heavy asset.
    for k in 0..5 {
        let a = k as f32 * 2.0 * PI / 5.0 + silhouette.range(-0.16, 0.16);
        let end = base + V3::new(a.cos() * (0.8 + r), 0.04, a.sin() * (0.55 + r * 0.4));
        v.push(limb(base + V3::new(0.0,0.12,0.0), end, r*0.62, r*0.12, 7, bark));
    }
    // A few nearer gums split low into a second pale stem. Keep the accent wholly visual and
    // out of the far dusty tree line; the chosen positions do not affect world/gameplay data.
    if dust < 0.72 && silhouette.chance(0.16) {
        let side = if silhouette.chance(0.5) { 1.0 } else { -1.0 };
        let split_base = base + V3::new(side * r * 0.7, 0.25, 0.0);
        let split_mid = split_base + V3::new(side * 0.22, h * 0.27, -0.12);
        let split_fork = split_base + V3::new(side * 0.5, h * 0.48, -0.22);
        v.push(limb(split_base, split_mid, r * 0.82, r * 0.72, 8, bark));
        v.push(limb(split_mid, split_fork, r * 0.72, r * 0.48, 8, bark));
        for (i, color) in [0x78966e_u32, 0x91a57e, 0x708d65, 0x8fa68b, 0x617f59]
            .into_iter()
            .enumerate()
        {
            let side_offset = (i as f32 - 2.0) * 0.33;
            v.push(
                Part::new(
                    Shape::Sphere {
                        r: 0.62,
                        ws: 10,
                        hs: 6,
                    },
                    matt(mix_colour(color, 0x9ea27c, dust * 0.5)),
                )
                .at(
                    split_fork.x + side_offset,
                    split_fork.y + (i % 2) as f32 * 0.32,
                    split_fork.z + side_offset * 0.45,
                )
                .stretch(1.1, 0.66, 1.15),
            );
        }
    }
    // A rare near gum has a sparse, sun-dried crown. Its bare forks show through without
    // changing the number or placement of the yard's trees.
    let dry_crown = dust < 0.55 && silhouette.chance(0.08);
    // the limbs, and a crown on each
    let n = 2 + rng.index(2);
    let a0 = rng.range(0.0, 2.0 * PI);
    for k in 0..n {
        let a = a0 + k as f32 * 2.0 * PI / n as f32 + rng.range(-0.4, 0.4);
        let spread = rng.range(0.9, 2.2) * (1.4 - tall * 0.6);
        let top = fork + V3::new(a.cos() * spread, h * rng.range(0.38, 0.5), a.sin() * spread);
        let bend = (fork + top) * 0.5 + V3::new(a.cos() * 0.3, rng.range(-0.2, 0.2), a.sin() * 0.3);
        v.push(limb(fork, bend, r * 0.8, r * 0.55, 7, bark));
        v.push(limb(bend, top, r * 0.55, r * 0.3, 7, bark));
        // a dead twig sticking out now and then
        if rng.chance(0.35) {
            let tw = bend + V3::new(-a.sin() * 0.9, 0.6, a.cos() * 0.9);
            v.push(limb(bend, tw, r * 0.25, r * 0.08, 5, bark));
        }
        // the crown: lots of small, airy clumps spread wide (gums are sparse, not round balls),
        // darker underneath, a few hanging lower, and a couple more along the limb
        let clumps = 6 + rng.index(4);
        for c in 0..clumps {
            let s = rng.range(0.45, 0.95) * (0.85 + spread * 0.12);
            let off = V3::new(
                rng.range(-1.7, 1.7),
                rng.range(-0.5, 0.8),
                rng.range(-1.7, 1.7),
            );
            let hang = if c >= clumps - 2 {
                -rng.range(0.5, 1.2)
            } else {
                0.0
            };
            let col = leaves[rng.index(leaves.len())];
            let col = mix_colour(col, 0x9ea27c, dust * 0.5);
            let col = if dry_crown {
                mix_colour(col, 0xb69a6c, 0.34)
            } else {
                col
            };
            let col = if hang < 0.0 || off.y < -0.1 {
                looks::shade(col, 0.8)
            } else {
                col
            };
            let leaf = Part::new(
                Shape::Sphere {
                    r: s,
                    ws: 10,
                    hs: 6,
                },
                matt(col),
            )
            .at(top.x + off.x, top.y + off.y + hang, top.z + off.z)
            .stretch(
                rng.range(0.9, 1.3),
                rng.range(0.5, 0.75),
                rng.range(0.9, 1.3),
            )
            .turn(0.0, rng.range(0.0, PI), 0.0);
            if !dry_crown || c % 3 != 1 {
                v.push(leaf);
            }
        }
        for i in 0..2 {
            let t = rng.range(0.4, 0.85);
            let p = bend + (top - bend) * t;
            let col = leaves[rng.index(leaves.len())];
            let col = if dry_crown {
                mix_colour(col, 0xb69a6c, 0.34)
            } else {
                col
            };
            let leaf = Part::new(
                Shape::Sphere {
                    r: rng.range(0.35, 0.6),
                    ws: 10,
                    hs: 6,
                },
                matt(col),
            )
            .at(p.x + rng.range(-0.5, 0.5), p.y, p.z + rng.range(-0.5, 0.5))
            .stretch(1.2, 0.6, 1.2);
            if !dry_crown || i == 0 {
                v.push(leaf);
            }
        }
    }
    // A few trees carry small cream and pink gum blossoms, a restrained species cue at distance.
    if dust < 0.70 && silhouette.chance(0.34) {
        let flower = fork
            + V3::new(
                silhouette.range(-1.2, 1.2),
                h * 0.18,
                silhouette.range(-1.2, 1.2),
            );
        for cluster in 0..3 {
            let c = flower
                + V3::new(
                    (cluster as f32 - 1.0) * 0.32,
                    (cluster % 2) as f32 * 0.18,
                    (cluster as f32 - 1.0) * -0.18,
                );
            v.push(orb(
                0.065,
                matt(if cluster == 1 { 0xd88979 } else { 0xf0dfc0 }),
                c.x,
                c.y,
                c.z,
            ));
            for petal in 0..4 {
                let a = petal as f32 * HALF_PI;
                v.push(orb(
                    0.048,
                    matt(0xf2e4c9),
                    c.x + a.cos() * 0.07,
                    c.y + 0.025,
                    c.z + a.sin() * 0.07,
                ));
            }
        }
    }
    v
}

fn gum_tree(rng: &mut Rng, x: f32, z: f32) -> Vec<Part> {
    let leaf = [0x7d9460, 0x6b8656, 0x8ea46b];
    let h = rng.range(6.0, 10.0);
    let mut v = vec![cyl(0.16, 0.32, h, 7, matt(0xd8cfbf), x, h / 2.0, z)];
    for _ in 0..3 {
        let s = rng.range(1.6, 2.6);
        let c = leaf[rng.index(3)];
        let px = x + rng.range(-1.4, 1.4);
        let py = h + rng.range(-0.5, 1.5);
        let pz = z + rng.range(-1.4, 1.4);
        v.push(
            Part::new(Shape::Ico { r: s, detail: 0 }, matt(c).faceted())
                .at(px, py, pz)
                .stretch(1.0, 0.7, 1.0),
        );
    }
    v
}

fn cloud(rng: &mut Rng) -> (V3, Vec<Part>) {
    let mut puffs=Vec::new();
    let wispy=rng.chance(0.25);
    let width=rng.range(4.8,7.4);
    // One broad shaded base, with smaller sunlit towers rather than disconnected UFO discs.
    puffs.push(Part::new(Shape::Sphere{r:1.0,ws:20,hs:10},matt(0xc9d9e5).glow(0x161d25).no_shadow())
        .at(0.0,-0.5,0.0).stretch(width,if wispy {0.35}else{0.70},2.5));
    if !wispy {
        for i in 0..6 {
            let x=(i as f32-2.5)*width*0.28;
            let radius=rng.range(1.5,2.4);
            puffs.push(Part::new(Shape::Sphere{r:radius,ws:16,hs:10},matt(0xf0f0e8).glow(0x20262b).no_shadow())
                .at(x,rng.range(0.1,1.1),rng.range(-0.65,0.65)).stretch(1.0,rng.range(0.65,0.9),0.85));
        }
    }
    (V3::new(rng.range(-90.0,90.0),rng.range(34.0,48.0),rng.range(-90.0,60.0)),puffs)
}

/// The Hills Hoist: the pole is in `world`; the turning head comes back separately.
/// The Hills Hoist leans a few degrees (step 2c): tilt about the ground point under it.
pub const HOIST_LEAN: (f32, f32) = (0.06, 0.04);

/// The lean as a turn, and where the top of the pole ends up (the head sits there).
pub fn hoist_lean() -> (Quat, V3) {
    (Quat::IDENTITY, HOIST_AT)
}

fn clothesline(polished: bool) -> (Vec<Part>, Vec<Part>) {
    // rusty in the polished look
    let grey = if polished {
        matt(0x9a7a5c)
    } else {
        matt(0x9aa3a6)
    };
    let pole = vec![cyl(0.05, 0.07, 2.3, 8, grey, 0.0, 1.15, 0.0)];
    let lean = if polished {
        hoist_lean().0
    } else {
        Quat::IDENTITY
    };
    let pole = place(pole, V3::new(0.0, 0.0, HOIST_AT.z), lean, 1.0);
    let mut head = Vec::new();
    for (i, beam) in crate::yard::clothesline_beams().iter().enumerate() {
        let surface = if i < 4 {
            grey
        } else {
            matt(0xeef0ee).unlit().no_shadow()
        };
        let mut part = rod(beam.a - HOIST_AT, beam.b - HOIST_AT, beam.radius, surface);
        if i < 4 {
            if let Shape::Cylinder { ref mut seg, .. } = part.shape {
                *seg = 6;
            }
        }
        head.push(part);
    }
    if polished {
        head.extend(pegged_washing());
        return (pole, head);
    }
    for (k, c) in [0xf25c54, 0x4cc9f0, 0xffd23f, 0xffffff]
        .into_iter()
        .enumerate()
    {
        let a = k as f32 * HALF_PI;
        head.push(
            Part::new(
                Shape::Quad { w: 1.1, h: 0.85 },
                matt(c)
                    .both_sides()
                    .textured(Tex::Fabric)
                    .repeating(4.0, 3.0),
            )
            .at(a.cos() * 1.5, -0.3, -a.sin() * 1.5)
            .turn(0.0, a + HALF_PI, 0.0),
        );
    }
    (pole, head)
}

/// Each garment is built with its pinned edge at y=0, then placed on an outer cord.
fn pegged_washing() -> Vec<Part> {
    const TEE: &[(f32, f32)] = &[
        (-0.29, 0.0),
        (-0.55, -0.15),
        (-0.45, -0.35),
        (-0.31, -0.29),
        (-0.32, -0.86),
        (0.31, -0.83),
        (0.31, -0.29),
        (0.45, -0.34),
        (0.56, -0.14),
        (0.29, 0.0),
        (0.13, -0.01),
        (0.08, -0.10),
        (-0.09, -0.10),
        (-0.14, -0.01),
    ];
    const SOCK: &[(f32, f32)] = &[
        (-0.08, 0.0),
        (-0.08, -0.26),
        (-0.18, -0.32),
        (-0.20, -0.37),
        (-0.15, -0.41),
        (0.06, -0.36),
        (0.09, -0.30),
        (0.08, 0.0),
    ];
    let cloth = |colour| {
        matt(colour)
            .both_sides()
            .textured(Tex::Fabric)
            .repeating(3.0, 3.0)
    };
    let peg_wood = matt(0xdcb481).material(Tex::Wood, 3.0);
    let peg = |x: f32, tilt: f32| {
        cuboid(0.044, 0.14, 0.048, peg_wood, x, 0.014, 0.0).turn(0.0, 0.0, tilt)
    };
    let mut washing = Vec::new();
    // The last four beams form the outer square, in perimeter order.
    for (side, cord) in crate::yard::clothesline_beams()
        .rchunks_exact(4)
        .next()
        .expect("the clothesline has an outer ring")
        .iter()
        .enumerate()
    {
        let mut parts = Vec::new();
        match side {
            0 | 2 => {
                let colour = if side == 2 { 0x208c95 } else { 0xca6254 };
                // Each stripe is a section of the folded towel, visible from either side.
                let mut top = 0.0;
                for (height, tint) in [
                    (0.62, colour),
                    (0.07, 0xffe7ad),
                    (0.05, colour),
                    (0.035, 0xffe7ad),
                    (0.085, colour),
                ] {
                    parts.push(cuboid(
                        1.04,
                        height,
                        0.024,
                        cloth(tint),
                        0.0,
                        top - height * 0.5,
                        0.0,
                    ));
                    top -= height;
                }
                parts.extend([peg(-0.43, -0.09), peg(0.43, 0.12)]);
            }
            1 => {
                for (x, tilt) in [(-0.16, 0.07), (0.20, -0.12)] {
                    parts.push(
                        Part::new(Shape::Poly(SOCK), cloth(0xf4e7ce))
                            .at(x, 0.0, 0.0)
                            .turn(0.0, 0.0, tilt),
                    );
                    parts.push(peg(x, tilt));
                }
            }
            _ => {
                parts.push(Part::new(Shape::Poly(TEE), cloth(0xe7ac46)));
                parts.extend([peg(-0.26, -0.13), peg(0.26, 0.06)]);
            }
        }
        if side == 2 {
            let x = -0.94;
            let basket = matt(0xc66142).material(Tex::Plastic, 3.0);
            parts.push(torus(0.13, 0.013, 5, 12, PI, basket).at(x, -0.13, 0.0));
            parts.push(cyl(0.15, 0.115, 0.17, 12, basket, x, -0.215, 0.0));
            parts.push(cyl(0.133, 0.133, 0.005, 12, matt(0x6b392c), x, -0.128, 0.0));
            for (offset, tilt) in [(-0.065, -0.35), (0.02, 0.5), (0.08, -0.18)] {
                parts.push(
                    cuboid(0.032, 0.09, 0.032, peg_wood, x + offset, -0.13, 0.0)
                        .turn(0.0, 0.0, tilt),
                );
            }
        }
        let direction = cord.b - cord.a;
        let yaw = (-direction.z).atan2(direction.x);
        washing.extend(place(
            parts,
            (cord.a + cord.b) * 0.5 - HOIST_AT,
            turn_y(yaw),
            1.0,
        ));
    }
    washing
}

fn pool() -> Vec<Part> {
    let (pw, pd) = (POOL_X1 - POOL_X0, POOL_Z1 - POOL_Z0);
    let (pcx, pcz) = ((POOL_X0 + POOL_X1) / 2.0, (POOL_Z0 + POOL_Z1) / 2.0);
    let mut v = Vec::new();
    // the basin: four tiled walls and the floor, facing inwards
    let wall = |repeat: f32| {
        matt(0xffffff)
            .textured(Tex::PoolWall)
            .repeating(repeat, 1.0)
            .no_shadow()
    };
    let mid_y = -POOL_DEPTH / 2.0;
    v.push(
        Part::new(
            Shape::Quad {
                w: pd,
                h: POOL_DEPTH,
            },
            wall(pd),
        )
        .at(POOL_X1, mid_y, pcz)
        .turn(0.0, -HALF_PI, 0.0),
    );
    v.push(
        Part::new(
            Shape::Quad {
                w: pd,
                h: POOL_DEPTH,
            },
            wall(pd),
        )
        .at(POOL_X0, mid_y, pcz)
        .turn(0.0, HALF_PI, 0.0),
    );
    v.push(
        Part::new(
            Shape::Quad {
                w: pw,
                h: POOL_DEPTH,
            },
            wall(pw),
        )
        .at(pcx, mid_y, POOL_Z1)
        .turn(0.0, PI, 0.0),
    );
    v.push(
        Part::new(
            Shape::Quad {
                w: pw,
                h: POOL_DEPTH,
            },
            wall(pw),
        )
        .at(pcx, mid_y, POOL_Z0),
    );
    v.push(
        Part::new(
            Shape::Quad { w: pw, h: pd },
            matt(0xffffff)
                .textured(Tex::PoolFloor)
                .repeating(pw * 2.0, pd * 2.0)
                .no_shadow(),
        )
        .at(pcx, -POOL_DEPTH, pcz)
        .turn(-HALF_PI, 0.0, 0.0),
    );
    // a lane stripe, and the shimmer on the floor
    v.push(
        Part::new(
            Shape::Quad {
                w: pw - 1.2,
                h: 0.22,
            },
            matt(0x1f4f8a).no_shadow(),
        )
        .at(pcx, -POOL_DEPTH + 0.01, pcz)
        .turn(-HALF_PI, 0.0, 0.0),
    );
    v.push(
        Part::new(
            Shape::Quad { w: pw, h: pd },
            matt(0xffffff)
                .textured(Tex::Caustics)
                .repeating(pw / 2.5, pd / 2.5)
                .unlit()
                .adding()
                .see_through(0.28)
                .no_shadow(),
        )
        .at(pcx, -POOL_DEPTH + 0.02, pcz)
        .turn(-HALF_PI, 0.0, 0.0),
    );
    // the water
    v.push(
        Part::new(
            Shape::Quad { w: pw, h: pd },
            matt(0xffffff)
                .textured(Tex::PoolWater)
                .repeating(2.0, 1.3)
                .glow(0x0a3550)
                .see_through(0.74)
                .both_sides()
                .no_shadow(),
        )
        .at(pcx, WATER_Y, pcz)
        .turn(-HALF_PI, 0.0, 0.0),
    );
    // the water seen from underneath (9 Oct 2026): a big opaque ceiling that only shows from below,
    // so when you dive you see a blue sheet over you instead of the lawn and trees cut off by the
    // pool's edge half way up the screen
    v.push(
        Part::new(
            Shape::Quad {
                w: 1800.0,
                h: 1800.0,
            },
            matt(0x2f93c4).unlit().no_shadow(),
        )
        .at(pcx, WATER_Y - 0.004, pcz)
        .turn(HALF_PI, 0.0, 0.0),
    );
    // chrome ladder on the house side
    let chrome = matt(0xd8dde2).glow(0x202428);
    for o in [-0.28f32, 0.28] {
        let z = pcz + o;
        v.push(cyl(0.035, 0.035, 1.5, 8, chrome, POOL_X1 - 0.12, -0.55, z));
        v.push(torus(0.2, 0.035, 6, 12, PI, chrome).at(POOL_X1 + 0.08, 0.2, z));
        v.push(cyl(0.035, 0.035, 0.25, 8, chrome, POOL_X1 + 0.28, 0.08, z));
    }
    for k in 0..3 {
        v.push(
            cyl(
                0.025,
                0.025,
                0.56,
                6,
                chrome,
                POOL_X1 - 0.14,
                -0.3 - k as f32 * 0.35,
                pcz,
            )
            .turn(HALF_PI, 0.0, 0.0),
        );
    }
    // the white edge round the top
    let cope = matt(0xe4e9e5);
    v.push(cuboid(pw + 0.6, 0.14, 0.3, cope, pcx, 0.07, POOL_Z0 - 0.15));
    v.push(cuboid(pw + 0.6, 0.14, 0.3, cope, pcx, 0.07, POOL_Z1 + 0.15));
    v.push(cuboid(0.3, 0.14, pd, cope, POOL_X0 - 0.15, 0.07, pcz));
    v.push(cuboid(0.3, 0.14, pd, cope, POOL_X1 + 0.15, 0.07, pcz));
    // Hairline grout joints catch the light on the old cream coping without widening it.
    let grout = matt(0xb7b9b0).no_shadow();
    for x in (POOL_X0 as i32..=POOL_X1 as i32).step_by(1) {
        v.push(cuboid(
            0.012,
            0.004,
            0.27,
            grout,
            x as f32,
            0.143,
            POOL_Z0 - 0.15,
        ));
        v.push(cuboid(
            0.012,
            0.004,
            0.27,
            grout,
            x as f32,
            0.143,
            POOL_Z1 + 0.15,
        ));
    }
    for z in (POOL_Z0 as i32..=POOL_Z1 as i32).step_by(1) {
        v.push(cuboid(
            0.27,
            0.004,
            0.012,
            grout,
            POOL_X0 - 0.15,
            0.143,
            z as f32,
        ));
        v.push(cuboid(
            0.27,
            0.004,
            0.012,
            grout,
            POOL_X1 + 0.15,
            0.143,
            z as f32,
        ));
    }
    // A skimmer lid and narrow intake slots sit flush with the outer side of the coping.
    v.push(cuboid(
        0.24,
        0.006,
        0.42,
        matt(0x9ba39f),
        POOL_X1 + 0.19,
        0.145,
        pcz - 1.25,
    ));
    for dz in [-0.13f32, -0.045, 0.045, 0.13] {
        v.push(cuboid(
            0.13,
            0.004,
            0.012,
            matt(0x58636a),
            POOL_X1 + 0.19,
            0.15,
            pcz - 1.25 + dz,
        ));
    }
    v
}

/// Poolside rest area for the polished yard. Kept outside the central run-up and throwing space.
fn poolside_props() -> Vec<Part> {
    let mut v = Vec::new();
    for (i, x, yaw) in [(0usize, -25.5f32, PI), (1, -14.5, PI)] {
        v.extend(place(
            chair_styled(i + 2),
            V3::new(x, 0.0, 17.2),
            turn_y(yaw),
            1.0,
        ));
    }
    let (ux, uz) = (-20.0f32, 18.2f32);
    let frame = matt(0xe9e4d6).material(Tex::Plastic, 2.0);
    v.push(cyl(0.035, 0.035, 2.55, 8, frame, ux, 1.275, uz));
    v.push(
        Part::new(
            Shape::Cone {
                r: 1.45,
                h: 0.55,
                seg: 10,
            },
            matt(0x34a9aa).material(Tex::Fabric, 2.5),
        )
        .at(ux, 2.24, uz),
    );
    // A small canvas repair patch, visibly stitched onto the sun-faded umbrella panel.
    v.push(
        cuboid(
            0.38,
            0.025,
            0.24,
            matt(0xd6b879).material(Tex::Fabric, 2.0),
            ux,
            2.48,
            uz + 0.58,
        )
        .turn(0.36, 0.0, 0.0)
        .bevel(0.025),
    );
    for dx in [-0.14f32, -0.07, 0.0, 0.07, 0.14] {
        v.push(rod(
            V3::new(ux + dx, 2.50, uz + 0.46),
            V3::new(ux + dx, 2.50, uz + 0.70),
            0.008,
            matt(0x7e7355),
        ));
    }
    let apex = V3::new(ux, 2.79, uz);
    let rim: Vec<V3> = (0..10)
        .map(|i| {
            let a = i as f32 / 10.0 * 2.0 * PI;
            V3::new(ux + 1.45 * a.sin(), 2.24, uz + 1.45 * a.cos())
        })
        .collect();
    for i in 0..10 {
        v.push(rod(apex, rim[i], 0.018, matt(0xe9e4d6)));
    }
    // A bright inflatable ring and a scuffed beach ball, both decorative and collision-free.
    v.push(
        torus(
            0.32,
            0.1,
            10,
            20,
            2.0 * PI,
            matt(0xf2c230).material(Tex::Plastic, 2.0),
        )
        .at(-26.0, 0.13, 15.8)
        .turn(HALF_PI, 0.0, 0.0),
    );
    v.push(
        Part::new(
            Shape::Sphere {
                r: 0.22,
                ws: 12,
                hs: 8,
            },
            matt(0xe8443a).material(Tex::Plastic, 2.0),
        )
        .at(-15.2, 0.22, 15.4),
    );
    v
}

/// Model pieces whose transforms are gently animated by the yard scene system.
pub fn backyard_wind_parts() -> BackyardWindParts {
    let metal = matt(0x818a82).material(Tex::Metal, 1.0);
    let bright = [0xe9483b_u32, 0xf3c236, 0x2ba9a2, 0x4e83ce];
    let mut pinwheel_blades = Vec::new();
    const BLADE: &[(f32, f32)] = &[
        (0.01, 0.01),
        (0.09, 0.055),
        (0.31, 0.22),
        (0.23, 0.34),
        (0.00, 0.10),
    ];
    for i in 0..4 {
        pinwheel_blades.push(
            Part::new(Shape::Poly(BLADE), matt(bright[i]))
                .at(0.0, 0.0, 0.0)
                .turn(0.0, 0.0, i as f32 * HALF_PI),
        );
    }
    pinwheel_blades.push(
        Part::new(
            Shape::Sphere {
                r: 0.10,
                ws: 10,
                hs: 7,
            },
            matt(0xf5e5a5),
        )
        .at(0.0, 0.0, 0.012),
    );

    let mut clothesline_hangers = Vec::new();
    for (x, z, swing) in [
        (-1.75f32, -1.68f32, -0.04f32),
        (1.74, -1.7, 0.035),
        (0.15, 1.72, -0.02),
    ] {
        let top = V3::new(x, 0.76, z);
        let left = V3::new(x - 0.20, 0.43 + swing, z);
        let right = V3::new(x + 0.20, 0.43 - swing, z);
        clothesline_hangers.push(rod(V3::new(x, 0.80, z), V3::new(x, 0.72, z), 0.011, metal));
        clothesline_hangers.push(rod(top, left, 0.011, metal));
        clothesline_hangers.push(rod(left, right, 0.011, metal));
        clothesline_hangers.push(rod(right, top, 0.011, metal));
    }

    let steel = matt(0x77786c).material(Tex::Metal, 0.9);
    let sprinkler_rotor = vec![
        cuboid(0.48, 0.035, 0.045, steel, 0.0, 0.0, 0.0),
        cuboid(0.10, 0.07, 0.07, matt(0xb3a371), -0.15, 0.03, 0.0),
        cuboid(0.075, 0.09, 0.07, matt(0x9ab3ac), 0.21, 0.045, 0.0),
    ];
    // Reusable drops are animated along the launch arcs by the scene.
    let sprinkler_trail = (0..54)
        .map(|i| {
            let (colour, opacity) = if i % 4 == 0 { (0xe3f9ff, 0.76) } else { (0x8dd9ec, 0.56) };
            Part::new(
                Shape::Sphere {
                    r: if i % 3 == 0 { 0.030 } else { 0.021 },
                    ws: 6,
                    hs: 5,
                },
                matt(colour).unlit().see_through(opacity).no_shadow(),
            )
            .no_shadow_part()
        })
        .collect();
    let shade = Part::new(
        Shape::Disc { r: 1.0, seg: 20 },
        matt(0x2c3528).see_through(0.24).no_shadow(),
    )
    .at(0.0, 0.014, 0.0)
    .turn(-HALF_PI, 0.0, 0.0)
    .stretch(1.48, 0.96, 1.0);
    BackyardWindParts {
        umbrella_shade: vec![shade],
        pinwheel_blades,
        clothesline_hangers,
        sprinkler_rotor,
        sprinkler_trail,
    }
}

fn pinwheel_mount() -> Vec<Part> {
    let x = -11.0f32;
    let z = 20.0f32;
    let metal = matt(0x72776a).material(Tex::Metal, 0.8);
    let mut v = vec![
        cuboid(
            0.10,
            1.95,
            0.10,
            matt(0x806443).material(Tex::Wood, 1.1),
            x,
            0.99,
            z,
        ),
        cuboid(0.16, 0.10, 0.16, metal, x, 1.91, z),
        cuboid(0.32, 0.035, 0.035, metal, x, 1.98, z),
    ];
    for side in [-1.0f32, 1.0] {
        v.push(cuboid(
            0.18,
            0.045,
            0.14,
            matt(0x594d3a),
            x + side * 0.18,
            0.08,
            z,
        ));
    }
    v
}

fn house() -> Vec<Part> {
    let roof = matt(0x8f3a2b);
    let mut v = vec![
        cuboid(
            HOUSE_X_HALF * 2.0,
            HOUSE_HEIGHT,
            HOUSE_DEPTH,
            matt(0xffffff)
                .textured(Tex::Weatherboard)
                .repeating(20.0, 3.0),
            0.0,
            HOUSE_HEIGHT * 0.5,
            HOUSE_Z_CENTRE,
        ),
        cuboid(41.0, 0.16, 4.9, roof, 0.0, 5.62, -27.4).turn(0.445, 0.0, 0.0),
        cuboid(41.0, 0.16, 4.9, roof, 0.0, 5.62, -31.6).turn(-0.445, 0.0, 0.0),
    ];
    for x in [-15.0, -9.0, -4.0, 8.0, 13.5] {
        v.push(cuboid(1.9, 1.5, 0.06, matt(0xf4f6f2), x, 2.5, -25.47));
        v.push(cuboid(1.6, 1.2, 0.08, matt(0x2d4b66), x, 2.5, -25.44));
    }
    v.push(cuboid(1.1, 2.2, 0.08, matt(0x7a4b2e), 3.0, 1.1, -25.44));
    // Broad readable trims; no fine noise or new texture assets.
    for z in [-25.42, -33.58] {
        v.push(cuboid(40.4, 0.20, 0.14, matt(0xf4e4c6), 0.0, 4.55, z));
    }
    for x in [-19.9, 19.9] {
        v.push(cuboid(0.16, 4.5, 0.16, matt(0xe6d2aa), x, 2.25, -25.43));
    }
    for x in [-15.0, -9.0, -4.0, 8.0, 13.5] {
        v.push(cuboid(0.065, 1.22, 0.04, matt(0xf8eddb), x, 2.5, -25.37));
        v.push(cuboid(1.65, 0.065, 0.04, matt(0xf8eddb), x, 2.5, -25.37));
        v.push(cuboid(2.02, 0.12, 0.20, matt(0xd6c29b), x, 1.72, -25.39));
    }
    v.extend(rain_tank_and_ladder(false));
    v
}

fn props(polished: bool) -> Vec<Part> {
    let mut v = Vec::new();
    let finish = |r| if polished { r } else { 0.0 };
    // trampoline
    v.push(
        cyl(
            TRAMP_R,
            TRAMP_R,
            0.04,
            28,
            if polished {
                matt(0x1d1f22).textured(Tex::Fabric).repeating(10.0, 10.0)
            } else {
                matt(0x1d1f22)
            },
            TRAMP_X,
            TRAMP_H,
            TRAMP_Z,
        )
        .bevel(finish(0.012)),
    );
    v.push(
        torus(TRAMP_R + 0.05, 0.12, 8, 28, 2.0 * PI, matt(0x1f6fd1))
            .at(TRAMP_X, TRAMP_H + 0.02, TRAMP_Z)
            .turn(HALF_PI, 0.0, 0.0),
    );
    for k in 0..6 {
        let a = k as f32 * PI / 3.0;
        v.push(cyl(
            0.04,
            0.04,
            TRAMP_H,
            6,
            if polished {
                matt(0x444a50).material(Tex::Metal, 1.2)
            } else {
                matt(0x444a50)
            },
            TRAMP_X + a.cos() * TRAMP_R,
            TRAMP_H / 2.0,
            TRAMP_Z + a.sin() * TRAMP_R,
        ));
    }
    if polished {
        // Galvanised springs bridge the mat edge and the blue safety ring.
        let spring = matt(0x9a9d96).material(Tex::Metal, 1.3);
        for k in 0..24 {
            let a = k as f32 * (2.0 * PI / 24.0);
            let (ca, sa) = (a.cos(), a.sin());
            v.push(rod(
                V3::new(
                    TRAMP_X + ca * (TRAMP_R - 0.20),
                    TRAMP_H + 0.018,
                    TRAMP_Z + sa * (TRAMP_R - 0.20),
                ),
                V3::new(
                    TRAMP_X + ca * (TRAMP_R + 0.015),
                    TRAMP_H + 0.018,
                    TRAMP_Z + sa * (TRAMP_R + 0.015),
                ),
                0.025,
                spring,
            ));
        }
    }
    // shed
    v.push(cuboid(
        4.0,
        2.5,
        3.0,
        matt(0xffffff).textured(Tex::Corrugated).repeating(6.0, 1.0),
        22.5,
        1.25,
        -16.5,
    ));
    v.push(cuboid(4.4, 0.12, 3.4, matt(0x7f8b85), 22.5, 2.56, -16.5).bevel(finish(0.045)));
    v.push(cuboid(1.3, 2.0, 0.06, matt(0x56645d), 22.5, 1.0, -14.98));
    if polished {
        // Faded sheet-metal ribs, a rusty drip below the roof edge and a door that has sagged a touch.
        let rib = matt(0x9a9b82).material(Tex::Metal, 1.2);
        for x in [20.95f32, 21.45, 23.55, 24.05] {
            v.push(cuboid(0.035, 2.15, 0.018, rib, x, 1.24, -14.965));
        }
        v.push(cuboid(
            1.36,
            0.055,
            0.025,
            matt(0x754630),
            22.5,
            2.44,
            -14.958,
        ));
        v.push(
            cuboid(
                1.28,
                1.96,
                0.065,
                matt(0x56645d).material(Tex::Wood, 2.0),
                22.5,
                0.99,
                -14.94,
            )
            .bevel(0.023)
            .weathered()
            .turn(0.012, 0.0, -0.008),
        );
        for x in [21.9f32, 23.1] {
            v.push(cuboid(
                0.045,
                0.22,
                0.035,
                matt(0x8d7650).material(Tex::Metal, 1.0),
                x,
                0.88,
                -14.895,
            ));
        }
        // Old mower parked beside the shed: visual only, off the central play area.
        let (mx, mz) = (18.7f32, -17.4f32);
        let green = matt(0x526b3b).material(Tex::Plastic, 1.5);
        let dark = matt(0x272a27).material(Tex::Plastic, 2.0);
        v.push(cuboid(0.72, 0.28, 0.68, green, mx, 0.34, mz));
        v.push(cuboid(
            0.38,
            0.22,
            0.38,
            matt(0xc09a4c).material(Tex::Metal, 1.5),
            mx,
            0.58,
            mz + 0.05,
        ));
        for (sx, sz) in [
            (-0.35f32, -0.24f32),
            (0.35, -0.24),
            (-0.35, 0.24),
            (0.35, 0.24),
        ] {
            v.push(
                torus(0.16, 0.055, 8, 14, 2.0 * PI, dark)
                    .at(mx + sx, 0.17, mz + sz)
                    .turn(HALF_PI, 0.0, 0.0),
            );
        }
        for sx in [-0.2f32, 0.2] {
            v.push(rod(
                V3::new(mx + sx, 0.52, mz - 0.23),
                V3::new(mx + sx * 1.4, 1.15, mz - 0.68),
                0.035,
                dark,
            ));
        }
        v.push(rod(
            V3::new(mx - 0.29, 1.15, mz - 0.68),
            V3::new(mx + 0.29, 1.15, mz - 0.68),
            0.045,
            dark,
        ));
        // A second, distinctly ride-on mower lives in the open shed-side corner. It has a pressed
        // deck, chunky rear tyres, steering wheel, faded vinyl seat, headlights and muffler.
        // Player collision follows the deck, bonnet and seat as three climbable steps.
        let (rx, rz) = (MOWER_X, MOWER_Z);
        let enamel = matt(0x667744).material(Tex::Metal, 1.8);
        let faded = matt(0x788456).material(Tex::Metal, 2.0);
        let tyre = matt(0x282a27).material(Tex::Plastic, 2.0);
        let steel = matt(0x818783).material(Tex::Metal, 1.4);
        v.push(
            ground_patch(rx, rz + 0.35, 1.45, 1.9, 0.006, 0x695d40, 0.12, 0.035).no_shadow_part(),
        );
        // Two softly worn wheel traces lead from the mower into the grass, stopping before the
        // busy play lane. They are decorative and sit just above the lawn surface.
        for side in [-1.0f32, 1.0] {
            for segment in 0..5 {
                let z = rz + 1.55 + segment as f32 * 0.62;
                v.push(
                    ground_patch(
                        rx + side * 0.46,
                        z,
                        0.21,
                        0.55,
                        0.009,
                        0x73704b,
                        0.10,
                        0.018,
                    )
                    .no_shadow_part(),
                );
            }
        }
        v.push(
            cuboid(1.32, 0.25, 1.55, enamel, rx, 0.39, rz)
                .bevel(0.07)
                .weathered(),
        );
        v.push(
            cuboid(1.02, 0.44, 0.88, faded, rx, 0.70, rz + 0.33)
                .bevel(0.12)
                .weathered(),
        );
        v.push(
            cuboid(1.62, 0.18, 0.90, enamel, rx, 0.22, rz + 0.67)
                .bevel(0.07)
                .weathered(),
        );
        v.push(
            cuboid(
                0.66,
                0.20,
                0.46,
                matt(0x493f30).material(Tex::Plastic, 2.2),
                rx,
                0.90,
                rz - 0.39,
            )
            .bevel(0.045),
        );
        v.push(
            cuboid(
                0.62,
                0.30,
                0.09,
                matt(0x594b37).material(Tex::Plastic, 2.2),
                rx,
                1.13,
                rz - 0.59,
            )
            .turn(-0.10, 0.0, 0.0)
            .bevel(0.035),
        );
        for side in [-1.0f32, 1.0] {
            let rear = torus(0.39, 0.10, 8, 18, 2.0 * PI, tyre)
                .at(rx + side * 0.72, 0.40, rz - 0.34)
                .turn(0.0, HALF_PI, 0.0);
            let front = torus(0.29, 0.075, 8, 16, 2.0 * PI, tyre)
                .at(rx + side * 0.60, 0.30, rz + 0.57)
                .turn(0.0, HALF_PI, 0.0);
            v.push(rear);
            v.push(front);
            v.push(
                torus(0.13, 0.027, 6, 14, 2.0 * PI, steel)
                    .at(rx + side * 0.73, 0.40, rz - 0.34)
                    .turn(0.0, HALF_PI, 0.0),
            );
            v.push(
                torus(0.10, 0.022, 6, 14, 2.0 * PI, steel)
                    .at(rx + side * 0.61, 0.30, rz + 0.57)
                    .turn(0.0, HALF_PI, 0.0),
            );
            v.push(cuboid(
                0.20,
                0.12,
                0.06,
                matt(0xd8d0a4),
                rx + side * 0.27,
                0.77,
                rz + 0.77,
            ));
        }
        v.push(rod(
            V3::new(rx, 0.78, rz + 0.04),
            V3::new(rx, 1.16, rz + 0.58),
            0.035,
            steel,
        ));
        v.push(
            torus(0.20, 0.025, 8, 16, 2.0 * PI, dark)
                .at(rx, 1.17, rz + 0.58)
                .turn(0.16, 0.0, 0.0),
        );
        v.push(cyl(
            0.055,
            0.055,
            0.32,
            8,
            steel,
            rx - 0.43,
            0.86,
            rz - 0.42,
        ));
        v.push(rod(
            V3::new(rx - 0.43, 1.02, rz - 0.42),
            V3::new(rx - 0.43, 1.20, rz - 0.52),
            0.045,
            dark,
        ));
        v.push(
            cuboid(
                0.30,
                0.20,
                0.24,
                matt(0x77766c).material(Tex::Metal, 1.8),
                rx - 0.42,
                0.79,
                rz - 0.65,
            )
            .bevel(0.04)
            .weathered(),
        );
        v.push(rod(
            V3::new(rx + 0.43, 0.68, rz - 0.47),
            V3::new(rx + 0.43, 1.04, rz - 0.47),
            0.04,
            steel,
        ));
        // Shed-side repair bench: the mower blade is on the timber top and its spanner outline
        // still hangs on the pegboard. Seed packets and a jar of bolts make it feel in use.
        let (bx, bz) = (25.5f32, -15.8f32);
        let bench_wood = matt(0x79583a).material(Tex::Wood, 1.6);
        let bench_top = matt(0x9b7953).material(Tex::Wood, 1.6);
        for sx in [-0.64f32, 0.64] {
            for sz in [-0.24f32, 0.24] {
                v.push(cuboid(0.09, 0.78, 0.09, bench_wood, bx + sx, 0.39, bz + sz).weathered());
            }
        }
        v.push(
            cuboid(1.65, 0.13, 0.72, bench_top, bx, 0.82, bz)
                .bevel(0.025)
                .weathered(),
        );
        v.push(
            cuboid(
                1.65,
                0.82,
                0.075,
                matt(0x786448).material(Tex::Wood, 1.4),
                bx,
                1.31,
                bz - 0.36,
            )
            .weathered(),
        );
        for x in [-0.72f32, -0.34, 0.04, 0.42] {
            v.push(
                cuboid(
                    0.20,
                    0.25,
                    0.025,
                    matt(0xb8a47d).material(Tex::Fabric, 1.0),
                    bx + x,
                    0.93,
                    bz + 0.16,
                )
                .turn(0.0, 0.0, x * 0.05),
            );
            v.push(cuboid(
                0.13,
                0.018,
                0.008,
                matt(0x627249),
                bx + x,
                0.98,
                bz + 0.175,
            ));
        }
        let bolt_jar = Surface::shiny(0x9fb7ae, 0xe2f0e8, 25.0)
            .both_sides()
            .see_through(0.32);
        v.push(cyl(
            0.13,
            0.13,
            0.25,
            12,
            bolt_jar,
            bx + 0.57,
            1.01,
            bz + 0.06,
        ));
        v.push(cyl(
            0.14,
            0.14,
            0.045,
            12,
            steel,
            bx + 0.57,
            1.16,
            bz + 0.06,
        ));
        for k in 0..5 {
            v.push(rod(
                V3::new(bx + 0.51 + k as f32 * 0.028, 0.94, bz + 0.06),
                V3::new(bx + 0.51 + k as f32 * 0.028, 1.07, bz + 0.06),
                0.012,
                dark,
            ));
        }
        // A half-finished mower blade, still missing its sharpening pass.
        v.push(rod(
            V3::new(bx - 0.38, 0.91, bz - 0.04),
            V3::new(bx + 0.26, 0.91, bz - 0.04),
            0.035,
            steel,
        ));
        v.push(cyl(
            0.075,
            0.075,
            0.035,
            12,
            dark,
            bx - 0.43,
            0.91,
            bz - 0.04,
        ));
        v.push(cyl(
            0.075,
            0.075,
            0.035,
            12,
            dark,
            bx + 0.31,
            0.91,
            bz - 0.04,
        ));
        // A worn concrete birdbath is close enough to the veggie patch to give the visiting
        // magpies somewhere to land and drink.
        let (bird_x, bird_z) = (-14.0f32, 21.5f32);
        let stone = matt(0x969386).material(Tex::Concrete, 1.1);
        v.push(cyl(0.17, 0.22, 0.61, 12, stone, bird_x, 0.305, bird_z).weathered());
        v.push(cyl(0.49, 0.43, 0.18, 16, stone, bird_x, 0.66, bird_z).weathered());
        v.push(cyl(
            0.38,
            0.36,
            0.025,
            16,
            matt(0x78b6b5),
            bird_x,
            0.765,
            bird_z,
        ));
        v.push(torus(0.46, 0.035, 7, 20, 2.0 * PI, matt(0xb2ad9c)).at(bird_x, 0.75, bird_z));
        // Coiled garden hose and a rotary sprinkler along the east fence.
        let hose = matt(0x596b3c).material(Tex::Plastic, 2.0);
        v.push(
            torus(0.36, 0.035, 8, 18, 2.0 * PI, hose)
                .at(26.7, 0.045, -8.3)
                .turn(HALF_PI, 0.0, 0.0)
                .no_shadow_part(),
        );
        v.push(
            rod(
                V3::new(26.5, 0.04, -8.0),
                V3::new(25.5, 0.04, -7.7),
                0.055,
                hose,
            )
            .no_shadow_part(),
        );
        let (sx, sz) = (25.5f32, -7.7f32);
        v.push(cyl(0.11, 0.12, 0.16, 8, matt(0x6b6b5f), sx, 0.08, sz));
        v.push(cyl(0.045, 0.045, 0.38, 8, matt(0x77786c), sx, 0.33, sz));
        v.push(cuboid(0.42, 0.055, 0.08, matt(0x74766b), sx, 0.53, sz));
        // Discarded outdoor bench with one slat missing, beside the bins beyond the back fence.
        let (bx, bz) = (31.5f32, 16.8f32);
        let timber = matt(0x806448).material(Tex::Wood, 1.5);
        for zoff in [-0.22f32, 0.22] {
            v.push(cuboid(1.15, 0.09, 0.17, timber, bx, 0.46, bz + zoff));
        }
        for xoff in [-0.47f32, 0.47] {
            v.push(cuboid(0.12, 0.78, 0.12, timber, bx + xoff, 0.39, bz - 0.25));
            v.push(cuboid(0.12, 0.78, 0.12, timber, bx + xoff, 0.39, bz + 0.25));
        }
        v.push(cuboid(1.14, 0.11, 0.10, timber, bx, 0.94, bz - 0.30).turn(-0.12, 0.0, 0.0));
        v.push(cuboid(1.14, 0.09, 0.10, timber, bx, 1.25, bz - 0.34).turn(-0.12, 0.0, 0.0));
        // The back slats now have visible diagonal braces down to the rear seat frame.
        for x in [bx - 0.39, bx + 0.39] {
            v.push(rod(V3::new(x, 0.55, bz - 0.23), V3::new(x, 1.43, bz - 0.37), 0.055, timber));
            v.push(cuboid(0.08, 0.08, 0.035, matt(0x514333), x, 0.60, bz - 0.24));
            v.push(cuboid(0.08, 0.08, 0.035, matt(0x514333), x, 1.33, bz - 0.36));
        }
    }
    // eskies
    for (n, (x, z, r)) in DECOR_ESKIES.into_iter().enumerate() {
        if polished {
            continue; // these are real openable eskies in the polished look (see `Esky`)
        }
        // in the polished look the yard's eskies are never the Chest's bright blue
        let body = if polished {
            [0xc9392f, 0x2f8a55, 0xd9822b, 0x7d8a93][n % 4]
        } else {
            0x1f6fd1
        };
        let e = vec![
            cuboid(1.0, 0.5, 0.6, matt(body), 0.0, 0.25, 0.0),
            cuboid(1.04, 0.12, 0.64, matt(0xf4f6f2), 0.0, 0.56, 0.0),
        ];
        v.extend(place(e, V3::new(x, 0.0, z), turn_y(r), 1.0));
    }
    // outdoor table
    if polished {
        v.extend(looks::mark_hero(table_styled()));
    } else {
        v.push(cuboid(2.0, 0.08, 1.0, matt(0xc79a61), 6.0, 0.76, -16.5));
        for (a, b) in [(-0.9, -0.4), (0.9, -0.4), (-0.9, 0.4), (0.9, 0.4)] {
            v.push(cuboid(
                0.07,
                0.72,
                0.07,
                matt(0x8f6a3e),
                6.0 + a,
                0.36,
                -16.5 + b,
            ));
        }
    }
    // wheelie bins
    for (x, c) in [(31.1, 0xd63a2f), (31.95, 0xf2c230)] {
        // A3.8: in the polished look the bins are a stronger, lighter green so they stand out
        v.push(cuboid(
            0.72,
            1.0,
            0.76,
            matt(if polished { 0x2f9a4c } else { 0x2e6b3a }),
            x,
            0.5,
            19.5,
        ));
        v.push(cuboid(0.76, 0.07, 0.82, matt(c), x, 1.04, 19.5));
    }
    // Shared box geometry: warm timber, inset panels and light landing edges.
    for (x, y, z) in crate::yard::CRATE_CENTRES {
        let size = crate::yard::CRATE_SIZE;
        v.push(cuboid(
            size,
            size,
            size,
            matt(0xc89a60).textured(Tex::Wood),
            x,
            y,
            z,
        ));
        if polished {
            let trim = matt(0xe0b67d);
            let seam = matt(0x997044);
            // The front rails span the corners. The side rails stop where they meet,
            // so their top faces never occupy the same patch of wood.
            let rail = 0.045;
            let inset = size * 0.5 + 0.003;
            let outside = 2.0 * inset + rail;
            for side in [-1.0, 1.0] {
                v.push(cuboid(
                    outside,
                    0.055,
                    rail,
                    trim,
                    x,
                    y + size * 0.5 - 0.0185,
                    z + side * inset,
                ));
                v.push(cuboid(
                    rail,
                    0.055,
                    outside - 2.0 * rail,
                    trim,
                    x + side * inset,
                    y + size * 0.5 - 0.0185,
                    z,
                ));
                for band in [-0.32, 0.32] {
                    v.push(cuboid(
                        0.045,
                        size - 0.065,
                        0.018,
                        seam,
                        x + band,
                        y - 0.0325,
                        z + side * (size * 0.5 + 0.004),
                    ));
                }
            }
        }
    }
    if polished {
        // Subtle contact at the upper box's feet; the exposed ledges stay bright.
        v.push(ground_patch(
            -25.5, -13.5, 0.64, 0.60, 0.0, 0x32261a, 0.25, 1.156,
        ));
    }
    // hedge
    v.push(cuboid(
        1.2,
        1.3,
        9.0,
        matt(0x3f7d3a).faceted(),
        -31.6,
        0.65,
        -3.0,
    ));
    // stack of old tyres
    let tyre = if polished {
        matt(0x26282b).material(Tex::Plastic, 1.5)
    } else {
        matt(0x26282b)
    };
    for (n, (x, z)) in [(12.0f32, 2.0f32), (13.2, 2.4)].into_iter().enumerate() {
        for k in 0..(if n == 1 { 2 } else { 3 }) {
            v.push(
                torus(0.42, 0.17, 8, 18, 2.0 * PI, tyre)
                    .at(x, 0.17 + k as f32 * 0.32, z)
                    .turn(HALF_PI, 0.0, 0.0),
            );
        }
    }
    // woodpile
    let (log_m, end_m) = (matt(0x8a5a33), matt(0xd9b48a));
    for row in 0..3 {
        for k in 0..(5 - row) {
            let lx = -12.0 - 1.0 + k as f32 * 0.5 + row as f32 * 0.25;
            let ly = 0.22 + row as f32 * 0.36;
            v.push(
                cyl(0.2, 0.2, 1.0, 9, log_m, lx, ly, -3.0)
                    .bevel(finish(0.011))
                    .turn(HALF_PI, 0.0, 0.0),
            );
            for e in [-0.5f32, 0.5] {
                v.push(
                    Part::new(Shape::Disc { r: 0.19, seg: 9 }, end_m)
                        .at(lx, ly, -3.0 + e * 1.01)
                        .turn(0.0, if e > 0.0 { 0.0 } else { PI }, 0.0),
                );
                if polished {
                    let face = -3.0 + e * 1.014;
                    v.push(torus(0.125, 0.012, 5, 10, 2.0 * PI, matt(0xa77a4c)).at(lx, ly, face));
                    v.push(
                        Part::new(Shape::Disc { r: 0.035, seg: 7 }, matt(0x9a7048))
                            .at(
                                lx + 0.035,
                                ly + 0.02,
                                face + if e > 0.0 { 0.002 } else { -0.002 },
                            )
                            .turn(0.0, if e > 0.0 { 0.0 } else { PI }, 0.0),
                    );
                }
            }
        }
    }
    // The walk-through side gate and split brick wall are a Blender-authored GLB in yard_scene.
    // Raised veggie planter; individual weathered boards and dark, uneven soil in the polished yard.
    let planter_wood = if polished {
        matt(0x806044).material(Tex::Wood, 2.0)
    } else {
        matt(0x7a5a3a)
    };
    v.push(cuboid(5.0, 0.6, 0.9, planter_wood, -8.0, 0.3, 20.0).bevel(finish(0.04)));
    if polished {
        for x in [-10.25f32, -8.0, -5.75] {
            v.push(cuboid(0.025, 0.52, 0.018, matt(0x5c412d), x, 0.31, 20.46));
        }
        let mut post_rng = Rng::new(0xB04D);
        for x in [-10.35f32, -5.65] {
            for z in [19.72f32, 20.28] {
                let height = post_rng.range(0.68, 0.76);
                let lean = post_rng.range(-0.035, 0.035);
                v.push(
                    cuboid(
                        0.10,
                        height,
                        0.10,
                        matt(0x705138).material(Tex::Wood, 1.4),
                        x,
                        height * 0.5,
                        z,
                    )
                    .bevel(0.016)
                    .weathered()
                    .turn(0.0, 0.0, lean),
                );
            }
        }
    }
    v.push(cuboid(
        4.8,
        0.1,
        0.75,
        if polished {
            matt(0x403021)
        } else {
            matt(0x4a3322)
        },
        -8.0,
        0.61,
        20.0,
    ));
    if polished {
        // Textured soil sits inside the established raised-bed edge; it is scenery only.
        v.push(
            cuboid(4.56, 0.035, 0.58, matt(0xffffff).material(Tex::Mulch, 3.0), -8.0, 0.682, 20.0)
                .no_shadow_part(),
        );
        // Tomatoes climb rough stakes; basil and capsicums give the raised bed distinct crops.
        let stake = matt(0x806344).material(Tex::Wood, 1.2);
        let stem = matt(0x44723a).material(Tex::Plastic, 1.3);
        let leaf = matt(0x4f8a3d).faceted();
        for (x, lean) in [(-9.35f32, -0.035f32), (-8.18, 0.025)] {
            v.push(cuboid(0.045, 1.18, 0.045, stake, x, 1.16, 19.92).turn(0.0, 0.0, lean));
            v.push(rod(
                V3::new(x, 0.68, 19.96),
                V3::new(x + lean * 2.0, 1.50, 20.02),
                0.032,
                stem,
            ));
            for (y, side) in [(0.88f32, -1.0f32), (1.08, 1.0), (1.28, -1.0), (1.45, 1.0)] {
                v.push(
                    orb(0.17, leaf, x + side * 0.18, y, 20.0)
                        .stretch(1.2, 0.45, 0.75)
                        .turn(0.0, side * 0.4, side * 0.12),
                );
            }
            for (y, side) in [(0.91f32, -1.0f32), (1.19, 1.0), (1.38, -1.0)] {
                v.push(
                    orb(0.105, matt(0xc83f32), x + side * 0.12, y, 20.06).stretch(0.9, 1.0, 0.9),
                );
                v.push(orb(0.025, stem, x + side * 0.12, y + 0.10, 20.06));
            }
        }
        for x in [-7.15f32, -6.45] {
            for k in 0..5 {
                let a = k as f32 * 2.0 * PI / 5.0;
                v.push(
                    orb(
                        0.15,
                        leaf,
                        x + a.cos() * 0.16,
                        0.82 + a.sin() * 0.03,
                        20.0 + a.sin() * 0.13,
                    )
                    .stretch(1.4, 0.45, 0.75),
                );
            }
        }
        for (x, c) in [(-5.98f32, 0xd94b32u32), (-6.50, 0xe0a640)] {
            v.push(orb(0.24, matt(c).faceted(), x, 0.82, 19.98).stretch(0.86, 0.92, 0.82));
            for k in 0..4 {
                let a = k as f32 * PI / 2.0;
                v.push(rod(
                    V3::new(x, 0.99, 19.98),
                    V3::new(x + a.cos() * 0.10, 1.04, 19.98 + a.sin() * 0.10),
                    0.016,
                    stem,
                ));
            }
        }
        // Weathered marker faces the lawn, with an in-house painted label texture.
        let signwood = matt(0x8a6944).material(Tex::Wood, 1.2);
        v.push(cuboid(0.9, 0.36, 0.045, signwood, -10.0, 0.96, 19.54).weathered());
        v.push(cuboid(
            0.82,
            0.27,
            0.014,
            matt(0xffffff).textured(Tex::GardenSign),
            -10.0,
            0.96,
            19.509,
        ));
        for x in [-10.38f32, -9.62] {
            v.push(cuboid(0.045, 0.62, 0.045, stake, x, 0.57, 19.56));
        }
    } else {
        let mut rng = Rng::new(0x7E6);
        for k in 0..7 {
            v.push(
                Part::new(Shape::Ico { r: 0.28, detail: 0 }, matt(0x4f9a3c).faceted())
                    .at(-10.2 + k as f32 * 0.72, 0.82, 20.0 + rng.range(-0.12, 0.12))
                    .stretch(1.0, 0.8, 1.0),
            );
        }
    }
    v
}

/// The bar counter and the sign posts (the same in both modes; the sign and drinks change).
fn bar(polished: bool) -> Vec<Part> {
    let (bx, bz, bw, bd, bh) = (
        (BAR.x0 + BAR.x1) / 2.0,
        (BAR.z0 + BAR.z1) / 2.0,
        BAR.x1 - BAR.x0,
        BAR.z1 - BAR.z0,
        BAR.h,
    );
    let wood = matt(0x7a4a2a);
    let top = matt(0xc79a61);
    let mut v = vec![
        cuboid(bw, bh - 0.08, bd, wood, bx, (bh - 0.08) / 2.0, bz),
        cuboid(bw + 0.2, 0.08, bd + 0.2, top, bx, bh - 0.04, bz).bevel(if polished {
            0.032
        } else {
            0.0
        }),
    ];
    for k in 0..6 {
        v.push(cuboid(
            0.05,
            bh - 0.2,
            0.02,
            matt(0x5e3820),
            bx - bw / 2.0 + 0.3 + k as f32 * 0.6,
            (bh - 0.2) / 2.0 + 0.05,
            bz + bd / 2.0 + 0.01,
        ));
    }
    // the sign on two posts
    for x in [-1.9, 1.9] {
        v.push(cuboid(
            0.1,
            2.6,
            0.1,
            matt(0x5e3820),
            bx + x,
            1.3,
            bz - 0.35,
        ));
    }
    if !polished {
        return v;
    }
    // Two modest brass taps at the back of the counter, clear of the serving edge.
    let tap = matt(0xb18a4f).material(Tex::Metal, 1.2);
    for x in [-0.55f32, 0.55] {
        let z = bz - bd * 0.28;
        v.push(cyl(0.035, 0.04, 0.24, 8, tap, bx + x, bh + 0.12, z));
        v.push(rod(
            V3::new(bx + x, bh + 0.22, z),
            V3::new(bx + x, bh + 0.22, z + 0.14),
            0.045,
            tap,
        ));
        v.push(cyl(
            0.035,
            0.035,
            0.045,
            8,
            matt(0x6c5131),
            bx + x,
            bh + 0.255,
            z + 0.14,
        ));
    }
    v
}

/// Cheeky mode's bar: "THE BAR" sign, the VP / WINE / RUM tags and the drinks on top.
fn bar_grog() -> Vec<Part> {
    let (bx, bz, bd, bh) = (
        (BAR.x0 + BAR.x1) / 2.0,
        (BAR.z0 + BAR.z1) / 2.0,
        BAR.z1 - BAR.z0,
        BAR.h,
    );
    let mut v = Vec::new();
    v.push(cuboid(
        2.6,
        0.55,
        0.06,
        matt(0xffffff).textured(Tex::SignBar),
        bx,
        2.45,
        bz - 0.35,
    ));
    // drink tags along the front
    for (t, x) in [(Tex::TagVp, -1.2), (Tex::TagWine, 0.0), (Tex::TagRum, 1.2)] {
        v.push(
            Part::new(
                Shape::Quad { w: 0.62, h: 0.2 },
                matt(0xffffff).textured(t).unlit().no_shadow(),
            )
            .at(bx + x, bh - 0.2, bz + bd / 2.0 + 0.03),
        );
    }
    // drinks on top: VP stubbies on the left, wine in the middle, rum on the right
    for k in 0..4 {
        let z = bz + if k % 2 == 1 { 0.12 } else { -0.1 };
        v.extend(place(
            looks::stubby(),
            V3::new(bx - 1.55 + k as f32 * 0.22, bh + 0.1, z),
            Quat::IDENTITY,
            1.0,
        ));
    }
    let bottle = |x: f32, glass: u32, label: u32, h: f32| {
        let g = matt(glass).glow(0x100808);
        let parts = vec![
            cyl(0.075, 0.075, h, 12, g, 0.0, h / 2.0, 0.0),
            cyl(0.03, 0.075, 0.08, 12, matt(glass), 0.0, h + 0.04, 0.0),
            cyl(0.028, 0.028, 0.1, 10, matt(glass), 0.0, h + 0.13, 0.0),
            cyl(0.077, 0.077, h * 0.4, 12, matt(label), 0.0, h * 0.45, 0.0),
        ];
        place(parts, V3::new(x, bh, bz - 0.15), Quat::IDENTITY, 1.0)
    };
    v.extend(bottle(-0.12, 0x3a1020, 0xf2efe4, 0.24));
    for x in [0.08f32, 0.3] {
        let glass = matt(0xdfe8ea);
        let parts = vec![
            cyl(0.04, 0.04, 0.01, 10, glass, 0.0, 0.005, 0.0),
            cyl(0.008, 0.008, 0.08, 6, glass, 0.0, 0.045, 0.0),
            cyl(
                0.045,
                0.03,
                0.08,
                10,
                matt(0x8a1d3a).see_through(0.85),
                0.0,
                0.12,
                0.0,
            ),
        ];
        v.extend(place(parts, V3::new(x, bh, bz + 0.15), Quat::IDENTITY, 1.0));
    }
    v.extend(bottle(1.1, 0x9a5a1a, 0x2a2a2a, 0.26));
    for (x, z) in [(1.4f32, 0.12f32), (1.55, -0.05), (1.35, -0.12)] {
        v.push(cyl(
            0.03,
            0.025,
            0.06,
            10,
            matt(0xe6c07a).see_through(0.9),
            bx + x,
            bh + 0.03,
            bz + z,
        ));
    }
    v
}

/// Family mode's drinks stand (Marcus, 11 Oct 2026: no alcohol in family mode): a "DRINKS"
/// sign, LEMONADE / JUICE / WATER tags, and lemonade cans, a jug of orange juice with glasses,
/// and bottles of water on top.
fn bar_soft() -> Vec<Part> {
    let (bx, bz, bd, bh) = (
        (BAR.x0 + BAR.x1) / 2.0,
        (BAR.z0 + BAR.z1) / 2.0,
        BAR.z1 - BAR.z0,
        BAR.h,
    );
    let mut v = vec![cuboid(
        2.6,
        0.55,
        0.06,
        matt(0xffffff).textured(Tex::SignDrinks),
        bx,
        2.45,
        bz - 0.35,
    )];
    for (t, x) in [
        (Tex::TagLemonade, -1.2),
        (Tex::TagJuice, 0.0),
        (Tex::TagWater, 1.2),
    ] {
        v.push(
            Part::new(
                Shape::Quad { w: 0.62, h: 0.2 },
                matt(0xffffff).textured(t).unlit().no_shadow(),
            )
            .at(bx + x, bh - 0.2, bz + bd / 2.0 + 0.03),
        );
    }
    // lemonade cans on the left
    for k in 0..4 {
        let z = bz + if k % 2 == 1 { 0.12 } else { -0.1 };
        v.extend(place(
            looks::lemonade_can(),
            V3::new(bx - 1.55 + k as f32 * 0.22, bh + 0.1, z),
            Quat::IDENTITY,
            1.0,
        ));
    }
    // a jug of orange juice and two glasses of it in the middle
    let glass = matt(0xdfe8ea).see_through(0.5);
    let juice = matt(0xff8a1c);
    v.extend(place(
        vec![
            cyl(0.07, 0.08, 0.22, 14, glass, 0.0, 0.11, 0.0),
            cyl(0.066, 0.076, 0.16, 14, juice, 0.0, 0.08, 0.0),
            cuboid(0.02, 0.12, 0.05, glass, 0.09, 0.12, 0.0),
        ],
        V3::new(bx - 0.12, bh, bz - 0.12),
        Quat::IDENTITY,
        1.0,
    ));
    for x in [0.12f32, 0.32] {
        v.extend(place(
            vec![
                cyl(0.04, 0.035, 0.12, 12, glass, 0.0, 0.06, 0.0),
                cyl(0.036, 0.032, 0.08, 12, juice, 0.0, 0.045, 0.0),
            ],
            V3::new(bx + x, bh, bz + 0.15),
            Quat::IDENTITY,
            1.0,
        ));
    }
    // bottles of water on the right, with blue caps and labels
    for (x, z) in [(1.0f32, -0.1f32), (1.2, 0.12), (1.4, -0.05)] {
        v.extend(place(
            vec![
                cyl(
                    0.045,
                    0.045,
                    0.2,
                    12,
                    matt(0xcfe8f2).see_through(0.6),
                    0.0,
                    0.1,
                    0.0,
                ),
                cyl(
                    0.018,
                    0.045,
                    0.05,
                    12,
                    matt(0xcfe8f2).see_through(0.6),
                    0.0,
                    0.225,
                    0.0,
                ),
                cyl(0.019, 0.019, 0.025, 10, matt(0x2f7fe0), 0.0, 0.26, 0.0),
                cyl(0.046, 0.046, 0.06, 12, matt(0x5fb4ea), 0.0, 0.1, 0.0),
            ],
            V3::new(bx + x, bh, bz + z),
            Quat::IDENTITY,
            1.0,
        ));
    }
    v
}

fn bbq(polished: bool) -> Vec<Part> {
    let mut v = if polished {
        bbq_styled()
    } else {
        vec![
            cuboid(1.2, 0.7, 0.6, matt(0x3a3f45), -6.0, 0.35, -18.0),
            cuboid(1.6, 0.28, 0.8, matt(0x1f2226), -6.0, 0.84, -18.0),
            cuboid(1.5, 0.24, 0.72, matt(0xb33a2c), -6.0, 1.1, -18.0),
            cyl(0.16, 0.16, 0.55, 12, matt(0xd9dfe0), -7.05, 0.28, -18.0),
        ]
    };
    // on the grill: two steaks and four snags
    let top = 1.23;
    for k in 0..2 {
        v.extend(place(
            recolour(looks::steak(), 0x6e2a1a),
            V3::new(-6.35 + k as f32 * 0.42, top, -18.05),
            Quat::IDENTITY,
            1.0,
        ));
    }
    for k in 0..4 {
        let mut sausage = looks::snag();
        sausage[0].surface.color = 0x9b4a2a;
        v.extend(place(
            sausage,
            V3::new(-5.55 + k as f32 * 0.11, top + 0.02, -17.95),
            turn_y(HALF_PI),
            0.82,
        ));
    }
    // the prep table with raw steaks and a plate of fish
    let (mx, mz, mw, md, mh) = MEAT_TABLE;
    v.push(cuboid(mw, 0.06, md, matt(0xc79a61), mx, mh - 0.03, mz));
    if polished {
        // The apron carries the warning sign. Battens tie the three shelf boards
        // to the legs inside the original table footprint.
        let painted = matt(0x526e5b).material(Tex::Wood, 1.4);
        let timber = matt(0xae8559).material(Tex::Wood, 1.3);
        v.push(
            cuboid(
                mw - 0.06,
                0.29,
                0.055,
                painted,
                mx,
                mh - 0.18,
                mz + md / 2.0 - 0.024,
            )
            .bevel(0.009),
        );
        for x in [-0.65, 0.65] {
            v.push(cuboid(0.075, 0.075, 0.70, painted, mx + x, 0.19, mz));
        }
        for z in [-0.208, 0.0, 0.208] {
            v.push(cuboid(1.33, 0.045, 0.19, timber, mx, 0.25, mz + z).bevel(0.007));
        }
    }
    for (a, b) in [(-0.65, -0.32), (0.65, -0.32), (-0.65, 0.32), (0.65, 0.32)] {
        v.push(cuboid(
            0.06,
            mh - 0.06,
            0.06,
            matt(0x8f6a3e),
            mx + a,
            (mh - 0.06) / 2.0,
            mz + b,
        ));
    }
    v.push(cuboid(
        0.62,
        0.03,
        0.5,
        matt(0xe8d9b8),
        mx - 0.38,
        mh + 0.015,
        mz,
    ));
    for (k, (a, b)) in [
        (-0.52f32, -0.1f32),
        (-0.24, -0.1),
        (-0.52, 0.12),
        (-0.24, 0.12),
    ]
    .into_iter()
    .enumerate()
    {
        v.extend(place(
            looks::steak(),
            V3::new(mx + a, mh + 0.06, mz + b),
            turn_y(k as f32),
            1.0,
        ));
    }
    v.push(cyl(
        0.36,
        0.3,
        0.03,
        20,
        matt(0xf4f6f2),
        mx + 0.38,
        mh + 0.015,
        mz,
    ));
    for (a, b, r) in [(0.3f32, -0.06f32, 0.4f32), (0.44, 0.08, -0.3)] {
        v.extend(place(
            looks::fish(),
            V3::new(mx + a, mh + 0.08, mz + b),
            turn_y(r),
            0.55,
        ));
    }
    v.push(
        Part::new(
            Shape::Quad { w: 1.1, h: 0.26 },
            matt(0xffffff).textured(Tex::SignHands).unlit().no_shadow(),
        )
        .at(mx, mh - 0.18, mz + md / 2.0 + 0.01),
    );
    v
}

fn smoko(polished: bool) -> Vec<Part> {
    let (sx, sz) = (SMOKO_X, SMOKO_Z);
    let mut v = vec![cyl(0.04, 0.04, 2.6, 8, matt(0xd9dfe0), sx, 1.3, sz)];
    // the umbrella: a yellow cone with a red wire frame
    v.push(
        Part::new(
            Shape::Cone {
                r: 1.7,
                h: 0.55,
                seg: 10,
            },
            // in the polished look the top is one-sided: its underside is a separate glowing
            // cone a little lower (two surfaces in the same place flickered)
            if polished {
                matt(0xf2c230).textured(Tex::Fabric).repeating(5.0, 2.0)
            } else {
                matt(0xf2c230).both_sides()
            },
        )
        .at(sx, 2.55, sz),
    );
    let red = matt(0xd63a2f).unlit();
    let apex = V3::new(sx, 2.55 + 0.28, sz);
    let ring: Vec<V3> = (0..10)
        .map(|i| {
            let a = i as f32 / 10.0 * 2.0 * PI;
            V3::new(sx + 1.72 * a.sin(), 2.55 - 0.28, sz + 1.72 * a.cos())
        })
        .collect();
    for i in 0..10 {
        v.push(rod(apex, ring[i], 0.025, red));
        v.push(rod(ring[i], ring[(i + 1) % 10], 0.025, red));
    }
    // esky and a can on it
    v.push(cuboid(0.7, 0.42, 0.45, matt(0x1f6fd1), sx + 0.35, 0.21, sz));
    v.push(cuboid(0.74, 0.1, 0.49, matt(0xf4f6f2), sx + 0.35, 0.47, sz));
    v.push(cyl(
        0.09,
        0.07,
        0.04,
        12,
        matt(0x8a8f94),
        sx + 0.35,
        0.54,
        sz,
    ));
    if polished {
        // the sign as a little four-sided box round the pole, each face reading the right way
        // round from its own side (the two crossed see-through signs showed each other's
        // mirrored backs, which read as a jumble from underneath)
        let face = matt(0xffffff).textured(Tex::SignSmoko).unlit().no_shadow();
        let (hw, y) = (0.42f32, 1.95f32);
        for k in 0..4 {
            let a = k as f32 * HALF_PI;
            let (dx, dz) = (a.sin() * hw, a.cos() * hw);
            v.push(
                Part::new(Shape::Quad { w: 0.84, h: 0.28 }, face)
                    .at(sx + dx, y, sz + dz)
                    .turn(0.0, a, 0.0),
            );
        }
        let frame = matt(0x1f2a1e);
        v.push(cuboid(0.9, 0.04, 0.9, frame, sx, y + 0.16, sz));
        v.push(cuboid(0.9, 0.04, 0.9, frame, sx, y - 0.16, sz));
        // the canopy's underside: sunlight glows through the yellow cloth, with darker ribs
        v.push(
            Part::new(
                Shape::Cone {
                    r: 1.62,
                    h: 0.5,
                    seg: 10,
                },
                matt(0xd9a51c).glow(0x6b4e0c).both_sides().no_shadow(),
            )
            .at(sx, 2.47, sz),
        );
    } else {
        // the SMOKO sign, both ways
        let sign = matt(0xffffff)
            .textured(Tex::SignSmoko)
            .unlit()
            .both_sides()
            .no_shadow();
        v.push(Part::new(Shape::Quad { w: 1.1, h: 0.36 }, sign).at(sx, 1.95, sz + 0.05));
        v.push(
            Part::new(Shape::Quad { w: 1.1, h: 0.36 }, sign)
                .at(sx + 0.05, 1.95, sz)
                .turn(0.0, HALF_PI, 0.0),
        );
    }
    v
}

/// The chest's box and lid (see `CHEST_PIVOT`), and the toys that sit in it (local to the chest).
pub fn chest() -> (Vec<Part>, Vec<Part>) {
    let wood = matt(0x6b3f1f);
    let band = matt(0xd9b34a);
    let mut base = vec![cuboid(1.3, 0.55, 0.8, wood, 0.0, 0.275, 0.0)];
    for x in [-0.45, 0.45] {
        base.push(cuboid(0.08, 0.57, 0.82, band, x, 0.275, 0.0));
    }
    base.push(cuboid(0.16, 0.18, 0.04, band, 0.0, 0.45, 0.41));
    let mut lid = vec![
        Part::new(
            Shape::HalfCylinder {
                r: 0.4,
                h: 1.3,
                seg: 16,
            },
            wood,
        )
        .at(0.0, 0.0, 0.4)
        .turn(0.0, 0.0, HALF_PI),
    ];
    for x in [-0.45, 0.45] {
        lid.push(
            Part::new(
                Shape::HalfCylinder {
                    r: 0.41,
                    h: 0.08,
                    seg: 16,
                },
                band,
            )
            .at(x, 0.0, 0.4)
            .turn(0.0, 0.0, HALF_PI),
        );
    }
    (base, lid)
}

/// The Dildo Chest as a big bright-blue esky (the step 2c look): rounded corners, a white rim and
/// lid, a chunky arched handle, fat hinges, finger slots and a few stickers. Same footprint as the
/// chest's collider (about 1.45 x 1.1) and the same lid mechanics, hinged at `ESKY_PIVOT`.
pub fn chest_esky() -> (Vec<Part>, Vec<Part>) {
    esky_with(0x1b7bf0, 0x0e4aa6)
}

/// An esky in any colour (`dark` is the darker trim of the same colour).
pub fn esky_with(body: u32, dark: u32) -> (Vec<Part>, Vec<Part>) {
    let blue = matt(body).material(Tex::Plastic, 1.6);
    let navy = matt(dark).material(Tex::Plastic, 1.6);
    let white = matt(0xf1f3ee).material(Tex::Plastic, 1.6);
    let grey = matt(0x4a5057);
    let faded_plastic = matt(mix_color(body, 0xf0e8d4, 0.32)).material(Tex::Plastic, 1.6);
    let deep_scuff = matt(mix_color(body, 0x30343a, 0.44)).material(Tex::Plastic, 1.6);
    let grime = matt(mix_color(dark, 0x554a3b, 0.36));
    let (hw, hd) = (0.62f32, 0.38f32);
    let mut base = vec![
        // the body is two overlapping boxes plus four round corners
        cuboid(1.24, 0.6, 0.92, blue, 0.0, 0.32, 0.0),
        cuboid(1.46, 0.6, 0.7, blue, 0.0, 0.32, 0.0),
        // a dark foot band and a white rim
        cuboid(1.48, 0.09, 0.94, navy, 0.0, 0.05, 0.0),
        cuboid(1.5, 0.05, 0.98, white, 0.0, 0.625, 0.0),
    ];
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        base.push(cyl(0.11, 0.11, 0.6, 10, blue, sx * hw, 0.32, sz * hd));
    }
    // finger slots on the ends
    for sx in [-1.0f32, 1.0] {
        base.push(cuboid(0.05, 0.12, 0.36, navy, sx * 0.745, 0.42, 0.0));
    }
    // the fat hinges at the back
    for sx in [-1.0f32, 1.0] {
        base.push(cyl(0.055, 0.055, 0.2, 8, grey, sx * 0.45, 0.64, -0.47).turn(0.0, 0.0, HALF_PI));
    }
    // stickers on the front (z is the front face)
    let z = 0.468;
    base.push(cuboid(0.36, 0.2, 0.012, matt(0xe8443a), -0.4, 0.38, z));
    base.push(cuboid(0.2, 0.2, 0.012, matt(0xf2c230), 0.12, 0.3, z).turn(0.0, 0.0, 0.5));
    base.push(cuboid(0.3, 0.12, 0.012, matt(0x2e9e4f), 0.42, 0.44, z));
    base.push(cuboid(0.22, 0.1, 0.012, white, 0.45, 0.22, z).turn(0.0, 0.0, -0.12));
    let fine_detail_start = base.len();
    // Sun-faded abrasion at the four front corners, plus short scratches that follow the plastic.
    for sx in [-1.0f32, 1.0] {
        for y in [0.14f32, 0.52] {
            base.push(
                cuboid(0.085, 0.035, 0.009, faded_plastic, sx * 0.68, y, 0.473).turn(
                    0.0,
                    0.0,
                    sx * -0.28,
                ),
            );
        }
        base.push(
            cuboid(0.12, 0.012, 0.009, deep_scuff, sx * 0.57, 0.27, 0.474).turn(
                0.0,
                0.0,
                sx * 0.16,
            ),
        );
        base.push(
            cuboid(0.1, 0.01, 0.009, faded_plastic, sx * 0.49, 0.47, 0.474).turn(
                0.0,
                0.0,
                sx * -0.12,
            ),
        );
    }
    // Dirt caught where the body meets the darker foot band.
    for (x, w) in [
        (-0.48f32, 0.16f32),
        (-0.16, 0.11),
        (0.31, 0.2),
        (0.58, 0.08),
    ] {
        base.push(cuboid(w, 0.025, 0.009, grime, x, 0.105, 0.474));
    }
    // the lid, local to ESKY_PIVOT: a slab with a raised blue plate and an arched handle
    let mut lid = vec![
        cuboid(1.5, 0.12, 0.98, white, 0.0, 0.06, 0.49),
        cuboid(1.12, 0.07, 0.62, blue, 0.0, 0.14, 0.49),
        cuboid(1.5, 0.06, 0.08, navy, 0.0, 0.03, 0.97),
    ];
    let lid_detail_start = lid.len();
    // A pair of worn corners on the lid's blue inset and a rubbed edge near the handle.
    for sx in [-1.0f32, 1.0] {
        lid.push(cuboid(
            0.12,
            0.008,
            0.055,
            faded_plastic,
            sx * 0.46,
            0.18,
            0.73,
        ));
    }
    lid.push(cuboid(0.2, 0.008, 0.018, deep_scuff, 0.25, 0.18, 0.48));
    lid.push(
        Part::new(
            Shape::Torus {
                r: 0.2,
                tube: 0.045,
                radial: 6,
                tubular: 12,
                arc: PI,
            },
            navy,
        )
        .at(0.0, 0.17, 0.49),
    );
    let mut base = looks::mark_hero(base);
    let mut lid = looks::mark_hero(lid);
    // Small abrasions should read as marks in the plastic, not as separate outlined shapes.
    for part in &mut base[fine_detail_start..] {
        part.hero = false;
    }
    for part in &mut lid[lid_detail_start..] {
        part.hero = false;
    }
    (base, lid)
}

/// The toy in slot `k` of the chest (the sizes cycle: classic, mini, jumbo).
pub fn chest_toy(k: usize) -> Vec<Part> {
    let v = DildoVariant::ALL[k % DildoVariant::ALL.len()];
    let toy = looks::dildo_skin(
        v,
        looks::DildoSkin::ALL[(k * 2 + 1) % looks::DildoSkin::ALL.len()],
    );
    let (at, rot, s) = chest_toy_place(k);
    place(toy, at, rot, s)
}

/// Which size is in slot `k`, and where it stands in the chest (local to the chest) and how it is
/// turned and scaled. They are bigger than before (0.9, was 0.52) so they stick well out of the
/// esky and read from a distance.
pub fn chest_toy_variant(k: usize) -> DildoVariant {
    DildoVariant::ALL[k % DildoVariant::ALL.len()]
}

pub fn chest_toy_place(k: usize) -> (V3, Quat, f32) {
    (
        V3::new(-0.42 + k as f32 * 0.42, 0.62, 0.1),
        // leaning a little forward (towards the front), never back into the lid
        Quat::from_euler_xyz(0.32, 0.0, (k as f32 - 1.0) * 0.28),
        0.9,
    )
}

/// A team's colour (the browser game's `TEAMS` table).
pub fn team_colour(t: crate::teams::Team) -> u32 {
    use crate::teams::Team::*;
    match t {
        Red => 0xe8443a,
        Blue => 0x2f7fe0,
        Green => 0x2e9e4f,
        Yellow => 0xf2b705,
        Wildcard => 0xf2c230,
    }
}

/// The little flag on a Heist teddy: a pole and a pennant in its team's colour (local to the
/// teddy; the browser game sets it 0.22 up).
pub fn teddy_flag(team: crate::teams::Team) -> Vec<Part> {
    let parts = vec![
        cyl(0.015, 0.015, 0.32, 6, matt(0x3b2a1a), 0.0, 0.16, 0.0),
        Part::new(
            Shape::Cone {
                r: 0.09,
                h: 0.14,
                seg: 4,
            },
            matt(team_colour(team)),
        )
        .at(0.05, 0.28, 0.0)
        .turn(0.0, 0.0, HALF_PI),
    ];
    place(parts, V3::new(0.0, 0.22, 0.0), Quat::IDENTITY, 1.0)
}

/// Floor positions for the dripping pipe joints. These are visual only.
pub fn tunnel_seeps(teams: usize) -> impl Iterator<Item = V3> {
    use crate::passage::{DEPTH, HATCH};
    crate::passage::exits(teams).enumerate().map(|(i, exit)| {
        let axis = (exit - HATCH).normalised();
        HATCH + axis * (9.0 + i as f32 * 2.1) + V3::new(axis.z * 1.18, -DEPTH, -axis.x * 1.18)
    })
}

fn tunnel_finishes(parts: &mut Vec<Part>, teams: usize) {
    use crate::passage::{DEPTH, HATCH, RAMP, WIDTH};
    let metal = matt(0x354344).unlit().no_shadow();
    let rust = matt(0x8b5b43).unlit().no_shadow();
    let bracket = matt(0xa48b6d).unlit().no_shadow();
    let amber = matt(0xffcc83).unlit().no_shadow();
    let sign = |tex, w, h| Part::new(Shape::Quad { w, h },
        matt(0xffffff).textured(tex).unlit().no_shadow());
    let lamp_pool = matt(0xffffff).textured(Tex::TunnelLampPool).unlit().see_through(0.999).no_shadow();

    // Drop-in junction: ladder rails wrap the entry and a small plaque sits below the lip.
    for x in [-0.48, 0.48] {
        parts.push(cuboid(0.085, 2.05, 0.095, rust, HATCH.x + x, -1.37, HATCH.z + 1.44));
    }
    for rung in 0..6 {
        parts.push(cuboid(0.92, 0.055, 0.062, bracket, HATCH.x, -0.47 - rung as f32 * 0.35, HATCH.z + 1.44));
    }
    let axes: Vec<_> = crate::passage::exits(teams).map(|end| (end - HATCH).normalised()).collect();
    let toward = [V3::new(0., 0., 1.), V3::new(1., 0., 0.), V3::new(0., 0., -1.), V3::new(-1., 0., 0.)]
        .into_iter()
        .min_by(|a, b| {
            let nearest = |side: V3| axes.iter().map(|axis| side.dot(*axis)).fold(-1.0, f32::max);
            nearest(*a).total_cmp(&nearest(*b))
        }).unwrap();
    let plaque = HATCH + toward * 3.71;
    parts.push(sign(Tex::TunnelDazza, 1.91, 0.537)
        .at(plaque.x, -1.96, plaque.z).turn(0.0, toward.x.atan2(toward.z) + PI, 0.0));

    for (i, end) in crate::passage::exits(teams).enumerate() {
        let delta = end - HATCH;
        let length = delta.horiz_len();
        let flat = length - RAMP;
        let axis = delta * (1.0 / length);
        let yaw = axis.x.atan2(axis.z);
        let across = V3::new(axis.z, 0.0, -axis.x);
        let point = |x, y, z| HATCH + across * x + V3::new(0.0, y, 0.0) + axis * z;
        let beam = |w, h, d, surface, at: V3| cuboid(w, h, d, surface, at.x, at.y, at.z).turn(0.0, yaw, 0.0);
        let paint = matt([0xf47862, 0x78b9ef, 0x84cc9a, 0xffd571][i]).unlit().no_shadow();
        // Pipe runs and coloured skirting. The latter sits flush against the wall at foot level.
        parts.push(rod(point(1.18, -0.91, 4.55), point(1.18, -0.91, flat - 0.3), 0.17, rust));
        parts.push(rod(point(-1.27, -0.74, 4.55), point(-1.27, -0.74, flat - 0.3), 0.055, bracket));
        for side in [-1.0, 1.0] {
            parts.push(beam(0.055, 0.13, flat - 4.05, paint, point(side * 1.414, -4.28, (flat + 4.05) * 0.5)));
        }

        let label = [Tex::TunnelRed, Tex::TunnelBlue, Tex::TunnelGreen, Tex::TunnelYellow][i];
        for along in [4.48, flat - 0.96] {
            let face = point(0.0, -1.38, along);
            parts.push(beam(2.30, 0.66, 0.08, metal, face));
            let face = face - axis * 0.051;
            parts.push(sign(label, 2.25, 0.633).at(face.x, face.y, face.z).turn(0.0, yaw + PI, 0.0));
        }

        let mut along = 5.2;
        while along < flat - 1.7 {
            parts.push(beam(WIDTH, 0.18, 0.29, metal, point(0.0, -0.39, along)));
            for side in [-1.0, 1.0] {
                parts.push(beam(0.18, 4.12, 0.28, metal, point(side * 1.49, -2.38, along)));
            }
            parts.push(beam(0.90, 0.10, 0.39, metal, point(0.0, -0.51, along)));
            parts.push(beam(0.64, 0.048, 0.23, amber, point(0.0, -0.573, along)));
            for guard in [-0.24, 0.0, 0.24] {
                parts.push(beam(0.035, 0.034, 0.27, metal, point(guard, -0.601, along)));
            }
            let glow = point(0.0, -DEPTH + 0.018, along);
            let mut pool = Part::new(Shape::Quad { w: 2.83, h: 4.15 }, lamp_pool).at(glow.x, glow.y, glow.z);
            pool.rot = Quat::from_euler_xyz(0.0, yaw, 0.0).mul(Quat::from_euler_xyz(-HALF_PI, 0.0, 0.0));
            parts.push(pool);
            for side in [-1.0, 1.0] {
                let tip = point(side * 0.178, -DEPTH + 0.025, along + 1.34);
                parts.push(beam(0.12, 0.012, 0.63, paint, tip).turn(0.0, yaw - side * 0.63, 0.0));
            }
            along += 9.0;
        }
    }

    for at in tunnel_seeps(teams) {
        let puddle = cyl(0.34, 0.34, 0.012, 16, matt(0x3b4d4b).unlit().no_shadow(),
            at.x, at.y + 0.021, at.z);
        parts.push(puddle);
    }
}

/// The Teddy Heist arena: walls, steps and crates, and for each base the coloured banking pad,
/// its ring, a light beam, a flag pole with a flag and a ball on top. The big scoreboard cube is
/// drawn by the game (its writing changes).
pub fn heist_look(teams: usize) -> Vec<Part> {
    heist_look_variant(teams, 0)
}

pub fn heist_look_variant(teams: usize, variant: usize) -> Vec<Part> {
    use crate::heist::{self, Tint};
    let mut v = Vec::new();
    heist_art::dress(&mut v, teams);
    // The turf and soil share one opening and uninterrupted world-space turf UVs.
    for (margin, height, material) in [
        (7.0, 0.005, matt(0x98785b).no_shadow().ground()),
        (0.0, 0.015, matt(0xffdfb6).textured(Tex::HeistTurf).no_shadow().ground()),
    ] {
        let x = heist::ARENA_A + margin;
        let z = heist::ARENA_B + margin;
        v.push(Part::new(Shape::Ground {
            x0: -x, x1: x, z0: -z, z1: z,
            hole: (2.15, 5.15, 2.15, 5.15),
            per_m: 1.0 / 16.0,
        }, material).at(0.0, height, 0.0));
    }
    // A rust-red apron gives the central scoreboard a landmark visible over maze walls.
    v.push(cuboid(7.0, 1.35, 7.0, matt(0x704437).unlit().no_shadow(), 0.0, 6.825, 0.0));
    for side in 0..4 {
        let yaw = side as f32 * HALF_PI;
        v.push(Part::new(
            Shape::Quad { w: 6.76, h: 1.24 },
            matt(0xffffff).textured(Tex::PostcardHeist).unlit().no_shadow(),
        ).at(yaw.sin() * 3.515, 6.825, yaw.cos() * 3.515).turn(0.0, yaw, 0.0));
    }
    // Reclaimed loading lanes around the square. Supply paint stays flush
    // with the ground and the panels sit on the perimeter walls.
    let hall_colours = [0xc88f55, 0x659d99, 0xbfaa65, 0x9385ad];
    for (index, (x, z)) in heist::outer_supply_spots().enumerate() {
        let side = index % 4;
        let tint = hall_colours[side];
        let trim = matt(tint).unlit().no_shadow();
        let yaw = side as f32 * HALF_PI;
        for edge in [-1.0, 1.0] {
            let offset = V3::new(edge * 0.88 * yaw.cos(), 0.0, edge * 0.88 * yaw.sin());
            v.push(cuboid(0.13, 0.022, 1.55, trim, x + offset.x, 0.023, z + offset.z)
                .turn(0.0, yaw, 0.0));
        }
        let (panel_x, panel_z) = match side {
            0 => (x, -heist::ARENA_B + 0.18),
            1 => (heist::ARENA_A - 0.18, z),
            2 => (x, heist::ARENA_B - 0.18),
            _ => (-heist::ARENA_A + 0.18, z),
        };
        v.push(cuboid(2.0, 0.74, 0.09, matt(0x253638), panel_x, 2.35, panel_z)
            .turn(0.0, yaw, 0.0));
        let inward = V3::new(-yaw.sin(), 0.0, yaw.cos());
        let tangential = V3::new(yaw.cos(), 0.0, -yaw.sin());
        // Raised service panels with a recessed kick plate and three pressed ribs.
        let backing = matt(if side % 2 == 0 { 0x52615d } else { 0x465a61 });
        v.push(cuboid(3.1, 0.92, 0.12, backing, panel_x, 0.86, panel_z)
            .turn(0.0, yaw, 0.0));
        for offset in [-1.39, 0.0, 1.39] {
            let at = tangential * offset + inward * 0.075;
            v.push(cuboid(0.07, 0.83, 0.07, matt(0x778682),
                panel_x + at.x, 0.86, panel_z + at.z).turn(0.0, yaw, 0.0));
        }
        for (height, colour) in [(0.34, 0x283a3a), (1.37, tint)] {
            let at = inward * 0.075;
            v.push(cuboid(3.22, 0.09, 0.11, matt(colour),
                panel_x + at.x, height, panel_z + at.z).turn(0.0, yaw, 0.0));
        }
        if index / 4 % 2 == 0 {
            let at = inward * 0.09;
            v.push(cuboid(3.4, 0.14, 0.12, matt(0x27383a),
                panel_x + at.x, 2.88, panel_z + at.z).turn(0.0, yaw, 0.0));
        }
        for bar in 0..=side {
            let offset = tangential * ((bar as f32 - side as f32 * 0.5) * 0.29) + inward * 0.06;
            v.push(cuboid(0.17, 0.48, 0.045, trim,
                panel_x + offset.x, 2.35, panel_z + offset.z).turn(0.0, yaw, 0.0));
        }
    }
    let layout = include_str!("../../../../public/heist-layouts.js");
    let posters = [Tex::HeistPosterMissing, Tex::HeistPosterGumdrop, Tex::HeistPosterDazza, Tex::HeistPosterCorner, Tex::HeistPosterLost, Tex::HeistPosterReplay, Tex::HeistPosterSmoko];
    if let Some((_, mounts)) = layout.split_once("const heistPosterMounts = `") {
        for line in mounts.lines().take_while(|line| !line.starts_with('`')) {
            let mut fields = line.split_whitespace();
            if fields.next().and_then(|v| v.parse::<usize>().ok()) != Some(teams) {
                continue;
            }
            let index = fields.next().unwrap().parse::<usize>().unwrap();
            let mut coordinate = || fields.next().unwrap().parse::<f32>().unwrap();
            let (x, z, yaw) = (coordinate(), coordinate(), coordinate() * HALF_PI);
            v.push(Part::new(
                Shape::Quad { w: 2.65, h: 1.44 },
                matt(0xffffff).textured(posters[index]).unlit().see_through(0.999).no_shadow(),
            ).at(x, 1.69, z).turn(0.0, yaw, 0.0));
        }
    }
    let hatch=crate::passage::HATCH;
    // The round junction is wider than an arm. Keep the centre open where routes meet.
    v.push(cuboid(10.0,0.14,10.0,matt(0x4d4940).material(Tex::Concrete, 0.45).unlit().no_shadow(),hatch.x,-4.59,hatch.z));
    for (x,z,w,d) in [(-3.25,0.0,3.5,10.0),(3.25,0.0,3.5,10.0),(0.0,-3.25,3.0,3.5),(0.0,3.25,3.0,3.5)] {
        v.push(cuboid(w,0.16,d,matt(0x484e48).unlit(),hatch.x+x,-0.36,hatch.z+z));
    }
    // Close the junction between its tunnel mouths, leaving each walking lane open.
    let axes: Vec<_> = crate::passage::exits(teams)
        .map(|end| (end - hatch).normalised())
        .collect();
    let rim = |i| {
        let angle = i as f32 * 2.0 * PI / 48.0;
        V3::new(angle.sin() * 4.0, 0.0, angle.cos() * 4.0)
    };
    for i in 0..48 {
        let edge = rim(i + 1) - rim(i);
        let centre = (rim(i) + rim(i + 1)) * 0.5;
        if axes.iter().any(|axis| {
            axis.dot(centre) > 0.0 && (axis.x * centre.z - axis.z * centre.x).abs() < 1.72
        }) {
            continue;
        }
        v.push(cuboid(
            0.2, 4.25, edge.horiz_len() + 0.045, matt(0x515954).material(Tex::Concrete, 0.56).unlit().no_shadow(),
            hatch.x + centre.x, -2.375, hatch.z + centre.z,
        ).turn(0.0, edge.x.atan2(edge.z), 0.0));
    }
    for (end,team) in crate::passage::exits(teams).zip(heist::team_keys(teams)) {
        let delta=end-hatch;
        let len=delta.horiz_len();
        let yaw=delta.x.atan2(delta.z);
        let axis=delta*(1.0/len);
        let dep=crate::passage::DEPTH;
        let ramp=crate::passage::RAMP;
        let mid=hatch+axis*((len-ramp)*0.5);
        let ceiling=hatch+axis*((len-ramp+3.0)*0.5);
        v.push(cuboid(3.0,0.10,len-ramp-3.0,matt(0x514b41).unlit().no_shadow(),ceiling.x,-0.27,ceiling.z).turn(0.0,yaw,0.0));
        let paint=matt(team_colour(*team)).unlit();
        v.push(cuboid(3.0,0.12,len-ramp,matt(0x6b6254).material(Tex::Concrete, 0.5).unlit().no_shadow(),mid.x,-dep-0.06,mid.z).turn(0.0,yaw,0.0));
        for side in [-1.0,1.0] {
            v.push(cuboid(0.15,dep-0.35,len-3.0,matt(0x626b64).material(Tex::Concrete, 0.48).unlit().no_shadow(),hatch.x+axis.x*(len+3.0)*0.5+side*axis.z*1.5,-(dep+0.35)*0.5,hatch.z+axis.z*(len+3.0)*0.5-side*axis.x*1.5).turn(0.0,yaw,0.0));
        }
        let mid=end-axis*(ramp*0.5);
        let turn = Quat::from_euler_xyz(0.0, yaw, 0.0).mul(Quat::from_euler_xyz(-dep.atan2(ramp), 0.0, 0.0));
        let ramp_tint = mix_color(0x354143, team_colour(*team), 0.42);
        let mut slope = cuboid(3.0, 0.12, ramp.hypot(dep), matt(ramp_tint).material(Tex::Concrete, 0.6).unlit().no_shadow(),
            mid.x, -dep * 0.5 - 0.06, mid.z);
        slope.rot = turn;
        v.push(slope);
        for side in [-1.0, 1.0] {
            let mut edge = cuboid(0.13, 0.022, ramp.hypot(dep) - 0.22, paint.no_shadow(),
                mid.x + axis.z * side * 1.22, -dep * 0.5 + 0.018, mid.z - axis.x * side * 1.22);
            edge.rot = turn;
            v.push(edge);
        }
        let marker=hatch+axis*4.0;
        v.push(cuboid(1.5,0.03,1.2,paint,marker.x,-dep+0.02,marker.z).turn(0.0,yaw,0.0));
    }
    v.push(cuboid(3.0,0.12,3.0,matt(0x797a72).unlit(),hatch.x,-crate::passage::DEPTH-0.06,hatch.z));
    tunnel_finishes(&mut v, teams);
    for piece in heist::arena_for(teams, variant) {
        let c = piece.collider;
        let colour = match piece.tint {
            Tint::Team(t) => team_colour(t),
            Tint::Stone(light) => {
                if light {
                    0x80848b
                } else {
                    0x6d7178
                }
            }
            Tint::Crate(small) => {
                if small {
                    0x9a6a40
                } else {
                    0x8a5a36
                }
            }
            Tint::Maze(light) => {
                if light {
                    0xb68e5b
                } else {
                    0x31545a
                }
            }
        };
        if let Tint::Maze(light) = piece.tint {
            let width = c.x1 - c.x0;
            let depth = c.z1 - c.z0;
            let x = (c.x0 + c.x1) * 0.5;
            let z = (c.z0 + c.z1) * 0.5;
            let along_x = width > depth;
            let trim = matt(if light { 0x7b6648 } else { 0xbab898 });
            // Put a pale cap on each interior run for sightlines over the maze.
            // The flush trim follows the existing wall and has no separate collider.
            v.push(cuboid(width + 0.018, 0.21, depth + 0.018, matt(0xd5bb83), x, c.h - 0.10, z));
            for fraction in [-0.44, 0.0, 0.44] {
                let (w, d, px, pz) = if along_x {
                    (0.16, depth + 0.06, x + width * fraction, z)
                } else {
                    (width + 0.06, 0.16, x, z + depth * fraction)
                };
                v.push(cuboid(w, c.h + 0.05, d, trim, px, c.h * 0.5, pz));
                v.push(cuboid(w + 0.08, 0.28, d + 0.08, matt(0x454943), px, 0.14, pz));
            }
            // Each sector has a different stripe count, visible above junctions.
            let bands = 1 + usize::from(x > 0.0) + 2 * usize::from(z > 0.0);
            for i in 0..bands {
                let offset = i as f32 * 0.38 - 0.55;
                let (px, pz) = if along_x { (x + offset, z) } else { (x, z + offset) };
                v.push(cuboid(if along_x {0.22} else {width + 0.09}, 0.36,
                    if along_x {depth + 0.09} else {0.22}, matt(0xe6c578), px, c.h - 0.20, pz));
            }
        }
        v.push(cuboid(
            c.x1 - c.x0,
            c.h,
            c.z1 - c.z0,
            matt(colour),
            (c.x0 + c.x1) / 2.0,
            c.h / 2.0,
            (c.z0 + c.z1) / 2.0,
        ));
    }
    for (def, team) in heist::layout_for(teams, variant)
        .into_iter()
        .zip(heist::team_keys(teams))
    {
        use heist::Open;
        let col = team_colour(*team);
        let centre = V3::new(def.x, 0.0, def.z);
        let axis = (heist::gate(def) - centre).normalised();
        let right = V3::new(-axis.z, 0.0, axis.x);
        for side in [-1.0, 1.0] {
            let mark = centre + axis * 3.4 + right * (side * 2.12);
            v.push(cuboid(0.26, 0.025, 2.05, matt(0xe8d9b0).unlit().no_shadow(),
                mark.x, 0.025, mark.z).turn(0.0, axis.x.atan2(axis.z), 0.0));
        }
        let flat = |op: f32| matt(col).unlit().see_through(op).both_sides().no_shadow();
        // the coloured banking pad and its ring
        v.push(
            Part::new(
                Shape::Disc {
                    r: heist::BASE_RADIUS,
                    seg: 40,
                },
                flat(0.4),
            )
            .at(def.x, 0.03, def.z)
            .turn(-HALF_PI, 0.0, 0.0),
        );
        v.push(
            Part::new(
                Shape::Ring {
                    inner: heist::BASE_RADIUS - 0.3,
                    outer: heist::BASE_RADIUS,
                    seg: 48,
                },
                flat(0.9),
            )
            .at(def.x, 0.04, def.z)
            .turn(-HALF_PI, 0.0, 0.0),
        );
        // A fold gives the cloth a visible face even along the pole's east-west axis.
        let pole_height = 14.0;
        v.push(cyl(0.14, 0.18, pole_height, 10, matt(0xf2f2f2), def.x, pole_height * 0.5, def.z));
        let cloth = matt(col).unlit().both_sides().no_shadow();
        let fold = PI / 3.0;
        v.push(Part::new(Shape::Quad { w: 2.8, h: 2.0 }, cloth)
            .at(def.x + 1.4, pole_height - 1.1, def.z));
        v.push(Part::new(Shape::Quad { w: 1.8, h: 2.0 }, cloth)
            .at(def.x + 2.8 + 0.9 * fold.cos(), pole_height - 1.1, def.z - 0.9 * fold.sin())
            .turn(0.0, fold, 0.0));
        // A compact entrance sign makes the base and its banking purpose easier to spot. The
        // team-coloured board and warm lettering strokes stay above the doorway with no collider.
        let (dx, dz, yaw) = match def.open {
            Open::XPos => (1.0f32, 0.0f32, HALF_PI),
            Open::XNeg => (-1.0, 0.0, -HALF_PI),
            Open::ZPos => (0.0, 1.0, 0.0),
            Open::ZNeg => (0.0, -1.0, PI),
        };
        let board_x = def.x + dx * 3.18;
        let board_z = def.z + dz * 3.18;
        for side in [-1.0, 1.0] {
            let x = board_x + dz * side * 1.16;
            let z = board_z - dx * side * 1.16;
            v.push(cyl(0.11, 0.11, 0.78, 8, matt(col), x, 1.75, z));
            v.push(cuboid(0.24, 0.12, 0.24, matt(0xffdf92), x, 2.17, z));
        }
        v.push(
            Part::new(
                Shape::Quad { w: 2.1, h: 0.56 },
                matt(col).unlit().both_sides().no_shadow(),
            )
            .at(board_x, 1.72, board_z)
            .turn(0.0, yaw, 0.0),
        );
        for (y, width) in [(1.83f32, 1.46f32), (1.66, 1.12)] {
            v.push(
                Part::new(
                    Shape::Quad { w: width, h: 0.045 },
                    matt(0xf5d477).unlit().both_sides().no_shadow(),
                )
                .at(board_x + dx * 0.012, y, board_z + dz * 0.012)
                .turn(0.0, yaw, 0.0),
            );
        }
    }
    // the scoreboard's pole (the cube itself is the game's)
    v.push(cyl(0.3, 0.3, 7.5, 10, matt(0x284349), 0.0, 3.75, 0.0));
    for y in [1.1, 2.0, 2.9, 3.8, 4.7, 5.6] {
        v.push(cyl(0.312, 0.312, 0.34, 10, matt(0xefc177).no_shadow(), 0.0, y, 0.0));
    }
    v
}

/// A repeatable pseudo-random number from a grid corner (no state, so a rebuild gives the same).
fn hash2(ix: i32, iz: i32, salt: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x9E37_79B1)
        ^ (iz as u32).wrapping_mul(0x85EB_CA77)
        ^ salt.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Smooth value noise, 0 to 1, with features about `scale` metres across.
fn value_noise(x: f32, z: f32, scale: f32, salt: u32) -> f32 {
    let (fx, fz) = (x / scale, z / scale);
    let (ix, iz) = (fx.floor() as i32, fz.floor() as i32);
    let (tx, tz) = (fx - ix as f32, fz - iz as f32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (ux, uz) = (ease(tx), ease(tz));
    let a = hash2(ix, iz, salt);
    let b = hash2(ix + 1, iz, salt);
    let c = hash2(ix, iz + 1, salt);
    let d = hash2(ix + 1, iz + 1, salt);
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uz
}

/// How dry (0 = lush, 1 = bleached) the lawn is at a spot: big slow patches, drier towards the
/// edges and the sunny middle, with a few stubborn green patches that stay lush.
pub fn lawn_dryness(x: f32, z: f32) -> f32 {
    let big = value_noise(x, z, 17.0, 1);
    let mid = value_noise(x, z, 6.0, 2);
    let edge = (x.abs() / W).max(z.abs() / D).clamp(0.0, 1.0);
    let base = 0.38 + 0.55 * big + 0.25 * (mid - 0.5) + 0.20 * edge * edge;
    // a handful of green patches (round the pool and the hose spot, plus noise-picked ones)
    let green = value_noise(x + 40.0, z - 17.0, 9.0, 3);
    let patch = ((green - 0.62) * 6.0).clamp(0.0, 1.0);
    (base * (1.0 - 0.85 * patch)).clamp(0.0, 1.0)
}

/// The colour a lawn corner is multiplied by (over the green lawn picture).
pub fn lawn_tint(x: f32, z: f32) -> [f32; 3] {
    let d = lawn_dryness(x, z);
    let lush = [0.70, 0.86, 0.58];
    let dry = [1.28, 1.06, 0.56];
    let t = [0, 1, 2].map(|i| lush[i] + (dry[i] - lush[i]) * d);
    let sat = f32::from_bits(LAWN_SAT.load(std::sync::atomic::Ordering::Relaxed));
    if (sat - 1.0).abs() < 1e-4 {
        return t;
    }
    let lum = 0.299 * t[0] + 0.587 * t[1] + 0.114 * t[2];
    t.map(|c| lum + (c - lum) * sat)
}

/// One soft patch of bare earth: a squashed, turned ellipse in one of a few earthy tones.
#[derive(Clone, Copy, Debug)]
pub struct DirtSpot {
    pub x: f32,
    pub z: f32,
    pub rx: f32,
    pub rz: f32,
    pub turn: f32,
    /// 0 = pale dust, 1 = dark damp earth.
    pub tone: f32,
}

/// Worn dirt, placed the way it really wears: along the paths people walk (back door to the bar,
/// the BBQ, the Hills Hoist and woodpile), in a wider scuffed patch where people stand (bar,
/// BBQ, hoist, under the trampoline), and a few ragged bare patches that creep in from the
/// fence lines. Each patch is a cluster of overlapping ellipses of different sizes and tones so no
/// edge is a neat circle.
pub fn dirt_spots(seed: u64) -> Vec<DirtSpot> {
    let mut rng = Rng::new(seed ^ 0xD127);
    let mut v = Vec::new();
    let mut spot = |rng: &mut Rng, x: f32, z: f32, r: f32, tone: f32| {
        v.push(DirtSpot {
            x,
            z,
            rx: r * rng.range(0.8, 1.35),
            rz: r * rng.range(0.6, 1.0),
            turn: rng.range(0.0, PI),
            tone: (tone + rng.range(-0.2, 0.2)).clamp(0.0, 1.0),
        });
    };
    // paths: a wandering line of small overlaps, widest and darkest in the middle of each leg
    let paths: [&[(f32, f32)]; 3] = [
        &[(3.0, -23.8), (1.0, -20.0), (-4.0, -17.0), (-8.7, -16.4)],
        &[(3.0, -23.8), (3.2, -16.0), (1.5, -8.0), (0.4, 2.2)],
        &[(-8.7, -16.4), (-14.0, -10.0), (-13.5, -4.5)],
    ];
    for pts in paths {
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            let n = (len / 0.9).ceil() as usize;
            for k in 0..n {
                let t = k as f32 / n as f32;
                // the line wanders a little, side to side
                let wob = (t * 6.0 + a.0).sin() * 0.3;
                let (nx, nz) = ((b.1 - a.1) / len, -(b.0 - a.0) / len);
                let mid = 1.0 - (2.0 * t - 1.0).abs() * 0.4;
                let (j1, j2, rr) = (
                    rng.range(-0.3, 0.3),
                    rng.range(-0.3, 0.3),
                    rng.range(0.6, 1.0),
                );
                spot(
                    &mut rng,
                    a.0 + (b.0 - a.0) * t + nx * (wob + j1),
                    a.1 + (b.1 - a.1) * t + nz * (wob + j2),
                    rr * mid,
                    0.5,
                );
            }
        }
    }
    // where people stand about: a core of dark earth with scuffed pale dust round it
    for (x, z, r) in [
        (0.0, -18.8, 2.4),
        (-8.7, -16.8, 2.2),
        (0.0, 3.0, 1.8),
        (TRAMP_X, TRAMP_Z, TRAMP_R + 0.6),
    ] {
        for _ in 0..4 {
            let a = rng.range(0.0, 2.0 * PI);
            let d = rng.range(0.3, 1.0) * r * 0.5;
            let rr = r * rng.range(0.45, 0.75);
            spot(&mut rng, x + a.cos() * d, z + a.sin() * d, rr, 0.7);
        }
        for _ in 0..5 {
            let a = rng.range(0.0, 2.0 * PI);
            let d = r * rng.range(0.7, 1.2);
            let rr = r * rng.range(0.25, 0.5);
            spot(&mut rng, x + a.cos() * d, z + a.sin() * d, rr, 0.2);
        }
    }
    // ragged bare patches creeping in from the fence lines and a couple out in the open
    for _ in 0..7 {
        let side = rng.index(4);
        let (x, z) = match side {
            0 => (rng.range(-W + 3.0, W - 3.0), -D + rng.range(1.0, 3.5)),
            1 => (rng.range(-W + 3.0, W - 3.0), D - rng.range(1.0, 3.5)),
            2 => (-W + rng.range(1.0, 3.5), rng.range(-D + 3.0, D - 3.0)),
            _ => (W - rng.range(1.0, 3.5), rng.range(-D + 3.0, D - 3.0)),
        };
        if (POOL_X0 - 3.0..POOL_X1 + 3.0).contains(&x)
            && (POOL_Z0 - 3.0..POOL_Z1 + 3.0).contains(&z)
        {
            continue;
        }
        for _ in 0..rng.index(3) + 3 {
            let (dx, dz, rr) = (
                rng.range(-1.6, 1.6),
                rng.range(-1.6, 1.6),
                rng.range(0.5, 1.4),
            );
            spot(&mut rng, x + dx, z + dz, rr, 0.35);
        }
    }
    v
}

/// Blend two plain colours (`t` 0 = `a`, 1 = `b`).
fn mix_colour(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        (x + (y - x) * t).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// One neighbour's house (visual only, outside the fence): a plain box with a gable roof, a few
/// windows, a door, sometimes a chimney or a tank. Built facing +z, `w` wide and `d` deep.
fn neighbour_house(rng: &mut Rng, w: f32, d: f32, style: usize) -> Vec<Part> {
    let walls = [
        0xf1e6cc_u32,
        0xe9d9b8,
        0xd8e0e2,
        0xe8c9b8,
        0xcfd9c0,
        0xf4efe2,
        0xc9d3dc,
        0xe5d2a8,
    ];
    let roofs = [
        0x9a4636_u32,
        0x7a4a3c,
        0x5f6b72,
        0x6b7a5a,
        0x8a3f33,
        0x4f5a66,
    ];
    let wall = walls[rng.index(walls.len())];
    let roof = roofs[rng.index(roofs.len())];
    let h = if style == 1 { 3.5 } else { rng.range(3.4, 4.2) };
    // The row alternates between the green twin-gable bungalow, squat hipped brick house,
    // and the shallow single-slope extension instead of repeating one roof silhouette.
    let a: f32 = match style { 1 => 0.26, 2 => 0.23, _ => 0.42 };
    let slab_d = (d * 0.5 + 0.7) / a.cos();
    let rise = d * 0.25 * a.tan();
    let wall_surface = if style == 1 {
        matt(wall).textured(Tex::Brick).repeating(w * 0.7, 1.4)
    } else {
        matt(wall).textured(Tex::Weatherboard).repeating(w * 0.5, 2.5)
    };
    let mut v = vec![
        cuboid(w, h, d, wall_surface, 0.0, h / 2.0, 0.0),
    ];
    if style == 2 {
        v.push(cuboid(w + 1.2, 0.16, d + 1.5, matt(roof).textured(Tex::Corrugated).repeating(w * 0.5, 2.0),
            0.0, h + rise * 0.55, 0.0).turn(-a, 0.0, 0.0));
        // Deep fascia and a single high rear parapet make the extension read as a lean-to.
        v.push(cuboid(w + 1.3, 0.20, 0.18, matt(roof), 0.0, h + rise + 0.08, -d * 0.5 - 0.54));
        v.push(cuboid(w + 1.0, 0.12, 0.16, matt(0x858e8c).material(Tex::Metal, 1.1),
            0.0, h - 0.06, d * 0.5 + 0.55));
    } else if style == 1 {
        // A low four-sided roof on the brick bungalow, with shallow hips at both ends.
        v.push(cuboid(w + 0.9, 0.16, slab_d, matt(roof).textured(Tex::Corrugated).repeating(w * 0.5, 2.0),
            0.0, h + rise + 0.08, d * 0.25).turn(a, 0.0, 0.0));
        v.push(cuboid(w + 0.9, 0.16, slab_d, matt(shade_surface(matt(roof), 0.92).color),
            0.0, h + rise + 0.08, -d * 0.25).turn(-a, 0.0, 0.0));
        for side in [-1.0f32, 1.0] {
            v.push(cuboid(0.18, 0.16, d * 0.7, matt(roof), side * (w * 0.5 - 0.35),
                h + rise * 0.45, 0.0).turn(0.0, 0.0, side * 0.18));
        }
    } else {
        v.push(cuboid(w + 0.9, 0.15, slab_d, matt(roof).textured(Tex::Corrugated).repeating(w * 0.5, 2.0),
            0.0, h + rise + 0.08, d * 0.25).turn(a, 0.0, 0.0));
        v.push(cuboid(w + 0.9, 0.15, slab_d, matt(shade_surface(matt(roof), 0.92).color),
            0.0, h + rise + 0.08, -d * 0.25).turn(-a, 0.0, 0.0));
        // The bungalow gets a short perpendicular porch gable behind its main ridge.
        v.push(cuboid(w * 0.48, 0.13, d * 0.72, matt(roof), -w * 0.23,
            h + rise * 0.55, d * 0.18).turn(-0.18, 0.0, 0.0));
    }
    if style != 2 {
        // Close the gables beneath styles 0 and 1; the lean-to extension has no gable end.
        v.push(cuboid(w, rise * 1.1, d * 0.5,
            matt(shade_surface(matt(wall), 0.96).color), 0.0, h + rise * 0.5, 0.0));
    }
    let n = ((w / 4.5) as usize).max(2);
    for i in 0..n {
        let x = -w / 2.0 + w * (i as f32 + 0.5) / n as f32;
        if i == n / 2 {
            v.push(cuboid(
                1.0,
                2.1,
                0.1,
                matt(0x6f4a30),
                x,
                1.05,
                d / 2.0 + 0.02,
            ));
        } else {
            v.push(cuboid(
                1.7,
                1.3,
                0.08,
                matt(0xeeeadc),
                x,
                2.0,
                d / 2.0 + 0.02,
            ));
            v.push(cuboid(
                1.45,
                1.05,
                0.1,
                matt(0x2d4b66),
                x,
                2.0,
                d / 2.0 + 0.03,
            ));
        }
    }
    if rng.chance(0.5) {
        v.push(cuboid(
            0.7,
            1.6,
            0.7,
            matt(0xb0705a),
            rng.range(-w * 0.3, w * 0.3),
            h + rise + 0.9,
            -d * 0.2,
        ));
    }
    if rng.chance(0.4) {
        v.push(cyl(
            1.0,
            1.0,
            2.2,
            14,
            matt(0x9fb0a4),
            w / 2.0 + 1.6,
            1.1,
            0.0,
        ));
    }
    // Practical Australian house details: gutters, square downpipes, corner boards and a low
    // brick footing stop the distant neighbours reading as plain boxes. These remain visual.
    let zinc = matt(0x929b96).material(Tex::Metal, 1.1);
    let trim = matt(shade_surface(matt(wall), 1.05).color);
    for z in [-d * 0.5 - 0.16, d * 0.5 + 0.16] {
        v.push(cuboid(w + 0.9, 0.10, 0.17, zinc, 0.0, h + 0.03, z));
        for x in (-((w * 0.42) as i32)..=((w * 0.42) as i32)).step_by(4) {
            v.push(cuboid(
                0.06,
                0.12,
                0.18,
                matt(0x68716d),
                x as f32,
                h - 0.035,
                z,
            ));
        }
    }
    for x in [-w * 0.5 - 0.08, w * 0.5 + 0.08] {
        for z in [-d * 0.5 - 0.18, d * 0.5 + 0.18] {
            v.push(cuboid(0.11, h - 0.15, 0.11, zinc, x, (h - 0.15) * 0.5, z));
            for y in [0.75f32, 1.8, 2.9] {
                if y < h - 0.15 {
                    v.push(cuboid(0.16, 0.045, 0.15, matt(0x767c76), x, y, z));
                }
            }
            v.push(cuboid(0.18, h, 0.15, trim, x, h * 0.5, z));
        }
    }
    v.push(cuboid(
        w - 0.25,
        0.18,
        d - 0.25,
        matt(0xb4a991).material(Tex::Concrete, 0.8),
        0.0,
        0.09,
        0.0,
    ));
    // Weather strips beneath the existing windows, split panes and slightly uneven timber sills.
    for i in 0..n {
        if i == n / 2 {
            continue;
        }
        let x = -w / 2.0 + w * (i as f32 + 0.5) / n as f32;
        v.push(cuboid(1.82, 0.07, 0.14, trim, x, 1.32, d / 2.0 + 0.11));
        v.push(cuboid(0.045, 1.16, 0.025, trim, x, 2.0, d / 2.0 + 0.105));
        v.push(cuboid(1.5, 0.045, 0.025, trim, x, 2.0, d / 2.0 + 0.105));
        v.push(cuboid(
            0.025,
            1.0,
            0.012,
            matt(0xc7d6d5),
            x,
            2.0,
            d / 2.0 + 0.145,
        ));
    }
    // A modest entry awning with a faded edge and two narrow posts.
    let door_x = 0.0;
    let porch_z = d * 0.5 + 0.7;
    v.push(cuboid(
        2.15,
        0.11,
        1.25,
        matt(0x7d6751).material(Tex::Wood, 1.4),
        door_x,
        h.min(3.0) - 0.10,
        porch_z,
    ));
    v.push(cuboid(
        2.30,
        0.055,
        1.32,
        matt(roof).material(Tex::Corrugated, 1.5),
        door_x,
        h.min(3.0) - 0.025,
        porch_z,
    ));
    for x in [-0.92f32, 0.92] {
        v.push(cuboid(
            0.10,
            h.min(3.0) - 0.18,
            0.10,
            matt(0x806447).material(Tex::Wood, 1.1),
            x,
            (h.min(3.0) - 0.18) * 0.5,
            porch_z + 0.47,
        ));
    }
    v.push(cuboid(
        1.28,
        0.09,
        0.50,
        matt(0xb4a48a).material(Tex::Concrete, 0.8),
        door_x,
        0.045,
        d * 0.5 + 0.24,
    ));
    // A couple of small dark vents give the roofline a useful break in the long wall.
    for x in [-w * 0.28, w * 0.29] {
        v.push(cuboid(
            0.52,
            0.27,
            0.045,
            matt(0x6f7772),
            x,
            h - 0.82,
            d * 0.5 + 0.065,
        ));
        for y in [h - 0.90, h - 0.82, h - 0.74] {
            v.push(cuboid(
                0.40,
                0.018,
                0.015,
                matt(0x3c4541),
                x,
                y,
                d * 0.5 + 0.095,
            ));
        }
    }
    v
}

/// Where the neighbours' houses stand: (x, z, which way it faces, width, depth). A row each side
/// of the yard, a row behind the front fence and a row behind our own house, with a bit of
/// jitter so they do not look stamped out.
pub fn neighbour_spots() -> Vec<(f32, f32, f32, f32, f32)> {
    let mut rng = Rng::new(0x4E16B0);
    let mut v = Vec::new();
    let mut add = |x: f32, z: f32, yaw: f32, w: f32, d: f32, rng: &mut Rng| {
        v.push((
            x + rng.range(-2.0, 2.0),
            z + rng.range(-2.0, 2.0),
            yaw + rng.range(-0.05, 0.05),
            w * rng.range(0.9, 1.15),
            d * rng.range(0.9, 1.1),
        ));
    };
    for z in [-14.0f32, 12.0] {
        add(50.0, z, -HALF_PI, 14.0, 9.0, &mut rng);
        add(-50.0, z + 3.0, HALF_PI, 14.0, 9.0, &mut rng);
    }
    for x in [-42.0f32, -14.0, 14.0, 42.0] {
        add(x, 41.0, PI, 14.0, 9.0, &mut rng);
    }
    for x in [-44.0f32, -16.0, 16.0, 44.0] {
        add(x, -50.0, 0.0, 14.0, 9.0, &mut rng);
    }
    v
}

fn neighbourhood(seed: u64) -> Vec<Part> {
    let mut rng = Rng::new(seed ^ 0x9E1_6B05);
    let mut v = Vec::new();
    for (index, (x, z, yaw, w, d)) in neighbour_spots().into_iter().enumerate() {
        let house = neighbour_house(&mut rng, w, d, index % 3);
        v.extend(place(house, V3::new(x, 0.0, z), turn_y(yaw), 1.0));
    }
    v
}

/// A soft dark or pale patch lying on the ground (a see-through disc with a soft edge), `rx` and
/// `rz` wide, turned by `yaw`. `y` is its height above the ground: every kind of patch has its own
/// height so two of them never sit in exactly the same plane (that flickered before).
fn ground_patch(x: f32, z: f32, rx: f32, rz: f32, yaw: f32, col: u32, alpha: f32, y: f32) -> Part {
    Part::new(
        Shape::Disc { r: 1.0, seg: 12 },
        matt(col)
            .textured(Tex::SoftDot)
            .see_through(alpha)
            .no_shadow(),
    )
    .at(x, y, z)
    .turn(-HALF_PI, 0.0, yaw)
    .stretch(rx, rz, 1.0)
}

/// A little tuft of dry grass or weed.
fn tuft(rng: &mut Rng, x: f32, z: f32, c: u32) -> Vec<Part> {
    let mut v = Vec::new();
    for _ in 0..(3 + rng.index(3)) {
        let (h, r) = (rng.range(0.16, 0.4), rng.range(0.025, 0.05));
        let (a, tilt) = (rng.range(0.0, 2.0 * PI), rng.range(0.1, 0.5));
        v.push(
            Part::new(
                Shape::Cone {
                    r: 0.04,
                    h: 0.3,
                    seg: 4,
                },
                matt(c),
            )
            .at(
                x + rng.range(-0.08, 0.08),
                h / 2.0,
                z + rng.range(-0.08, 0.08),
            )
            .turn(tilt * a.cos(), 0.0, tilt * a.sin())
            .stretch(r / 0.04, h / 0.3, r / 0.04)
            .no_shadow_part(),
        );
    }
    v
}

/// The ground "story" round the props (step 2c, A4.2 to A4.6): dirt and weeds at the foot of the
/// fence, grease and scraps round the BBQ, a worn dark patch and weeds under the tyres, a wet
/// band and left-behind towels and thongs round the pool, and soft blob shadows under the bigger
/// props where the screen-space shading misses. Flat and see-through, so it adds no collision.
fn ground_story(seed: u64) -> Vec<Part> {
    let mut rng = Rng::new(seed ^ 0x570A1);
    let mut v = Vec::new();
    let dry = [0xcdb86e_u32, 0xb9a45c, 0xd8c47a];
    let green = [0x7f9a4a_u32, 0x6c8a3e];
    // A4.2: along each fence, a dark worn strip of earth at the foot, with weeds pushing through
    for (len, horizontal, cx, cz, sx, sz) in [
        (2.0 * W, true, 0.0, -D, 0.0, 1.0f32),
        (2.0 * W, true, 0.0, D, 0.0, -1.0),
        (2.0 * D, false, -W, 0.0, 1.0, 0.0),
        (2.0 * D, false, W, 0.0, -1.0, 0.0),
    ] {
        let n = (len / 1.7) as usize;
        for k in 0..n {
            let t = -len / 2.0 + len * (k as f32 + rng.range(0.2, 0.8)) / n as f32;
            let off = rng.range(0.25, 0.5);
            let (x, z) = if horizontal {
                (cx + t, cz + sz * off)
            } else {
                (cx + sx * off, cz + t)
            };
            let yaw = if horizontal { 0.0 } else { HALF_PI };
            let (rx, rz) = (rng.range(0.8, 1.3), rng.range(0.3, 0.5));
            v.push(ground_patch(
                x,
                z,
                rx,
                rz,
                yaw,
                0x4a3b24,
                rng.range(0.4, 0.65),
                0.008,
            ));
            if rng.chance(0.55) {
                let c = if rng.chance(0.7) {
                    dry[rng.index(3)]
                } else {
                    green[rng.index(2)]
                };
                let (x2, z2) = if horizontal {
                    (x + rng.range(-0.6, 0.6), cz + sz * rng.range(0.1, 0.35))
                } else {
                    (cx + sx * rng.range(0.1, 0.35), z + rng.range(-0.6, 0.6))
                };
                v.extend(tuft(&mut rng, x2, z2, c));
            }
        }
    }
    // A4.3: round the BBQ and the meat table: flattened, greasy ground, scraps and bottle caps
    for (x, z, rx, rz) in [
        (-6.0f32, -17.2f32, 1.5f32, 1.0f32),
        (-8.7, -17.6, 1.2, 0.9),
        (-7.3, -16.6, 1.8, 0.7),
    ] {
        v.push(ground_patch(
            x,
            z,
            rx,
            rz,
            rng.range(0.0, PI),
            0x6a5a38,
            0.5,
            0.010,
        ));
    }
    for _ in 0..7 {
        let (x, z) = (-7.2 + rng.range(-2.0, 2.0), -17.0 + rng.range(-1.0, 1.0));
        v.push(ground_patch(
            x,
            z,
            rng.range(0.15, 0.4),
            rng.range(0.12, 0.3),
            rng.range(0.0, PI),
            0x1f1810,
            rng.range(0.45, 0.7),
            0.012,
        ));
    }
    for k in 0..9 {
        let (x, z) = (-7.2 + rng.range(-2.2, 2.2), -17.0 + rng.range(-1.1, 1.1));
        match k % 3 {
            // a bottle cap
            0 => v.push(cyl(0.017, 0.017, 0.006, 8, matt(0xc9ced3), x, 0.006, z)),
            // a bit of sausage or steak that missed the plate
            1 => v.push(
                Part::new(
                    Shape::Cuboid {
                        w: 0.09,
                        h: 0.025,
                        d: 0.035,
                    },
                    matt(0x8a4a30),
                )
                .at(x, 0.014, z)
                .turn(0.0, rng.range(0.0, PI), 0.0)
                .no_shadow_part(),
            ),
            // an onion ring of grease-soaked bread
            _ => v.push(
                Part::new(
                    Shape::Cuboid {
                        w: 0.07,
                        h: 0.012,
                        d: 0.07,
                    },
                    matt(0xd7b777),
                )
                .at(x, 0.008, z)
                .turn(0.0, rng.range(0.0, PI), 0.0)
                .no_shadow_part(),
            ),
        }
    }
    // A4.4: the tyre stacks sit on a worn dark patch with weeds growing round them
    for (x, z) in [(12.0f32, 2.0f32), (13.2, 2.4)] {
        v.push(ground_patch(x, z, 0.85, 0.85, 0.0, 0x241c12, 0.6, 0.010));
        v.push(ground_patch(
            x + rng.range(-0.1, 0.1),
            z,
            1.3,
            1.2,
            0.5,
            0x3a2e1c,
            0.35,
            0.009,
        ));
        for _ in 0..3 {
            let a = rng.range(0.0, 2.0 * PI);
            let c = if rng.chance(0.6) {
                green[rng.index(2)]
            } else {
                dry[rng.index(3)]
            };
            v.extend(tuft(&mut rng, x + a.cos() * 0.75, z + a.sin() * 0.75, c));
        }
    }
    // Old oil freckles beside the mower and shed, kept tight to the fence-side work area.
    for (x, z, rx, rz, alpha) in [
        (18.0f32, -16.2f32, 0.38f32, 0.22f32, 0.38f32),
        (18.7, -15.9, 0.24, 0.16, 0.30),
    ] {
        v.push(ground_patch(x, z, rx, rz, 0.35, 0x24211b, alpha, 0.012));
    }
    // A4.5: the pool: a wet dark band all round and worn bare ground beyond it
    let (pw, pd) = (POOL_X1 - POOL_X0, POOL_Z1 - POOL_Z0);
    let (pcx, pcz) = ((POOL_X0 + POOL_X1) / 2.0, (POOL_Z0 + POOL_Z1) / 2.0);
    for side in [-1.0f32, 1.0] {
        for k in 0..6 {
            let t = -pw / 2.0 + pw * (k as f32 + 0.5) / 6.0;
            v.push(ground_patch(
                pcx + t,
                pcz + side * (pd / 2.0 + 0.65),
                1.55,
                0.6,
                0.0,
                0x39452a,
                0.55,
                0.014,
            ));
            v.push(ground_patch(
                pcx + t,
                pcz + side * (pd / 2.0 + 1.5),
                1.6,
                0.7,
                0.0,
                0xa89868,
                0.28,
                0.011,
            ));
        }
        for k in 0..4 {
            let t = -pd / 2.0 + pd * (k as f32 + 0.5) / 4.0;
            v.push(ground_patch(
                pcx + side * (pw / 2.0 + 0.65),
                pcz + t,
                0.6,
                1.1,
                0.0,
                0x39452a,
                0.55,
                0.014,
            ));
            v.push(ground_patch(
                pcx + side * (pw / 2.0 + 1.5),
                pcz + t,
                0.7,
                1.15,
                0.0,
                0xa89868,
                0.28,
                0.011,
            ));
        }
    }
    // towels left on the pool's edge (striped cloth) and a pair of thongs
    let towels = [
        (0xe8443a_u32, 0xf1ead8_u32, -22.5f32, 14.75f32, 0.2f32),
        (0x2f8ee8, 0xf4c20d, -19.0, 14.7, -0.15),
        (0x3fa9a0, 0xf1ead8, -15.2, 5.25, 0.3),
    ];
    for (a, b, x, z, yaw) in towels {
        let cloth = matt(a).material(Tex::Fabric, 2.5);
        v.push(cuboid(0.85, 0.035, 0.45, cloth, x, 0.02, z).turn(0.0, yaw, 0.0));
        // two stripes across it
        for sx in [-0.22f32, 0.22] {
            let o = V3::new(x + sx * yaw.cos(), 0.0, z - sx * yaw.sin());
            v.push(
                cuboid(
                    0.08,
                    0.037,
                    0.46,
                    matt(b).material(Tex::Fabric, 2.5),
                    o.x,
                    0.021,
                    o.z,
                )
                .turn(0.0, yaw, 0.0),
            );
        }
    }
    // Four worn concrete pavers form a believable footpath from the back step towards the BBQ.
    for (i, (x, z, yaw, tint)) in [
        (2.2f32, -21.2f32, -0.10f32, 0xcac3b4u32),
        (0.8, -20.2, 0.06, 0xbdb8aa),
        (-0.9, -19.3, -0.08, 0xc8c2b2),
        (-2.7, -18.6, 0.12, 0xbdb7a8),
    ]
    .into_iter()
    .enumerate()
    {
        v.push(
            cuboid(
                0.92,
                0.045,
                0.58,
                matt(tint).material(Tex::Concrete, 0.8),
                x,
                0.022 + i as f32 * 0.001,
                z,
            )
            .turn(0.0, yaw, 0.0)
            .bevel(0.025),
        );
        v.push(ground_patch(x, z, 0.70, 0.44, yaw, 0x806e4a, 0.16, 0.010));
    }
    for (k, (x, z, yaw)) in [(-24.6f32, 14.9f32, 0.5f32), (-24.2, 15.2, 2.2)]
        .into_iter()
        .enumerate()
    {
        v.push(
            Part::new(
                Shape::Sphere {
                    r: 0.12,
                    ws: 10,
                    hs: 6,
                },
                matt([0xf4c20d, 0xe8443a][k]),
            )
            .at(x, 0.012, z)
            .stretch(1.0, 0.1, 2.1)
            .turn(0.0, yaw, 0.0),
        );
    }
    // A4.6: soft blob shadows under the bigger props (shed, bins, bar, crates, woodpile, trampoline,
    // brick wall, tyres, table, hedge), a touch bigger than each one
    for (x, z, rx, rz, a) in [
        (22.5f32, -16.5f32, 3.0f32, 2.5f32, 0.45f32),
        (31.5, 19.5, 1.2, 0.9, 0.4),
        (0.0, -21.5, 2.5, 1.2, 0.4),
        (-25.5, -13.5, 1.5, 1.0, 0.4),
        (-12.0, -3.0, 1.9, 0.9, 0.35),
        (15.0, 12.0, 2.2, 2.2, 0.3),
        (20.0, -4.0, 2.7, 0.7, 0.35),
        (6.0, -16.5, 1.5, 1.0, 0.3),
        (-31.6, -3.0, 0.9, 4.8, 0.35),
    ] {
        v.push(ground_patch(x, z, rx, rz, 0.0, 0x14130a, a, 0.016));
    }
    v
}

/// Small neighbour, garden and household details. Static scenery only; all pieces stay outside
/// gameplay routes except the existing pool-height marks and window dressing.
fn backyard_stories() -> Vec<Part> {
    let mut v = Vec::new();
    let wood = matt(0x71563a).material(Tex::Wood, 1.5);
    let leaf = matt(0x71864e);
    // A grape pergola sits in the gap beside the west-side neighbour, with twisted vine and fruit.
    for x in [-50.0f32, -44.0] {
        v.push(cuboid(0.16, 2.75, 0.16, wood, x, 1.375, 32.0));
    }
    for z in [29.2f32, 32.0] {
        v.push(cuboid(6.25, 0.14, 0.16, wood, -47.0, 2.66, z));
    }
    for x in (-49..=-45).map(|x| x as f32 + 0.2) {
        v.push(cuboid(0.09, 0.09, 2.9, wood, x, 2.72, 30.6));
    }
    for i in 0..18 {
        let x = -50.0 + (i * 37 % 57) as f32 / 10.0;
        let z = 29.4 + (i * 19 % 24) as f32 / 10.0;
        let y = 2.78 + (i % 4) as f32 * 0.13;
        v.push(Part::new(Shape::Ico { r: 0.31, detail: 0 }, matt([0x698047,0x809354,0x95a36a][i%3]).faceted())
            .at(x,y,z).stretch(1.15,0.62,0.75));
        if i % 6 == 0 {
            v.push(Part::new(Shape::Sphere { r: 0.14, ws: 9, hs: 6 }, matt(0x604969))
                .at(x+0.13,y-0.16,z+0.05).stretch(0.8,1.35,0.8));
        }
    }
    // A woven cane basket and a few loose grapes make the harvest look interrupted.
    v.push(cyl(0.42,0.32,0.42,12,matt(0x967144).material(Tex::Wood,1.0),-46.8,0.22,28.7));
    for i in 0..6 {
        v.push(cuboid(0.62,0.025,0.025,matt(0xc1a16b),-46.8,0.12+i as f32*0.06,28.7).turn(0.0,i as f32*0.11,0.0));
    }
    for i in 0..4 { v.push(orb(0.09,matt(0x624b68),-46.55+i as f32*0.11,0.40,28.65)); }

    // Contrast dark, grooved ironbark with pale ribbon gum; low roots rake out into dry soil.
    for (x,z,dark) in [(-55.0f32,26.0f32,true),(56.0,26.0,false)] {
        let bark = matt(if dark {0x51483e} else {0xc7bcaa}).material(Tex::Bark,1.0);
        v.push(cyl(0.38,0.66,5.8,10,bark,x,2.9,z));
        for i in 0..6 {
            let a=i as f32*PI/3.0;
            let start=V3::new(x+0.18*a.cos(),0.16,z+0.18*a.sin());
            let end=V3::new(x+1.15*a.cos(),0.04,z+0.74*a.sin());
            v.push(rod(start,end,if dark {0.095}else{0.07},bark));
        }
        for i in 0..12 {
            let a=i as f32*2.399;
            v.push(Part::new(Shape::Ico{r:0.65+(i%3) as f32*0.08,detail:0},matt([0x71885a,0x859769,0x9aa578][i%3]).faceted())
                .at(x+a.cos()*(1.0+(i%3) as f32*0.24),5.2+(i%4) as f32*0.39,z+a.sin()*(1.0+(i%2) as f32*0.3))
                .stretch(1.3,0.52,0.9));
        }
        for i in 0..5 {
            v.push(ground_patch(x+(i as f32-2.0)*0.22,z+0.45,0.24,0.08,0.2,if dark {0x3d3830}else{0xb8aa91},0.6,0.01));
        }
    }
    // Low-crowned lemon tree and flowering bottlebrush near the pool fence.
    let (lx,lz)=(47.0f32,20.0f32);
    v.push(cyl(0.13,0.18,2.1,8,matt(0x765337).material(Tex::Bark,0.8),lx,1.05,lz));
    for i in 0..12 {
        let a=i as f32*2.399;
        let r=1.0+(i%3) as f32*0.18;
        v.push(Part::new(Shape::Ico{r:0.62,detail:1},matt([0x607b47,0x789052,0x8b9a5d][i%3]).faceted())
            .at(lx+a.cos()*r,2.15+(i%3) as f32*0.30,lz+a.sin()*r).stretch(1.0,0.78,0.95));
        if i%3==0 { v.push(orb(0.12,matt(0xe7c84b),lx+a.cos()*r*0.9,1.98+(i%3) as f32*0.30,lz+a.sin()*r*0.9)); }
    }
    for i in 0..8 {
        let x=29.4+(i%4) as f32*0.56;let z=15.4+(i/4) as f32*0.45;
        v.push(Part::new(Shape::Ico{r:0.46,detail:1},leaf.faceted()).at(x,0.48,z).stretch(1.2,0.82,0.86));
        for k in 0..4 { v.push(orb(0.085,matt(0xc76045),x-0.18+k as f32*0.12,0.83,z+0.06)); }
    }
    // Tiny cicada cases cling to the tank ladder's timber; they stay visually small.
    for i in 0..5 { v.push(Part::new(Shape::Capsule{r:0.035,len:0.08,cap:4,radial:6},matt(0x8e7957))
        .at(TANK_X-0.30+i as f32*0.15,0.9+(i%2) as f32*0.22,TANK_LADDER_BOTTOM_Z+0.16).turn(0.0,0.0,0.24)); }
    // A Willie Wagtail silhouette on the mown lawn, with a separated tail pivot for animation in
    // the browser build. The Rust scene keeps the pose readable without adding a new gameplay actor.
    let black=matt(0x252724);let white=matt(0xe0ded3);
    v.push(Part::new(Shape::Sphere{r:0.18,ws:10,hs:7},black).at(-12.0,0.24,25.5).stretch(1.0,0.68,1.3));
    v.push(Part::new(Shape::Sphere{r:0.10,ws:8,hs:6},white).at(-12.0,0.29,25.61));
    v.push(Part::new(Shape::Cone{r:0.055,h:0.5,seg:6},black).at(-12.0,0.28,25.15).turn(-0.2,0.0,0.0));
    // The grevillea branch and blossoms give the browser's subtle wind animation a counterpart.
    for i in 0..10 { let a=i as f32*2.4;
        v.push(Part::new(Shape::Ico{r:0.22,detail:0},matt([0x456b3e,0x64834c][i%2]).faceted())
            .at(-15.0+a.cos()*0.34,0.72+a.sin()*0.27,23.0+a.sin()*0.32).stretch(1.35,0.36,0.68));
    }
    for i in 0..5 { v.push(orb(0.07,matt(0xd68452),-15.30+i as f32*0.15,1.12,23.05)); }

    // Main house laundry window: reveal, half blind, sill and a folded blue towel.
    v.push(cuboid(2.05,1.55,0.045,matt(0x292d28),-9.0,2.48,-25.58));
    v.push(cuboid(1.7,1.16,0.035,matt(0xe0b879).glow(0x241708),-9.0,2.50,-25.61));
    v.push(cuboid(0.82,1.16,0.05,matt(0xd5ccb3),-9.42,2.50,-25.64));
    v.push(cuboid(2.15,0.11,0.20,matt(0xb9a991),-9.0,1.69,-25.68));
    v.push(cuboid(0.46,0.72,0.045,matt(0x417b98).material(Tex::Fabric,0.8),-8.31,1.96,-25.71));
    for x in [-10.04, -7.96] {
        v.push(cuboid(0.10, 1.65, 0.16, matt(0xc4b89a).material(Tex::Wood, 0.7), x, 2.48, -25.68));
    }
    // Salvaged brick edging along the bottlebrush planting.
    for i in 0..10 {
        let x = 28.85 + i as f32 * 0.30;
        let z = 14.96 + (i as f32 * 0.55).sin() * 0.08;
        v.push(cuboid(0.28, 0.10, 0.15, matt([0xa4684c,0x97654e,0xb18063][i%3]), x, 0.048, z));
    }
    // A pair of visible brick piers and a louvred air grille ground the weatherboards.
    for x in [-18.0f32,-12.0,-6.0,0.0,6.0,12.0,18.0] {
        v.push(cuboid(0.68,0.72,0.50,matt(0x954f3a).textured(Tex::Brick),x,0.36,-25.03));
        for row in 0..2 { v.push(cuboid(0.52,0.03,0.035,matt(0xc6a18a),x,0.28+row as f32*0.19,-25.30)); }
    }
    v.push(cuboid(0.64,0.32,0.045,matt(0x6a7772),-18.0,1.02,-25.50));
    for row in 0..5 { v.push(cuboid(0.53,0.018,0.02,matt(0x39423e),-18.0,0.91+row as f32*0.055,-25.54)); }
    // Enamel wash trough, clipped waste pipe and a visibly repaired tile at the laundry wall.
    v.push(cuboid(1.36,0.62,0.56,matt(0xaaa99d).material(Tex::Metal,0.6),-15.8,0.38,-23.85));
    v.push(cuboid(1.42,0.10,0.61,matt(0xd1d4cb),-15.8,0.73,-23.85));
    v.push(cuboid(1.15,0.015,0.40,matt(0x59645f),-15.8,0.79,-23.85));
    v.push(rod(V3::new(-16.10,0.8,-23.88),V3::new(-16.10,0.08,-23.88),0.045,matt(0x777e79)));
    v.push(cuboid(0.5,0.025,0.5,matt(0x5d8f91),-14.72,0.015,-23.65));
    for y in [0.34f32,0.74] { v.push(cuboid(0.15,0.045,0.14,matt(0x5c5040),-16.1,y,-23.9)); }

    // Verandah trophies, footy fixture, party invitation and preserving jars.
    for i in 0..3 { let x=15.6+i as f32*0.52;
        v.push(cyl(0.13,0.17,0.08,10,matt(0x806744),x,1.62,-23.92));
        v.push(cyl(0.07,0.085,0.34+(i%2) as f32*0.1,10,matt(if i==1 {0xc89c3b}else{0x9a7b43}),x,1.83+(i%2) as f32*0.05,-23.92));
        v.push(orb(0.09,matt(0xc59e47),x,2.06+(i%2) as f32*0.1,-23.92));
    }
    for (x,y,w,h,col) in [(-12.3f32,2.22f32,1.05f32,0.58f32,0xe5d5b0u32),(-13.6,2.22,0.86,0.54,0xeadcae)] {
        v.push(Part::new(Shape::Quad{w,h},matt(col).both_sides()).at(x,y,-25.54).turn(0.0,PI,0.0));
        for row in 0..3 { v.push(cuboid(w*0.66,0.022,0.008,matt(0x69543b),x,y-h*0.2+row as f32*0.10,-25.56)); }
    }
    for i in 0..3 { v.push(cyl(0.10,0.11,0.27,10,matt(0x9aac9c).see_through(0.52).both_sides(),10.4+i as f32*0.31,1.66,-25.62));
        v.push(cyl(0.11,0.11,0.03,10,matt(0x88734c),10.4+i as f32*0.31,1.82,-25.62));
        v.push(orb(0.08,matt([0x9c6038,0x5c824c,0xd2b867][i]),10.4+i as f32*0.31,1.65,-25.62)); }
    // A subtle family height chart at the pool gate and a pie left behind the screen door.
    for i in 0..6 { v.push(cuboid(if i%2==0 {0.36}else{0.22},0.022,0.018,matt(0x5d4934),18.18,1.02+i as f32*0.23,-24.14)); }
    v.push(cyl(0.15,0.16,0.045,12,matt(0xd3a34f),2.6,0.82,-25.28));
    v.push(cyl(0.11,0.12,0.05,10,matt(0x98543b),2.6,0.86,-25.28));
    // Tiny window spectator; the browser animates a short curtain reaction to a nearby throw.
    v.push(cuboid(0.28,0.54,0.035,matt(0x292b2a),-15.0,2.42,-25.60));
    v.push(orb(0.09,matt(0x8a6248),-15.0,2.52,-25.64));
    for x in [-15.11f32,-14.89] { v.push(orb(0.022,matt(0xe6d8b9),x,2.55,-25.67)); }
    // Warm sun patch in the shed beneath the translucent roof panel.
    v.push(ground_patch(22.5,-16.7,2.0,1.0,0.05,0xd3ba75,0.16,0.018));
    v
}

/// The whole yard in the browser game's look. `seed` picks where the gum trees and clouds go.
pub fn yard(seed: u64) -> YardLook {
    yard_styled(seed, false)
}

/// The whole yard. `polished` is the step 2c look (patchy dry lawn, worn dirt).
pub fn yard_styled(seed: u64, polished: bool) -> YardLook {
    let mut rng = Rng::new(seed);
    let mut world = Vec::new();
    let mut litter = Vec::new();
    // lawn and the paddock beyond, both with the pool cut out
    let hole = (POOL_X0, POOL_X1, POOL_Z0, POOL_Z1);
    if polished {
        world.push(Part::new(
            Shape::PatchyLawn {
                x0: -W,
                x1: W,
                z0: -D,
                z1: D,
                hole,
                per_m: 1.0 / 16.0,
                cell: 1.0,
            },
            matt(0xffffff).textured(Tex::Lawn).no_shadow().ground(),
        ));
        // bare earth on top, soft at the edges so it blends into the grass
        let (pale, dark) = ([0xb09a6c_u32, 0x8a6f48_u32], 0.0);
        let _ = dark;
        for d in dirt_spots(seed) {
            // mix pale dust and dark earth by tone
            let mix = |a: u32, b: u32, t: f32| {
                let ch = |s: u32| {
                    let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
                    (x + (y - x) * t).round() as u32
                };
                (ch(16) << 16) | (ch(8) << 8) | ch(0)
            };
            let c = mix(pale[0], 0x6a5236, d.tone);
            let _ = pale[1];
            world.push(
                Part::new(
                    Shape::Disc { r: 1.0, seg: 12 },
                    matt(c).textured(Tex::SoftDot).see_through(0.96).no_shadow(),
                )
                .at(d.x, 0.006, d.z)
                .turn(-HALF_PI, 0.0, d.turn)
                .stretch(d.rx * 1.15, d.rz * 1.15, 1.0),
            );
        }
    } else {
        world.push(Part::new(
            Shape::Ground {
                x0: -W,
                x1: W,
                z0: -D,
                z1: D,
                hole,
                per_m: 1.0 / 16.0,
            },
            matt(0xffffff).textured(Tex::Lawn).no_shadow().ground(),
        ));
    }
    world.push(
        Part::new(
            Shape::Ground {
                x0: -160.0,
                x1: 160.0,
                z0: -160.0,
                z1: 160.0,
                hole,
                per_m: 0.0,
            },
            // the paddock: dry khaki grass in the polished look
            matt(if polished { 0x7f9058 } else { 0x8aaa62 })
                .no_shadow()
                .ground(),
        )
        .at(0.0, -0.02, 0.0),
    );
    if polished {
        // big pale dust patches and a few green-ish dry-grass patches out in the paddock
        let mut pr = Rng::new(seed ^ 0xD057);
        for n in 0..46 {
            let (x, z) = (pr.range(-140.0, 140.0), pr.range(-140.0, 140.0));
            if x.abs() < W + 4.0 && z.abs() < D + 4.0 {
                continue;
            }
            let col = if n % 3 == 0 {
                0x8f9a5c
            } else if n % 3 == 1 {
                0xbdb27e
            } else {
                0xa59b68
            };
            world.push(
                Part::new(
                    Shape::Disc { r: 1.0, seg: 12 },
                    matt(col)
                        .textured(Tex::SoftDot)
                        .see_through(0.7)
                        .no_shadow(),
                )
                .at(x, 0.0, z)
                .turn(-HALF_PI, 0.0, pr.range(0.0, PI))
                .stretch(pr.range(5.0, 14.0), pr.range(4.0, 10.0), 1.0),
            );
        }
    }
    // the paling fence
    if polished {
        let mut fr = Rng::new(seed ^ 0xFE17);
        for (len, horizontal, x, z) in [
            (2.0 * W + 0.2, true, 0.0, -D - 0.05),
            (2.0 * W + 0.2, true, 0.0, D + 0.05),
            (2.0 * D, false, -W - 0.05, 0.0),
            (2.0 * D, false, W + 0.05, 0.0),
        ] {
            world.extend(fence_styled(len, horizontal, x, z, &mut fr));
        }
        world.extend(fence_battens());
        world.extend(house_styled());
        let mut sr = Rng::new(seed ^ 0x5CA7);
        world.extend(weeds(&mut sr));
        world.extend(clutter(&mut sr));
        world.extend(cricket_scoreboard());
        litter = grog_litter(&mut sr);
        world.extend(ground_story(seed));
        world.extend(backyard_stories());
        world.extend(table_bottles());
        // a cracked concrete pad inside the back gate, where the paths start
        world.push(
            cuboid(
                3.4,
                0.04,
                2.0,
                matt(0xc9c4b8).material(Tex::Concrete, 0.7),
                3.0,
                0.02,
                -22.9,
            )
            .no_shadow_part(),
        );
    } else {
        world.push(fence(2.0 * W + 0.2, true, 0.0, -D - 0.05));
        world.push(fence(2.0 * W + 0.2, true, 0.0, D + 0.05));
        world.push(fence(2.0 * D, false, -W - 0.05, 0.0));
        world.push(fence(2.0 * D, false, W + 0.05, 0.0));
        world.extend(house());
    }
    // the neighbours' houses (polished look only)
    let neighbours = if polished {
        neighbour_spots()
    } else {
        Vec::new()
    };
    if polished {
        world.extend(neighbourhood(seed));
    }
    let near_neighbour = |x: f32, z: f32| {
        neighbours.iter().any(|&(hx, hz, _, w, d)| {
            let r = w.max(d) * 0.5 + 4.0;
            (x - hx).abs() < r && (z - hz).abs() < r
        })
    };
    // gum trees, anywhere outside the fence and not in front of the house
    let mut tree_spots: Vec<(f32, f32)> = Vec::new();
    for _ in 0..34 {
        let (mut x, mut z);
        loop {
            x = rng.range(-72.0, 72.0);
            z = rng.range(-66.0, 66.0);
            let inside_fence = x.abs() < W + 3.0 && z.abs() < D + 3.0;
            let house_spot = x.abs() < 22.0 && z < -23.0 && z > -36.0;
            if !inside_fence && !house_spot && !near_neighbour(x, z) {
                break;
            }
        }
        tree_spots.push((x, z));
        if polished {
            let dust = (((x * x + z * z).sqrt() - 30.0) / 50.0).clamp(0.0, 1.0);
            world.extend(gum_tree_dusty(&mut rng, x, z, dust));
        } else {
            world.extend(gum_tree(&mut rng, x, z));
        }
    }
    if polished {
        // Front-boundary shade trees: reuse gum assets to cast broken canopy shadows
        // across the lawn. Trunks remain outside the playable fence.
        // The two foreground shade trees are now shared Blender assets in beta_nature.rs.
        // a scatter of far trees out in the dry paddock, beyond the houses
        let mut fr = Rng::new(seed ^ 0xFA27);
        for _ in 0..22 {
            let (a, r) = (fr.range(0.0, 2.0 * PI), fr.range(85.0, 140.0));
            let (x, z) = (a.cos() * r, a.sin() * r);
            world.extend(gum_tree_dusty(&mut fr, x, z, 1.0));
        }
    }
    let clouds: Vec<(V3, Vec<Part>)> = (0..9).map(|_| cloud(&mut rng)).collect();
    let (pole, hoist_head) = clothesline(polished);
    world.extend(pole);
    world.extend(pool());
    if polished {
        world.extend(poolside_props());
        world.extend(pinwheel_mount());
    }
    world.extend(props(polished));
    let (chest_base, chest_lid) = if polished { chest_esky() } else { chest() };
    let eskies = if polished {
        crate::yard::decor_eskies()
            .iter()
            .copied()
            .enumerate()
            .map(|(n, (x, z, r))| {
                let (body, dark) = [
                    (0xc9392f, 0x7d1f19),
                    (0x2f8a55, 0x1b5232),
                    (0xd9822b, 0x8a4c10),
                    (0x7d8a93, 0x4a545c),
                ][n % 4];
                let (base, lid) = esky_with(body, dark);
                Esky {
                    at: V3::new(x, 0.0, z),
                    turn: r,
                    base,
                    lid,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let magpies = if polished {
        MAGPIE_SPOTS
            .iter()
            .map(|(x, z, yaw)| (V3::new(*x, FENCE_H, *z), *yaw))
            .collect()
    } else {
        Vec::new()
    };
    if polished {
        world = sun_bake(texture_pass(world));
        litter = sun_bake(texture_pass(litter));
        // fallen leaves and bark go on last, so the texture pass leaves their colours alone
        world.extend(leaf_litter(&tree_spots, seed));
    }
    YardLook {
        magpies,
        eskies,
        chest_pivot: if polished { ESKY_PIVOT } else { CHEST_PIVOT },
        world,
        hoist_head,
        bar: if polished {
            looks::mark_hero(sun_bake(texture_pass(bar(true))))
        } else {
            bar(false)
        },
        bar_grog: if polished {
            looks::mark_hero(sun_bake(texture_pass(bar_grog())))
        } else {
            bar_grog()
        },
        bar_soft: if polished {
            looks::mark_hero(sun_bake(texture_pass(bar_soft())))
        } else {
            bar_soft()
        },
        litter,
        bbq: if polished {
            looks::mark_hero(sun_bake(texture_pass(bbq(true))))
        } else {
            bbq(false)
        },
        smoko: if polished {
            looks::mark_hero(sun_bake(texture_pass(smoko(true))))
        } else {
            smoko(false)
        },
        chest_base,
        chest_lid,
        clouds,
    }
}

/// Where the chest stands for a spot number, and which way it faces.
pub fn chest_place(spot: usize) -> (V3, f32) {
    let (x, z, r) = CHEST_SPOTS[spot % CHEST_SPOTS.len()];
    (V3::new(x, 0.0, z), r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(parts: &[Part]) -> (V3, V3) {
        let mut lo = V3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut hi = V3::new(f32::MIN, f32::MIN, f32::MIN);
        for p in parts {
            for (l, h, v) in [
                (&mut lo.x, &mut hi.x, p.pos.x),
                (&mut lo.y, &mut hi.y, p.pos.y),
                (&mut lo.z, &mut hi.z, p.pos.z),
            ] {
                *l = l.min(v);
                *h = h.max(v);
            }
        }
        (lo, hi)
    }

    #[test]
    fn the_yard_has_all_its_parts() {
        let y = yard(1);
        assert!(y.world.len() > 150, "{}", y.world.len());
        assert!(!y.bar.is_empty() && !y.bbq.is_empty() && !y.smoko.is_empty());
        assert_eq!(y.clouds.len(), 9);
        assert!(y.clouds.iter().all(|(_, p)| matches!(p.len(),1|7) && p.iter().all(|part|part.surface.no_shadow)));
        assert!(!y.hoist_head.is_empty());
        assert!(!y.chest_base.is_empty() && y.chest_lid.len() == 3);
    }

    #[test]
    fn same_seed_same_trees() {
        assert_eq!(yard(5).world.len(), yard(5).world.len());
        let a = yard(5).world[10].pos;
        let b = yard(5).world[10].pos;
        assert_eq!(a, b);
    }

    #[test]
    fn trees_stay_outside_the_fence_and_out_of_the_houses_way() {
        let y = yard(3);
        // gum-tree trunks are the 7-sided cylinders
        let trunks: Vec<&Part> = y
            .world
            .iter()
            .filter(|p| matches!(p.shape, Shape::Cylinder { seg: 7, .. }))
            .collect();
        assert_eq!(trunks.len(), 34);
        for t in trunks {
            assert!(
                !(t.pos.x.abs() < W + 3.0 && t.pos.z.abs() < D + 3.0),
                "{:?}",
                t.pos
            );
            assert!(!(t.pos.x.abs() < 22.0 && t.pos.z < -23.0 && t.pos.z > -36.0));
        }
    }

    #[test]
    fn the_fence_goes_round_the_yard() {
        let y = yard(1);
        let fences: Vec<&Part> = y
            .world
            .iter()
            .filter(|p| p.surface.tex == Some(Tex::Paling))
            .collect();
        assert_eq!(fences.len(), 4);
        // two long runs (80 m) and two short ones (58 m)
        let long = fences
            .iter()
            .filter(|p| (p.surface.repeat.0 - 40.1).abs() < 1e-4)
            .count();
        let short = fences
            .iter()
            .filter(|p| (p.surface.repeat.0 - 29.0).abs() < 1e-4)
            .count();
        assert_eq!((long, short), (2, 2));
        assert!(fences.iter().all(|p| (p.pos.y - 0.9).abs() < 1e-6));
    }

    #[test]
    fn the_house_is_behind_the_back_fence() {
        let y = yard(1);
        let house = y
            .world
            .iter()
            .find(|p| p.surface.tex == Some(Tex::Weatherboard))
            .unwrap();
        assert_eq!(house.pos, V3::new(0.0, 2.3, -29.5));
        assert_eq!(house.surface.repeat, (20.0, 3.0));
    }

    #[test]
    fn the_pool_has_water_a_floor_and_four_walls() {
        let y = yard(1);
        let count = |t: Tex| y.world.iter().filter(|p| p.surface.tex == Some(t)).count();
        assert_eq!(count(Tex::PoolWall), 4);
        assert_eq!(count(Tex::PoolFloor), 1);
        assert_eq!(count(Tex::PoolWater), 1);
        assert_eq!(count(Tex::Caustics), 1);
        let water = y
            .world
            .iter()
            .find(|p| p.surface.tex == Some(Tex::PoolWater))
            .unwrap();
        assert!((water.pos.y - WATER_Y).abs() < 1e-6);
        assert!((water.surface.alpha - 0.74).abs() < 1e-6);
        // walls face inwards: the wall on the +x side points towards -x
        let w = y
            .world
            .iter()
            .find(|p| p.surface.tex == Some(Tex::PoolWall) && (p.pos.x - POOL_X1).abs() < 1e-6)
            .unwrap();
        let n = w.rot.rotate(V3::new(0.0, 0.0, 1.0));
        assert!((n.x + 1.0).abs() < 1e-5);
    }

    #[test]
    fn lawn_has_the_pool_cut_out() {
        let y = yard(1);
        match y.world[0].shape {
            Shape::Ground { hole, per_m, .. } => {
                assert_eq!(hole, (-27.0, -13.0, 6.0, 14.0));
                assert!((per_m - 1.0 / 16.0).abs() < 1e-9);
            }
            _ => panic!("the lawn should be first"),
        }
    }

    #[test]
    fn backyard_cricket_scoreboard_is_visible_above_the_fence() {
        let board = cricket_scoreboard();
        let face = board
            .iter()
            .find(|p| p.surface.tex == Some(Tex::CricketBoard))
            .unwrap();
        let normal = face.rot.rotate(V3::new(0.0, 0.0, 1.0));
        assert!((normal.x + 1.0).abs() < 1e-5, "board should face the yard");
        assert!(
            face.pos.y > FENCE_H,
            "board sits above the fence, away from player collisions"
        );
        assert!((face.pos.x - 40.22).abs() < 1e-5);
    }

    #[test]
    fn the_bar_stands_where_the_rules_put_it() {
        let y = yard(1);
        // the counter, and on it Cheeky mode's grog or family mode's soft drinks (11 Oct 2026)
        for dressing in [&y.bar_grog, &y.bar_soft] {
            let all: Vec<Part> = y.bar.iter().chain(dressing.iter()).cloned().collect();
            let (lo, hi) = bounds(&all);
            // from the sign posts' x (-1.9, 1.9) plus the drinks, all near the bar's z
            assert!(lo.z > BAR.z0 - 1.0 && hi.z < BAR.z1 + 1.0);
            assert!(hi.y > 2.4, "the sign is 2.45 m up");
            let tags = dressing
                .iter()
                .filter(|p| p.surface.unlit && p.surface.tex.is_some())
                .count();
            assert_eq!(tags, 3);
        }
        // family mode's stand has no grog signs
        assert!(y.bar_soft.iter().all(|p| !matches!(
            p.surface.tex,
            Some(Tex::SignBar | Tex::TagVp | Tex::TagWine | Tex::TagRum)
        )));
    }

    #[test]
    fn the_bbq_has_steaks_snags_fish_and_a_sign() {
        let y = yard(1);
        let snags = y
            .bbq
            .iter()
            .filter(|p| matches!(p.shape, Shape::Capsule { .. }))
            .count();
        assert_eq!(snags, 4);
        let sign = y
            .bbq
            .iter()
            .filter(|p| p.surface.tex == Some(Tex::SignHands))
            .count();
        assert_eq!(sign, 1);
        // fish are drawn at 0.55 of their (already 3x) size
        let fish_body = y
            .bbq
            .iter()
            .find(|p| {
                p.surface.tex == Some(Tex::Fish) && matches!(p.shape, Shape::Sphere { ws: 24, .. })
            })
            .unwrap();
        assert!((fish_body.scale.x - 2.4 * 3.0 * 0.55).abs() < 1e-4);
        // the grill steaks are the dark colour
        assert!(y.bbq.iter().any(|p| p.surface.color == 0x6e2a1a));
    }

    #[test]
    fn smoko_has_a_pole_an_umbrella_an_esky_and_two_signs() {
        let y = yard(1);
        let signs = y
            .smoko
            .iter()
            .filter(|p| p.surface.tex == Some(Tex::SignSmoko))
            .count();
        assert_eq!(signs, 2);
        assert!(
            y.smoko
                .iter()
                .any(|p| matches!(p.shape, Shape::Cone { .. }))
        );
        let pad = smoko_pad(3.0);
        assert_eq!(pad.pos, V3::new(SMOKO_X, 0.02, SMOKO_Z));
        assert_eq!(pad.scale, V3::new(3.0, 3.0, 1.0));
        assert_eq!(chair().len(), 2 + 4 + 2 + 1);
    }

    #[test]
    fn the_chest_lid_is_a_half_cylinder_and_the_toys_cycle_through_the_sizes() {
        let (base, lid) = chest();
        assert_eq!(base.len(), 4);
        assert!(matches!(lid[0].shape, Shape::HalfCylinder { .. }));
        let toy0 = chest_toy(0);
        let toy1 = chest_toy(1);
        assert_ne!(toy0[0].surface.color, toy1[0].surface.color);
        // toys are drawn big (0.9), standing well out of the esky
        let (at, _, scale) = chest_toy_place(0);
        assert!(scale > 0.7);
        let top = toy0.iter().map(|p| p.pos.y).fold(f32::MIN, f32::max);
        assert!(top > at.y && top < at.y + 1.6);
    }

    #[test]
    fn rods_run_from_one_end_to_the_other() {
        let r = rod(V3::new(0.0, 0.0, 0.0), V3::new(0.0, 2.0, 0.0), 0.1, matt(0));
        assert!((r.pos.y - 1.0).abs() < 1e-6);
        match r.shape {
            Shape::Cylinder { h, .. } => assert!((h - 2.0).abs() < 1e-6),
            _ => panic!(),
        }
        // a sideways rod: its length axis (y) is turned onto x
        let r = rod(
            V3::new(-1.0, 0.0, 0.0),
            V3::new(1.0, 0.0, 0.0),
            0.1,
            matt(0),
        );
        let axis = r.rot.rotate(V3::new(0.0, 1.0, 0.0));
        assert!((axis.x - 1.0).abs() < 1e-5, "{axis:?}");
        // upside down
        let r = rod(V3::new(0.0, 2.0, 0.0), V3::new(0.0, 0.0, 0.0), 0.1, matt(0));
        assert!((r.rot.rotate(V3::new(0.0, 1.0, 0.0)).y + 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_clothesline_has_four_arms_sixteen_cords_and_four_sheets() {
        let y = yard(1);
        let arms = y
            .hoist_head
            .iter()
            .filter(|p| matches!(p.shape, Shape::Cylinder { seg: 6, .. }))
            .count();
        let cords = y.hoist_head.iter().filter(|p| p.surface.unlit).count();
        let sheets = y
            .hoist_head
            .iter()
            .filter(|p| matches!(p.shape, Shape::Quad { .. }))
            .count();
        assert_eq!((arms, cords, sheets), (4, 16, 4));
    }

    #[test]
    fn the_heist_look_has_walls_and_pads_without_tall_beams() {
        for n in 2..=4usize {
            let v = heist_look(n);
            let beams = v
                .iter()
                .filter(|p| matches!(p.shape, Shape::Cylinder { h, caps: false, .. } if (h - 15.0).abs() < 1e-5))
                .count();
            assert_eq!(beams, 0);
            let pads = v
                .iter()
                .filter(|p| matches!(p.shape, Shape::Disc { seg: 40, .. }))
                .count();
            assert_eq!(pads, n);
            assert!(v.len() > 60, "steps alone are dozens");
            // base walls are in the team colours
            for t in crate::heist::team_keys(n) {
                let walls = v
                    .iter()
                    .filter(|p| {
                        p.pos.y > 0.0 && p.surface.color == team_colour(*t)
                            && matches!(p.shape, Shape::Cuboid { .. })
                    })
                    .count();
                assert_eq!(walls, 3);
            }
        }
    }

    #[test]
    fn team_colours_and_the_teddy_flag() {
        use crate::teams::Team;
        assert_eq!(team_colour(Team::Red), 0xe8443a);
        assert_eq!(team_colour(Team::Wildcard), 0xf2c230);
        let f = teddy_flag(Team::Blue);
        assert_eq!(f.len(), 2);
        assert!(f.iter().any(|p| p.surface.color == 0x2f7fe0));
        // the flag sits 0.22 above the teddy's middle
        assert!((f[0].pos.y - (0.22 + 0.16)).abs() < 1e-5);
    }

    #[test]
    fn chests_stand_at_the_rules_spots() {
        for (i, spot) in CHEST_SPOTS.iter().enumerate() {
            let (p, _) = chest_place(i);
            assert_eq!((p.x, p.z), (spot.0, spot.1));
        }
    }
}

/// The solid faces follow collision. Thin trim sits proud of the wood so it reads at a distance.
pub fn backyard_cover() -> Vec<Part> {
    let mut parts = Vec::new();
    for (x, z, w, d, h) in crate::yard::BACKYARD_COVER {
        parts.push(cuboid(
            w,
            h,
            d,
            matt(0xb98c58).textured(Tex::Wood),
            x,
            h / 2.0,
            z,
        ));
        for side in [-1.0, 1.0] {
            parts.push(cuboid(
                w,
                0.065,
                0.06,
                matt(0xe1b981),
                x,
                h - 0.0235,
                z + side * (d / 2.0 - 0.019),
            ));
            parts.push(cuboid(
                0.065,
                h - 0.064,
                0.065,
                matt(0x94653e),
                x + side * (w / 2.0 - 0.0265),
                (h - 0.064) / 2.0,
                z + d / 2.0 - 0.018,
            ));
        }
    }
    parts
}
