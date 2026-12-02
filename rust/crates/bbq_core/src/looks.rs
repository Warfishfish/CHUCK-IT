//! What things look like, as plain data: a list of shapes with size, place and colour.
//!
//! Everything here is copied from the browser game's `MAKERS` code (`public/index.html`), so the
//! Rust version can look the same. It is only data: `bbq_app` turns it into Bevy meshes, and a
//! Blender script can read the same lists later to make `.glb` models.
//!
//! Sizes are in metres. Rotations are Euler angles in X, Y, Z order (like three.js). Parts that
//! the JavaScript game put inside a group are flattened here: the group's move, turn and scale
//! are already worked into each part.

use crate::items::DildoVariant;
use crate::vec::{Quat, V3};

const PI: f32 = std::f32::consts::PI;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

/// A shape, in the same terms as the three.js geometries it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// `SphereGeometry(r, ws, hs)`.
    Sphere { r: f32, ws: u32, hs: u32 },
    /// `CylinderGeometry(top, bottom, h, seg)`; `caps: false` leaves the ends open.
    Cylinder {
        top: f32,
        bottom: f32,
        h: f32,
        seg: u32,
        caps: bool,
    },
    /// `BoxGeometry(w, h, d)`.
    Cuboid { w: f32, h: f32, d: f32 },
    /// One fence section made from closely spaced, slightly varied vertical palings. The boards
    /// share one mesh so the visual detail does not add an entity or draw call per board.
    /// One shared mesh of closely spaced, slightly varied vertical palings.
    /// `damage` encodes an optional missing, broken, or loose board accent.
    PalingPanel { w: f32, h: f32, d: f32, boards: u32, damage: u32 },
    /// `ConeGeometry(r, h, seg)`: point up, base at the bottom.
    Cone { r: f32, h: f32, seg: u32 },
    /// `TorusGeometry(r, tube, radial, tubular, arc)`: a ring in the XY plane, from the +x axis
    /// round to `arc` radians.
    Torus {
        r: f32,
        tube: f32,
        radial: u32,
        tubular: u32,
        arc: f32,
    },
    /// `CircleGeometry(r, seg)`: a flat disc in the XY plane facing +z.
    Disc { r: f32, seg: u32 },
    /// `ShapeGeometry`: a flat outline in the XY plane facing +z. Points go round the edge.
    Poly(&'static [(f32, f32)]),
    /// `PlaneGeometry(w, h)`: a flat rectangle in the XY plane facing +z, picture 0..1.
    Quad { w: f32, h: f32 },
    /// `RingGeometry(inner, outer, seg)`: a flat ring in the XY plane facing +z.
    Ring { inner: f32, outer: f32, seg: u32 },
    /// `IcosahedronGeometry(r, detail)`: the rough balls used for leaves and clouds. Flat shaded.
    Ico { r: f32, detail: u32 },
    /// `CapsuleGeometry(r, len, cap, radial)`: a sausage, lying along y.
    Capsule {
        r: f32,
        len: f32,
        cap: u32,
        radial: u32,
    },
    /// A cylinder cut in half lengthways (`CylinderGeometry` with a theta length of pi): the lid
    /// of the chest. It spans the angles 0 to pi round y, so the round side faces +z.
    HalfCylinder { r: f32, h: f32, seg: u32 },
    /// A flat rectangle on the ground (facing up) with a rectangular hole, like the lawn with
    /// the pool cut out. The picture is laid by world position: `per_m` repeats per metre.
    Ground {
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
        hole: (f32, f32, f32, f32),
        per_m: f32,
    },
    /// A sampled elliptical ground with a rectangular pool cutout.
    OvalGround {
        a: f32,
        b: f32,
        hole: (f32, f32, f32, f32),
        per_m: f32,
    },
    /// The same lawn cut into `cell` metre squares (and along the hole's edges) with a colour on
    /// every corner from `looks_yard::lawn_tint`: dry yellow areas and stubborn green patches.
    PatchyLawn {
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
        hole: (f32, f32, f32, f32),
        per_m: f32,
        cell: f32,
    },
}

/// Pictures drawn in code by the browser game, saved as PNG files for the Rust version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tex {
    ServoDirt,
    ServoRoad,
    SignServo,
    PostcardBbq,
    PostcardServo,
    PostcardHeist,
    PostcardRoof,
    PostcardSiding,
    /// The VP can's green label.
    VpLabel,
    /// Fish scales.
    Fish,
    /// Mown lawn with stripes (one tile is 16 m).
    Lawn,
    /// The Race Oval's original grass tile, kept independent from the backyard lawn overhaul.
    RaceLawn,
    /// Distinct, close-cut field turf used by Teddy Heist.
    HeistTurf,
    HeistRoom(u8),
    StitchPegboard,
    StitchThread,
    HeistPosterMissing,
    HeistPosterGumdrop,
    HeistPosterDazza,
    HeistPosterCorner,
    HeistPosterLost,
    HeistPosterReplay,
    HeistPosterSmoko,
    TunnelDazza,
    TunnelRed,
    TunnelBlue,
    TunnelGreen,
    TunnelYellow,
    TunnelLampPool,

    /// Paling fence.
    Paling,
    /// The house's weatherboards.
    Weatherboard,
    /// The shed's corrugated iron.
    Corrugated,
    /// Rippling pool water.
    PoolWater,
    /// Pool floor tiles.
    PoolFloor,
    /// Pool wall tiles, with the blue mosaic band at the top.
    PoolWall,
    /// Bright wobbly rings on the pool floor.
    Caustics,
    /// The low garden wall.
    Brick,
    /// "THE BAR".
    SignBar,
    /// The little drink tags on the bar front.
    TagVp,
    TagWine,
    TagRum,
    /// Family mode's drinks stand: "DRINKS" and its LEMONADE / JUICE / WATER tags (made by
    /// `cargo test -p bbq_app make_family_signs -- --ignored`).
    SignDrinks,
    TagLemonade,
    TagJuice,
    TagWater,
    /// The smoko pad's paving.
    SmokoPad,
    /// "SMOKO".
    SignSmoko,
    /// "HANDS OFF", on the meat table.
    SignHands,
    /// A hand-painted backyard cricket score board.
    CricketBoard,
    /// A small hand-painted "MUM'S GARDEN" marker for the veggie patch.
    GardenSign,
    /// A white soft-edged dot (alpha falls off to the rim): dirt patches and worn paths.
    SoftDot,
    /// Step 2c surface textures made by `tools/make_textures.py`: light, mostly grey pictures
    /// that the part's own colour tints.
    Wood,
    Metal,
    Plastic,
    Concrete,
    /// Gum-tree bark: pale, streaky, with peeling patches.
    Bark,
    /// Deep, irregular red-brown woodchip mulch for garden beds.
    Mulch,
    Fabric,
}

impl Tex {
    /// The image file in `assets/textures/` used by both renderers.
    pub fn file(self) -> &'static str {
        match self {
            Tex::ServoDirt => "servo_dirt.png",
            Tex::ServoRoad => "servo_road.png",
            Tex::SignServo => "sign_servo.png",
            Tex::PostcardBbq => "postcard_bbq.png",
            Tex::PostcardServo => "postcard_servo.png",
            Tex::PostcardHeist => "postcard_heist.png",
            Tex::PostcardRoof => "postcard_roof.png",
            Tex::PostcardSiding => "postcard_siding.png",
            Tex::VpLabel => "vp_label.png",
            Tex::Fish => "fish.png",
            Tex::Lawn => "lawn_overhaul.png",
            Tex::RaceLawn => "lawn.png",
            Tex::HeistRoom(i) => ["honey.png", "stitch.png", "radio.png", "stash.png"][i as usize],
            Tex::StitchPegboard => "stitch_pegboard.png",
            Tex::StitchThread => "stitch_thread.png",
            Tex::HeistTurf => "heist_turf.png",
            Tex::HeistPosterMissing => "heist_poster_0.png",
            Tex::HeistPosterGumdrop => "heist_poster_1.png",
            Tex::HeistPosterDazza => "heist_poster_2.png",
            Tex::HeistPosterCorner => "heist_poster_3.png",
            Tex::HeistPosterLost => "heist_poster_4.png",
            Tex::HeistPosterReplay => "heist_poster_5.png",
            Tex::HeistPosterSmoko => "heist_poster_6.png",
            Tex::TunnelDazza => "tunnel_dazza.png",
            Tex::TunnelRed => "tunnel_red.png",
            Tex::TunnelBlue => "tunnel_blue.png",
            Tex::TunnelGreen => "tunnel_green.png",
            Tex::TunnelYellow => "tunnel_yellow.png",
            Tex::TunnelLampPool => "tunnel_lamp_pool.png",

            Tex::Paling => "paling.png",
            Tex::Weatherboard => "weatherboard_overhaul.png",
            Tex::Corrugated => "corrugated_overhaul.png",
            Tex::PoolWater => "pool_water.png",
            Tex::PoolFloor => "pool_floor.png",
            Tex::PoolWall => "pool_wall.png",
            Tex::Caustics => "caustics.png",
            Tex::Brick => "brick.png",
            Tex::SignBar => "sign_bar.png",
            Tex::TagVp => "tag_vp.png",
            Tex::TagWine => "tag_wine.png",
            Tex::TagRum => "tag_rum.png",
            Tex::SignDrinks => "sign_drinks.png",
            Tex::TagLemonade => "tag_lemonade.png",
            Tex::TagJuice => "tag_juice.png",
            Tex::TagWater => "tag_water.png",
            Tex::SmokoPad => "smoko_pad.png",
            Tex::SignSmoko => "sign_smoko.png",
            Tex::SignHands => "sign_hands.png",
            Tex::CricketBoard => "cricket_board.png",
            Tex::GardenSign => "garden_sign.png",
            Tex::SoftDot => "soft_dot.png",
            Tex::Wood => "wood.png",
            Tex::Metal => "metal.png",
            Tex::Plastic => "plastic.png",
            Tex::Concrete => "concrete.png",
            Tex::Bark => "gum_bark_overhaul.png",
            Tex::Mulch => "mulch_overhaul.png",
            Tex::Fabric => "fabric.png",
        }
    }

    pub const ALL: [Tex; 61] = [
        Tex::ServoDirt, Tex::ServoRoad, Tex::SignServo,
        Tex::PostcardBbq, Tex::PostcardServo, Tex::PostcardHeist, Tex::PostcardRoof, Tex::PostcardSiding,
        Tex::VpLabel,
        Tex::Fish,
        Tex::Lawn,
        Tex::RaceLawn,
        Tex::HeistTurf,
        Tex::StitchPegboard, Tex::StitchThread,
        Tex::HeistRoom(0), Tex::HeistRoom(1), Tex::HeistRoom(2), Tex::HeistRoom(3),
        Tex::HeistPosterMissing,
        Tex::HeistPosterGumdrop,
        Tex::HeistPosterDazza,
        Tex::HeistPosterCorner,
        Tex::HeistPosterLost,
        Tex::HeistPosterReplay,
        Tex::HeistPosterSmoko,
        Tex::TunnelDazza,
        Tex::TunnelRed,
        Tex::TunnelBlue,
        Tex::TunnelGreen,
        Tex::TunnelYellow,
        Tex::TunnelLampPool,
        Tex::Paling,
        Tex::Weatherboard,
        Tex::Corrugated,
        Tex::PoolWater,
        Tex::PoolFloor,
        Tex::PoolWall,
        Tex::Caustics,
        Tex::Brick,
        Tex::SignBar,
        Tex::TagVp,
        Tex::TagWine,
        Tex::TagRum,
        Tex::SignDrinks,
        Tex::TagLemonade,
        Tex::TagJuice,
        Tex::TagWater,
        Tex::SmokoPad,
        Tex::SignSmoko,
        Tex::SignHands,
        Tex::CricketBoard,
        Tex::GardenSign,
        Tex::SoftDot,
        Tex::Wood,
        Tex::Metal,
        Tex::Plastic,
        Tex::Concrete,
        Tex::Bark,
        Tex::Mulch,
        Tex::Fabric,
    ];

    /// The bump (normal) map that goes with a material texture, if there is one.
    pub fn normal_file(self) -> Option<&'static str> {
        match self {
            Tex::Wood => Some("wood_n.png"),
            Tex::Metal => Some("metal_n.png"),
            Tex::Plastic => Some("plastic_n.png"),
            Tex::Concrete => Some("concrete_n.png"),
            Tex::Bark => Some("bark_n.png"),
            Tex::Fabric => Some("fabric_n.png"),
            _ => None,
        }
    }

    /// The packed occlusion / roughness map (red = occlusion, green = roughness), if there is one.
    pub fn orm_file(self) -> Option<&'static str> {
        match self {
            Tex::Wood => Some("wood_orm.png"),
            Tex::Metal => Some("metal_orm.png"),
            _ => None,
        }
    }

    /// How rough the material is overall and how much light it gives back as a highlight
    /// (`(roughness, reflectance)`), for the polished look. Wood, concrete, bark and cloth are
    /// matt; plastic is in between; metal is the shiniest. Any roughness map multiplies this.
    pub fn finish(self) -> (f32, f32) {
        match self {
            Tex::ServoDirt | Tex::ServoRoad => (1.0, 0.02),
            Tex::Wood => (1.0, 0.06),
            Tex::Metal => (1.0, 0.45),
            Tex::Plastic => (0.55, 0.3),
            Tex::Concrete => (0.95, 0.02),
            Tex::Bark => (0.95, 0.02),
            Tex::Fabric => (0.95, 0.0),
            _ => (0.5, 0.0),
        }
    }

    /// A surface texture (wood, metal...) rather than a picture (a sign, the lawn).
    pub fn is_material(self) -> bool {
        matches!(self, Tex::Wood | Tex::Metal | Tex::Plastic | Tex::Concrete | Tex::Bark | Tex::Fabric)
    }
}

/// How a surface looks. `shine == 0` is the browser's matt "Lambert"; above that it is the shiny
/// "Phong" with a `specular` highlight colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub color: u32,
    pub emissive: u32,
    pub specular: u32,
    pub shine: f32,
    pub alpha: f32,
    pub double_sided: bool,
    pub tex: Option<Tex>,
    /// How many times the picture repeats across the shape (`texture.repeat`).
    pub repeat: (f32, f32),
    /// Drawn flat, with no lighting (`MeshBasicMaterial`).
    pub unlit: bool,
    /// Added on top of what is behind it (the pool's shimmer).
    pub additive: bool,
    /// Faceted look: every flat face is shaded on its own.
    pub flat: bool,
    /// Does not throw a shadow (the lawn, clouds, water, signs).
    pub no_shadow: bool,
    /// Flat ground, which is seen at a glancing angle and so needs its own roughness.
    pub ground: bool,
    /// For the material textures (wood, metal, plastic, concrete): how many times the picture
    /// repeats per metre, laid by the part's real size so a long plank does not stretch the
    /// grain. 0 = the old way (one picture per face).
    pub uv_per_m: f32,
}

impl Surface {
    /// A matt colour (`mat(0xRRGGBB)` in the browser game).
    pub const fn matt(color: u32) -> Self {
        Surface {
            color,
            emissive: 0,
            specular: 0,
            shine: 0.0,
            alpha: 1.0,
            double_sided: false,
            tex: None,
            repeat: (1.0, 1.0),
            unlit: false,
            additive: false,
            flat: false,
            no_shadow: false,
            ground: false,
            uv_per_m: 0.0,
        }
    }

    /// A shiny colour (`MeshPhongMaterial`).
    pub const fn shiny(color: u32, specular: u32, shine: f32) -> Self {
        Surface {
            color,
            emissive: 0,
            specular,
            shine,
            alpha: 1.0,
            double_sided: false,
            tex: None,
            repeat: (1.0, 1.0),
            unlit: false,
            additive: false,
            flat: false,
            no_shadow: false,
            ground: false,
            uv_per_m: 0.0,
        }
    }

    pub const fn glow(mut self, emissive: u32) -> Self {
        self.emissive = emissive;
        self
    }

    /// A material texture laid by real size: `per_m` repeats per metre.
    pub const fn material(mut self, tex: Tex, per_m: f32) -> Self {
        self.tex = Some(tex);
        self.uv_per_m = per_m;
        self
    }

    pub const fn textured(mut self, tex: Tex) -> Self {
        self.tex = Some(tex);
        self
    }

    pub const fn see_through(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    pub const fn both_sides(mut self) -> Self {
        self.double_sided = true;
        self
    }

    /// Repeat the picture `x` times across and `y` times up.
    pub const fn repeating(mut self, x: f32, y: f32) -> Self {
        self.repeat = (x, y);
        self
    }

    pub const fn unlit(mut self) -> Self {
        self.unlit = true;
        self
    }

    pub const fn adding(mut self) -> Self {
        self.additive = true;
        self
    }

    pub const fn faceted(mut self) -> Self {
        self.flat = true;
        self
    }

    pub const fn no_shadow(mut self) -> Self {
        self.no_shadow = true;
        self
    }

    pub const fn ground(mut self) -> Self {
        self.ground = true;
        self
    }
}

/// One shape, placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub shape: Shape,
    /// Radius in local metres to soften box edges or the rims of closed cylinders.
    pub bevel: f32,
    /// Shade exposed upper edges and dirt along the foot of selected outdoor props.
    pub weathered: bool,
    pub surface: Surface,
    pub pos: V3,
    pub rot: Quat,
    pub scale: V3,
    /// For the floppy things (dildo, noodle): which segment of the chain this part rides on, and
    /// where that segment's hinge is (in the same frame as `pos`). The game bends the chain.
    pub seg: Option<(u8, V3)>,
    /// A "hero" thing (a character-like prop, an item, the BBQ...): the pop style outlines these
    /// and leaves the scenery alone.
    pub hero: bool,
    /// With `hero`: draw only a thin, soft outline (things you hold and throw), not the full one.
    pub soft: bool,
}

impl Part {
    pub fn new(shape: Shape, surface: Surface) -> Self {
        Part {
            shape,
            bevel: 0.0,
            weathered: false,
            surface,
            pos: V3::ZERO,
            rot: Quat::IDENTITY,
            scale: V3::new(1.0, 1.0, 1.0),
            seg: None,
            hero: false,
            soft: false,
        }
    }

    pub fn weathered(mut self) -> Self {
        self.weathered = true;
        self
    }

    pub fn bevel(mut self, radius: f32) -> Self {
        self.bevel = radius.max(0.0);
        self
    }

    /// Mark as a hero part (see `hero`).
    pub fn hero(mut self) -> Self {
        self.hero = true;
        self
    }

    /// A hero part with a thin, soft outline.
    pub fn soft_hero(mut self) -> Self {
        self.hero = true;
        self.soft = true;
        self
    }

    /// Throw no shadow (tufts of grass, small clutter).
    pub fn no_shadow_part(mut self) -> Self {
        self.surface.no_shadow = true;
        self
    }

    /// Ride on chain segment `i`, which hinges at `pivot`.
    pub fn in_seg(mut self, i: usize, pivot: V3) -> Self {
        self.seg = Some((i as u8, pivot));
        self
    }

    pub fn at(mut self, x: f32, y: f32, z: f32) -> Self {
        self.pos = V3::new(x, y, z);
        self
    }

    /// Turn by Euler angles in X, Y, Z order.
    pub fn turn(mut self, x: f32, y: f32, z: f32) -> Self {
        self.rot = Quat::from_euler_xyz(x, y, z);
        self
    }

    pub fn stretch(mut self, x: f32, y: f32, z: f32) -> Self {
        self.scale = V3::new(x, y, z);
        self
    }

    /// Put this part inside a group that is moved by `at`, turned by `rot` and scaled by `k`
    /// (the same on every axis).
    pub fn inside(mut self, at: V3, rot: Quat, k: f32) -> Self {
        self.pos = at + rot.rotate(self.pos * k);
        self.rot = rot.mul(self.rot);
        self.scale *= k;
        if let Some((i, pv)) = self.seg {
            self.seg = Some((i, at + rot.rotate(pv * k)));
        }
        self
    }
}

/// Scale a whole model about its own origin.
pub fn scaled(parts: Vec<Part>, k: f32) -> Vec<Part> {
    parts
        .into_iter()
        .map(|p| p.inside(V3::ZERO, Quat::IDENTITY, k))
        .collect()
}

/// Multiply each of a colour's red, green and blue (the browser game's `Color.multiplyScalar`).
pub fn shade(color: u32, k: f32) -> u32 {
    let ch = |shift: u32| {
        let v = ((color >> shift) & 0xff) as f32 / 255.0;
        ((v * k).clamp(0.0, 1.0) * 255.0).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn sphere(r: f32, ws: u32, hs: u32) -> Shape {
    Shape::Sphere { r, ws, hs }
}

fn cyl(top: f32, bottom: f32, h: f32, seg: u32) -> Shape {
    Shape::Cylinder {
        top,
        bottom,
        h,
        seg,
        caps: true,
    }
}

fn torus(r: f32, tube: f32, radial: u32, tubular: u32, arc: f32) -> Shape {
    Shape::Torus {
        r,
        tube,
        radial,
        tubular,
        arc,
    }
}

/// The teddy bear.
pub fn teddy() -> Vec<Part> {
    let dk = Surface::matt(0x24160c);
    let fur = Surface::matt(0xa86b3c);
    let lt = Surface::matt(0xe2b98a);
    let mut v = vec![
        Part::new(sphere(0.17, 14, 10), fur)
            .at(0.0, -0.07, 0.0)
            .stretch(1.0, 1.1, 1.0),
        Part::new(sphere(0.1, 10, 8), lt)
            .at(0.0, -0.06, 0.1)
            .stretch(1.0, 1.0, 0.5),
        Part::new(sphere(0.14, 14, 10), fur).at(0.0, 0.15, 0.0),
    ];
    for s in [-1.0, 1.0] {
        v.push(Part::new(sphere(0.055, 8, 6), fur).at(s * 0.1, 0.27, 0.0));
        v.push(Part::new(sphere(0.065, 8, 6), fur).at(s * 0.17, -0.03, 0.04));
        v.push(Part::new(sphere(0.07, 8, 6), fur).at(s * 0.09, -0.21, 0.07));
        v.push(Part::new(sphere(0.018, 6, 4), dk).at(s * 0.05, 0.19, 0.125));
    }
    v.push(Part::new(sphere(0.055, 8, 6), lt).at(0.0, 0.12, 0.12));
    v.push(Part::new(sphere(0.022, 6, 4), dk).at(0.0, 0.14, 0.17));
    v
}

/// The VP can (a stubby).
pub fn stubby() -> Vec<Part> {
    let alu = Surface::matt(0xc9ced3);
    let label = Surface::matt(0xffffff).textured(Tex::VpLabel);
    vec![
        // the barrel has the label on its side and aluminium ends
        Part::new(
            Shape::Cylinder {
                top: 0.066,
                bottom: 0.066,
                h: 0.18,
                seg: 18,
                caps: false,
            },
            label,
        ),
        Part::new(Shape::Disc { r: 0.066, seg: 18 }, alu)
            .at(0.0, 0.09, 0.0)
            .turn(-HALF_PI, 0.0, 0.0),
        Part::new(Shape::Disc { r: 0.066, seg: 18 }, alu)
            .at(0.0, -0.09, 0.0)
            .turn(HALF_PI, 0.0, 0.0),
        Part::new(cyl(0.056, 0.066, 0.02, 18), alu).at(0.0, 0.1, 0.0),
        Part::new(cyl(0.066, 0.056, 0.02, 18), alu).at(0.0, -0.1, 0.0),
        Part::new(
            Shape::Cuboid {
                w: 0.03,
                h: 0.004,
                d: 0.045,
            },
            Surface::matt(0x9aa0a6),
        )
        .at(0.0, 0.112, 0.015),
    ]
}

/// Family mode's can of lemonade: the same size as the old VP can, bright lemon-yellow with a
/// white band, a lemon on the front and silver ends.
pub fn lemonade_can() -> Vec<Part> {
    let alu = Surface::shiny(0xc9ced3, 0xffffff, 60.0);
    let body = Surface::shiny(0xf2e14a, 0xffffff, 40.0);
    let mut v = vec![
        Part::new(cyl(0.066, 0.066, 0.18, 18), body),
        Part::new(cyl(0.0665, 0.0665, 0.045, 18), Surface::matt(0xffffff)).at(0.0, 0.01, 0.0),
        Part::new(cyl(0.056, 0.066, 0.02, 18), alu).at(0.0, 0.1, 0.0),
        Part::new(cyl(0.066, 0.056, 0.02, 18), alu).at(0.0, -0.1, 0.0),
        Part::new(Shape::Cuboid { w: 0.03, h: 0.004, d: 0.045 }, Surface::matt(0x9aa0a6)).at(0.0, 0.112, 0.015),
    ];
    // a lemon (and a leaf) on the white band, front and back
    for z in [0.064f32, -0.064] {
        v.push(Part::new(sphere(0.022, 8, 6), Surface::matt(0xf7c600)).at(0.0, 0.01, z).stretch(1.0, 0.75, 0.4));
        v.push(Part::new(sphere(0.01, 6, 4), Surface::matt(0x3f9b2f)).at(0.018, 0.026, z).stretch(1.3, 0.6, 0.4));
    }
    v
}

/// Cheeky mode's beer bottle: a squat brown-glass Aussie stubby with a gold crown cap and a
/// cream label. About the size of the can, so it throws and holds the same.
pub fn beer_bottle() -> Vec<Part> {
    let glass = Surface::shiny(0x9a682b, 0xfff0d0, 90.0)
        .both_sides()
        .see_through(0.3)
        .glow(0x100700);
    let beer = Surface::shiny(0xb7731f, 0xe5a642, 45.0);
    let label = Surface::matt(0xf2e3b8);
    let cap = Surface::shiny(0xd8a62a, 0xffffff, 60.0);
    vec![
        // the body, the shoulder and the short neck
        Part::new(cyl(0.062, 0.064, 0.13, 18), glass).at(0.0, -0.045, 0.0),
        Part::new(sphere(0.064, 18, 9), glass).at(0.0, 0.02, 0.0).stretch(1.0, 0.55, 1.0),
        Part::new(cyl(0.026, 0.034, 0.06, 14), glass).at(0.0, 0.075, 0.0),
        Part::new(cyl(0.029, 0.029, 0.018, 14), cap).at(0.0, 0.112, 0.0),
        // The amber fill sits inside the transparent shell and stops below the shoulder.
        Part::new(cyl(0.052, 0.055, 0.075, 18), beer).at(0.0, -0.073, 0.0),
        // the label round the middle, a red stripe across it
        Part::new(cyl(0.0655, 0.0655, 0.07, 18), label).at(0.0, -0.04, 0.0),
        Part::new(cyl(0.066, 0.066, 0.016, 18), Surface::matt(0xc2312a)).at(0.0, -0.035, 0.0),
    ]
}

/// Cheeky mode's spirits: a taller, square-shouldered bottle of dark rum with a black cap and a
/// cream label with a red band.
pub fn spirit_bottle() -> Vec<Part> {
    let glass = Surface::shiny(0xb17b42, 0xfff0d0, 110.0)
        .both_sides()
        .see_through(0.28)
        .glow(0x120700);
    let label = Surface::matt(0xf0e6cc);
    let rum = Surface::shiny(0x85400e, 0xd8923d, 50.0);
    vec![
        Part::new(Shape::Cuboid { w: 0.11, h: 0.17, d: 0.07 }, glass).at(0.0, -0.04, 0.0),
        Part::new(cyl(0.03, 0.05, 0.04, 14), glass).at(0.0, 0.065, 0.0),
        Part::new(cyl(0.022, 0.026, 0.06, 12), glass).at(0.0, 0.11, 0.0),
        Part::new(cyl(0.026, 0.026, 0.03, 12), Surface::matt(0x151515)).at(0.0, 0.15, 0.0),
        // A square-shouldered rum fill shows through the glass above and below the label.
        Part::new(Shape::Cuboid { w: 0.086, h: 0.13, d: 0.047 }, rum).at(0.0, -0.06, 0.0),
        // The label on the front and the back, with a red band.
        Part::new(Shape::Cuboid { w: 0.09, h: 0.078, d: 0.073 }, label).at(0.0, -0.045, 0.0),
        Part::new(Shape::Cuboid { w: 0.092, h: 0.016, d: 0.075 }, Surface::matt(0xb3241c)).at(0.0, -0.02, 0.0),
    ]
}

/// The garden gnome.
pub fn gnome() -> Vec<Part> {
    vec![
        Part::new(cyl(0.13, 0.18, 0.28, 12), Surface::matt(0x2d5fa8)).at(0.0, -0.14, 0.0),
        Part::new(cyl(0.135, 0.135, 0.04, 12), Surface::matt(0x3b2a1a)).at(0.0, -0.08, 0.0),
        Part::new(sphere(0.1, 12, 10), Surface::matt(0xf2c9a0)).at(0.0, 0.07, 0.0),
        Part::new(
            Shape::Cone {
                r: 0.11,
                h: 0.2,
                seg: 10,
            },
            Surface::matt(0xffffff),
        )
        .at(0.0, -0.02, 0.05)
        .turn(PI, 0.0, 0.0),
        Part::new(sphere(0.035, 8, 6), Surface::matt(0xe8847a)).at(0.0, 0.07, 0.1),
        Part::new(
            Shape::Cone {
                r: 0.12,
                h: 0.3,
                seg: 12,
            },
            Surface::matt(0xd63a2f),
        )
        .at(0.0, 0.28, 0.0),
    ]
}

/// The crack that only the rare Bum-Out gnome has, round the back.
pub fn bum_crack() -> Vec<Part> {
    let mut v = vec![
        Part::new(
            Shape::Cuboid {
                w: 0.016,
                h: 0.15,
                d: 0.01,
            },
            Surface::matt(0x1c3f73),
        )
        .at(0.0, -0.12, -0.168),
    ];
    for sd in [-1.0, 1.0] {
        v.push(
            Part::new(sphere(0.055, 8, 6), Surface::matt(0x6c93c9))
                .at(sd * 0.045, -0.12, -0.145)
                .stretch(1.0, 1.3, 0.6),
        );
    }
    v
}

/// A raw steak with a broad cut face, a pale fat edge and fine marbling.
pub fn steak() -> Vec<Part> {
    vec![
        Part::new(cyl(0.15, 0.13, 0.05, 12), Surface::shiny(0xc4455a, 0x7b2937, 18.0)).stretch(1.38, 1.0, 1.0),
        Part::new(torus(0.14, 0.018, 6, 16, PI * 1.1), Surface::matt(0xf2d2c8))
            .at(0.0, 0.012, 0.0)
            .turn(HALF_PI, 0.0, 0.0)
            .stretch(1.38, 0.9, 1.0),
        Part::new(sphere(0.035, 8, 6), Surface::matt(0xf2d2c8))
            .at(0.05, 0.02, 0.02)
            .stretch(1.0, 0.4, 1.0),
    ]
}

/// A distinct plump snag: browned casing, rounded ends and narrow char lines.
pub fn snag() -> Vec<Part> {
    let casing = Surface::shiny(0xc75a32, 0x6c2e1b, 20.0);
    let char = Surface::matt(0x52251a);
    let mut v = vec![
        Part::new(
            Shape::Capsule { r: 0.052, len: 0.26, cap: 8, radial: 12 },
            casing,
        )
        .turn(0.0, 0.0, HALF_PI)
        .stretch(1.0, 0.9, 0.92),
        Part::new(sphere(0.014, 8, 6), Surface::matt(0xe28a59)).at(-0.15, 0.028, 0.0),
        Part::new(sphere(0.014, 8, 6), Surface::matt(0xe28a59)).at(0.15, 0.028, 0.0),
    ];
    for (x, angle) in [(-0.08f32, -0.22f32), (0.0, 0.18), (0.08, -0.2)] {
        v.push(
            Part::new(Shape::Cuboid { w: 0.014, h: 0.005, d: 0.06 }, char)
                .at(x, 0.044, 0.0)
                .turn(0.0, angle, 0.0),
        );
    }
    v
}

const TAIL: &[(f32, f32)] = &[
    (0.0, 0.0),
    (-0.1, 0.1),
    (-0.13, 0.1),
    (-0.075, 0.0),
    (-0.13, -0.1),
    (-0.1, -0.1),
];
const DORSAL: &[(f32, f32)] = &[
    (-0.09, 0.0),
    (-0.07, 0.04),
    (-0.04, 0.065),
    (0.0, 0.07),
    (0.03, 0.055),
    (0.07, 0.0),
];
const ANAL: &[(f32, f32)] = &[(-0.06, 0.0), (-0.045, -0.03), (0.0, -0.035), (0.02, 0.0)];
const PEC: &[(f32, f32)] = &[(0.0, 0.0), (-0.06, 0.02), (-0.07, -0.01), (-0.05, -0.03)];

/// The raw fish. Its nose points along +x.
pub fn fish() -> Vec<Part> {
    let body = Surface::shiny(0xffffff, 0xbfd8e6, 70.0).textured(Tex::Fish);
    let fin = Surface::shiny(0x7d9fb2, 0xaaccdd, 40.0)
        .both_sides()
        .see_through(0.88);
    let gill = Surface::matt(0x2c3e4a);
    let eye_w = Surface::shiny(0xffffff, 0x111111, 90.0);
    let eye_r = Surface::matt(0xd8a23a);
    let eye_p = Surface::shiny(0x0a0a0a, 0x111111, 100.0);
    let lip = Surface::matt(0x9fb5c2);
    let mouth = Surface::matt(0x3a1418);
    let mut v = vec![
        Part::new(sphere(0.1, 24, 16), body).stretch(2.4, 0.95, 0.5),
        // the tail hinges at x = -0.225
        Part::new(sphere(0.035, 10, 8), body)
            .at(-0.225 - 0.02, 0.0, 0.0)
            .stretch(1.4, 0.7, 0.35),
        Part::new(Shape::Poly(TAIL), fin).at(-0.225 - 0.03, 0.0, 0.0),
        Part::new(Shape::Poly(DORSAL), fin).at(0.02, 0.075, 0.0),
        Part::new(Shape::Poly(ANAL), fin).at(-0.08, -0.075, 0.0),
    ];
    for z in [-1.0f32, 1.0] {
        v.push(
            Part::new(Shape::Poly(PEC), fin)
                .at(0.08, -0.03, z * 0.045)
                .turn(0.0, z * 0.5, -0.5),
        );
        v.push(
            Part::new(torus(0.04, 0.004, 4, 12, PI * 0.9), gill)
                .at(0.135, 0.0, z * 0.043)
                .turn(0.0, if z > 0.0 { 0.0 } else { PI }, 0.0)
                .stretch(1.0, 1.2, 1.0),
        );
        v.push(Part::new(sphere(0.026, 12, 10), eye_w).at(0.175, 0.03, z * 0.042));
        v.push(
            Part::new(torus(0.017, 0.004, 5, 12, 2.0 * PI), eye_r)
                .at(0.18, 0.03, z * 0.05)
                .turn(0.0, z * HALF_PI, 0.0),
        );
        v.push(Part::new(sphere(0.013, 8, 6), eye_p).at(0.183, 0.03, z * 0.057));
    }
    v.push(
        Part::new(torus(0.022, 0.009, 6, 14, 2.0 * PI), lip)
            .at(0.235, -0.01, 0.0)
            .turn(0.0, HALF_PI, 0.0),
    );
    v.push(
        Part::new(sphere(0.018, 8, 6), mouth)
            .at(0.232, -0.01, 0.0)
            .stretch(0.6, 1.0, 1.0),
    );
    // the whole fish is drawn three times its modelled size
    scaled(v, 3.0)
}

/// The four pool-noodle colours (pink, yellow, green, blue).
pub const NOODLE_COLOURS: [u32; 4] = [0xff5fa8, 0xffd23f, 0x3fd17a, 0x3fa9ff];

/// A pool noodle. `id` picks the colour.
/// The noodle: the browser's had 7 segments of 0.2 m (1.4 m); this one is longer, 8 of 0.24 m.
pub const NOODLE_SEGS: usize = 8;
pub const NOODLE_SEG_LEN: f32 = 0.24;
pub fn noodle(id: u32) -> Vec<Part> {
    let c = NOODLE_COLOURS[(id % 4) as usize];
    let fm = Surface::matt(c);
    let rib = Surface::matt(shade(c, 0.82));
    let dk = Surface::matt(0x3a2a33);
    let (n, h, r) = (NOODLE_SEGS, NOODLE_SEG_LEN, 0.075f32);
    let mut v = Vec::new();
    let mut y = -0.36;
    for i in 0..n {
        if i > 0 {
            y += h;
        }
        let pv = V3::new(0.0, y, 0.0);
        v.push(Part::new(cyl(r, r, h + 0.01, 12), fm).at(0.0, y + h / 2.0, 0.0).in_seg(i, pv));
        if i < n - 1 {
            v.push(Part::new(sphere(r, 12, 8), fm).at(0.0, y + h, 0.0).in_seg(i, pv));
        }
        v.push(
            Part::new(torus(r, 0.008, 4, 12, 2.0 * PI), rib)
                .at(0.0, y + h * 0.5, 0.0)
                .turn(HALF_PI, 0.0, 0.0)
                .in_seg(i, pv),
        );
    }
    v.push(
        Part::new(Shape::Disc { r: 0.03, seg: 10 }, dk)
            .at(0.0, -0.36 - 0.006, 0.0)
            .turn(HALF_PI, 0.0, 0.0),
    );
    v.push(
        Part::new(Shape::Disc { r: 0.03, seg: 10 }, dk)
            .at(0.0, y + h + 0.006, 0.0)
            .turn(-HALF_PI, 0.0, 0.0)
            .in_seg(n - 1, V3::new(0.0, y, 0.0)),
    );
    v
}

/// How a floppy item bends (the browser's `updateWobble` numbers).
#[derive(Clone, Copy, Debug)]
pub struct Floppy {
    /// Spring strength and damping of the wobble.
    pub k: f32,
    pub c: f32,
    /// The most the whole wobble can lean, in radians.
    pub limit: f32,
    /// How much it droops when held.
    pub droop: f32,
    /// How hard each footstep flicks it (the dildo is flicked harder).
    pub step: f32,
    /// How much of the wobble the first link takes, and how much more each next link takes (the
    /// browser uses 0.35 and 0.11): bigger numbers bend more, especially at the tip.
    pub base: f32,
    pub per_link: f32,
}

pub fn floppy(kind: crate::items::ItemKind) -> Option<Floppy> {
    use crate::items::ItemKind as K;
    match kind {
        K::Steak => Some(Floppy { k: 52.0, c: 7.2, limit: 0.46, droop: 0.19, step: 0.55, base: 0.01, per_link: 0.15 }),
        K::Noodle => Some(Floppy { k: 65.0, c: 4.5, limit: 0.75, droop: 0.16, step: 1.0, base: 0.35, per_link: 0.11 }),
        // Heavier rubber springs back more firmly than the long foam noodle.
        K::Dildo => Some(Floppy { k: 110.0, c: 5.5, limit: 0.85, droop: 0.17, step: 1.8, base: 0.35, per_link: 0.11 }),
        _ => None,
    }
}

/// The base colour of each dildo size (the "cheeky" items in Cheeky mode).
pub fn dildo_colour(v: DildoVariant) -> u32 {
    match v {
        DildoVariant::Classic => 0xa44de0,
        DildoVariant::Mini => 0xff6fb0,
        DildoVariant::Jumbo => 0x5a2a8a,
        DildoVariant::Gold => 0xffd23f,
        DildoVariant::Quickie => 0x2ed3c6,
        DildoVariant::LongJohn => 0xff8a3d,
        DildoVariant::Splash => 0x3fa9f5,
        DildoVariant::NeonLucky => 0x5cff3a,
    }
}

/// The surface of a dildo (Marcus, 6 Oct 2026): each one gets one at random, so no two in a yard
/// need look alike. The shape and size come from the type; the skin is only the texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DildoSkin {
    /// Raised bumps, thin rings and veins (the original look).
    Studded,
    /// Plain and smooth.
    Smooth,
    /// Fat rings round it, like a stack of rubber bands.
    Ribbed,
    /// Fine grooves running up and down.
    Rilled,
    /// A ridge winding round it like a barber's pole.
    Spiral,
    /// Lots of fat veins.
    Veiny,
}

impl DildoSkin {
    pub const ALL: [DildoSkin; 6] = [
        DildoSkin::Studded,
        DildoSkin::Smooth,
        DildoSkin::Ribbed,
        DildoSkin::Rilled,
        DildoSkin::Spiral,
        DildoSkin::Veiny,
    ];

    /// A random-looking but repeatable pick from the item's number (the same item always has the
    /// same skin, on every computer).
    pub fn from_id(id: u32) -> DildoSkin {
        let mut x = id.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        DildoSkin::ALL[(x % DildoSkin::ALL.len() as u32) as usize]
    }

    /// The smallest item number that has this skin (so every dildo with the same skin and size
    /// can share one model).
    pub fn canonical_id(self) -> u32 {
        (0..).find(|n| DildoSkin::from_id(*n) == self).unwrap_or(0)
    }
}

/// The original look (studded), used by the chest display and the tests.
pub fn dildo(variant: DildoVariant) -> Vec<Part> {
    dildo_skin(variant, DildoSkin::Studded)
}

/// The cheeky item, in one of its sizes and one of its skins: a suction-cup base and a stack of
/// segments with a rounded tip. (The JavaScript game also lets it flop about; that comes later.)
pub fn dildo_skin(variant: DildoVariant, skin: DildoSkin) -> Vec<Part> {
    let base_c = dildo_colour(variant);
    // Neon Lucky glows properly (the others have only a faint inner light)
    let glow = if variant == DildoVariant::NeonLucky { 0.85 } else { 0.22 };
    let mk = |mul: f32, spec: u32, shine: f32| {
        let c = shade(base_c, mul);
        Surface::shiny(c, spec, shine).glow(shade(c, glow))
    };
    let body = mk(1.0, 0x9a70b0, 55.0);
    let vein = mk(0.88, 0x9a70b0, 40.0);
    let base = mk(0.72, 0x604070, 50.0);
    // surface texture (step 2c): darker ribbing rings and lighter raised bumps
    let rib = mk(0.8, 0x9a70b0, 40.0);
    let bump = mk(1.14, 0xc8a0d8, 70.0);
    let groove = mk(0.7, 0x604070, 30.0);

    let dr = 0.1f32;
    let h = 0.155f32;
    let mut v = vec![
        Part::new(cyl(0.145, 0.172, 0.07, 20), base).at(0.0, -0.17, 0.0),
        Part::new(torus(0.172, 0.019, 6, 20, 2.0 * PI), base)
            .at(0.0, -0.195, 0.0)
            .turn(HALF_PI, 0.0, 0.0),
    ];
    let mut y = -0.145;
    for i in 0..7usize {
        if i > 0 {
            y += h;
        }
        let pv = V3::new(0.0, y, 0.0);
        let r0 = dr - i as f32 * 0.004;
        let r1 = dr - (i as f32 + 1.0) * 0.004;
        v.push(Part::new(cyl(r1, r0, 0.167, 16), body).at(0.0, y + h / 2.0, 0.0).in_seg(i, pv));
        if i < 6 {
            v.push(Part::new(sphere(r1, 14, 8), body).at(0.0, y + h, 0.0).in_seg(i, pv));
        }
        match skin {
            DildoSkin::Studded => {
            // ribbing: two thin rings round every link, a little wider than the shaft
            for f in [0.3f32, 0.72] {
                v.push(
                    Part::new(torus(r0 - 0.0015, 0.0085, 5, 18, 2.0 * PI), rib)
                        .at(0.0, y + h * f, 0.0)
                        .turn(HALF_PI, 0.0, 0.0)
                        .in_seg(i, pv),
                );
            }
            // little raised bumps scattered round the shaft (the same every time)
            for k in 0..5usize {
                let a = (i * 5 + k) as f32 * 2.399 + 0.5; // golden-angle spread
                let f = 0.18 + 0.64 * ((k * 3 + i * 2) % 5) as f32 / 4.0;
                v.push(
                    Part::new(sphere(0.0125, 6, 4), bump)
                        .at(a.cos() * (r0 + 0.002), y + h * f, a.sin() * (r0 + 0.002))
                        .stretch(1.0, 0.8, 1.0)
                        .in_seg(i, pv),
                );
            }
            if i <= 4 {
                let r = r0;
                let a = i as f32 * 1.9;
                v.push(
                    Part::new(cyl(0.012, 0.012, 0.16, 5), vein)
                        .at(a.cos() * r * 0.93, y + h / 2.0, a.sin() * r * 0.93)
                        .turn(a.sin() * 0.22, 0.0, -a.cos() * 0.22)
                        .in_seg(i, pv),
                );
                if i % 2 == 0 {
                    let b = a + 2.4;
                    v.push(
                        Part::new(cyl(0.012, 0.012, 0.16, 5), vein)
                            .at(b.cos() * r * 0.93, y + h * 0.55, b.sin() * r * 0.93)
                            .stretch(1.0, 0.7, 1.0)
                            .turn(-b.sin() * 0.3, 0.0, b.cos() * 0.3)
                            .in_seg(i, pv),
                    );
                }
            }

            }
            DildoSkin::Smooth => {}
            DildoSkin::Ribbed => {
                // five fat rings round every link
                for k in 0..5usize {
                    let f = 0.12 + 0.76 * k as f32 / 4.0;
                    v.push(
                        Part::new(torus(r0 + 0.002, 0.015, 5, 18, 2.0 * PI), rib)
                            .at(0.0, y + h * f, 0.0)
                            .turn(HALF_PI, 0.0, 0.0)
                            .in_seg(i, pv),
                    );
                }
            }
            DildoSkin::Rilled => {
                // twelve fine grooves up and down every link (thin dark rods lying in the surface)
                for k in 0..12usize {
                    let a = k as f32 / 12.0 * 2.0 * PI;
                    v.push(
                        Part::new(cyl(0.0045, 0.0045, 0.15, 4), groove)
                            .at(a.cos() * (r0 - 0.0005), y + h / 2.0, a.sin() * (r0 - 0.0005))
                            .in_seg(i, pv),
                    );
                }
            }
            DildoSkin::Spiral => {
                // twelve short ridges per link, each lying along the winding path (a bit over
                // half a turn per link), so they join into one spiral from link to link
                for k in 0..12usize {
                    let f = (k as f32 + 0.5) / 12.0;
                    let a = (i as f32 + f) * 2.0 * PI * 0.55;
                    let rr = r0 - (r0 - r1) * f;
                    v.push(
                        Part::new(cyl(0.0075, 0.0075, 0.075, 4), rib)
                            .at(a.cos() * (rr + 0.0015), y + h * f, a.sin() * (rr + 0.0015))
                            // lean the ridge sideways along the surface, the way the spiral goes
                            .turn(a.cos() * 0.85, 0.0, a.sin() * 0.85)
                            .in_seg(i, pv),
                    );
                }
            }
            DildoSkin::Veiny => {
                // three long, slightly sideways veins on every link, wandering round the shaft
                // from one link to the next
                for k in 0..3usize {
                    let a = k as f32 * 2.1 + i as f32 * 0.35;
                    v.push(
                        Part::new(cyl(0.011, 0.011, 0.19, 5), vein)
                            .at(a.cos() * r0 * 0.98, y + h / 2.0, a.sin() * r0 * 0.98)
                            .turn(a.cos() * 0.22, 0.0, a.sin() * 0.22)
                            .in_seg(i, pv),
                    );
                }
            }
        }
    }
    // the head: a rounded tip with a flared rim, on the last segment
    let last = V3::new(0.0, y, 0.0);
    v.push(
        Part::new(sphere(0.097, 16, 12), body)
            .at(0.0, y + h + 0.08, 0.0)
            .stretch(1.0, 1.25, 1.0)
            .in_seg(6, last),
    );
    v.push(
        Part::new(torus(0.094, 0.022, 8, 18, 2.0 * PI), body)
            .at(0.0, y + h + 0.02, 0.0)
            .turn(HALF_PI, 0.0, 0.0)
            .in_seg(6, last),
    );
    // a second ridge under the head and a ring of bumps on the cup (more texture)
    v.push(
        Part::new(torus(0.1, 0.012, 5, 18, 2.0 * PI), rib)
            .at(0.0, y + h - 0.02, 0.0)
            .turn(HALF_PI, 0.0, 0.0)
            .in_seg(6, last),
    );
    if skin == DildoSkin::Studded {
        for k in 0..8usize {
            let a = k as f32 / 8.0 * 2.0 * PI;
            v.push(Part::new(sphere(0.014, 6, 4), bump).at(a.cos() * 0.155, -0.176, a.sin() * 0.155));
        }
    }
    scaled(v, dildo_scale(variant))
}

/// How big each size is.
pub fn dildo_scale(v: DildoVariant) -> f32 {
    v.def().scale
}

/// Opaque latex keeps the small projectile legible; a tied neck distinguishes it from a ball.
pub fn water_balloon(id: u32) -> Vec<Part> {
    let color = [0x25b8ed, 0xf878a4, 0xffc935, 0x64d5ba][id as usize % 4];
    let latex = Surface::shiny(color, 0xffffff, 26.0);
    vec![
        Part::new(sphere(0.25, 20, 14), latex).at(0.0,-0.025,0.0).stretch(1.06, 1.12, 1.03),
        Part::new(cyl(0.022, 0.052, 0.065, 12), latex).at(0.0, 0.28, 0.0),
        Part::new(sphere(0.04, 10, 6), latex).at(0.0, 0.33, 0.0).stretch(1.2, 0.6, 1.0),
        Part::new(Shape::Cone { r: 0.031, h: 0.026, seg: 10 }, latex).at(0.014, 0.35, 0.0).turn(0.0,0.0,-0.3),
    ]
}

/// The model for any kind of item. `id` is used for the noodle's colour; `variant` for the
/// dildo's size.
pub fn item(kind: crate::items::ItemKind, id: u32, variant: Option<DildoVariant>) -> Vec<Part> {
    use crate::items::ItemKind as K;
    match kind {
        K::Teddy => teddy(),
        // for the stubby, `id` says what it is: 0 the VP can, 1 a beer bottle, 2 spirits
        K::Stubby => match id {
            1 => beer_bottle(),
            2 => spirit_bottle(),
            3 => lemonade_can(),
            _ => stubby(),
        },
        K::WaterBalloon => water_balloon(id),
        K::Steak => steak(),
        K::Snag => snag(),
        K::Fish => fish(),
        K::Noodle => noodle(id),
        K::Dildo => dildo_skin(variant.unwrap_or(DildoVariant::Classic), DildoSkin::from_id(id)),
    }
}

/// An item in the step 2c look: the browser model plus a few details that make it read better
/// close up (`polished` false gives exactly the browser model). Items are hero parts.
pub fn item_look(kind: crate::items::ItemKind, id: u32, variant: Option<DildoVariant>, polished: bool) -> Vec<Part> {
    let mut v = item(kind, id, variant);
    if polished {
        v.extend(item_extras(kind));
        // A3.8: gameplay items are bolder than the background: richer colour, a little lighter
        for p in &mut v {
            let s = &mut p.surface;
            if !(s.unlit || s.additive || s.alpha < 1.0 || s.emissive != 0 || s.tex.is_some()) {
                s.color = punch(s.color, 0.78, 1.0);
            }
        }
    }
    // the skin details of a dildo are tiny: an outline round each would drown them
    let fine = kind == crate::items::ItemKind::Dildo;
    v.into_iter().map(|p| if fine && is_fine(&p) { p } else { p.soft_hero() }).collect()
}

/// A tiny detail (a groove, a bump, a thin ring) that is too small to carry its own outline.
fn is_fine(p: &Part) -> bool {
    match p.shape {
        Shape::Cylinder { top, bottom, .. } => top.max(bottom) < 0.02,
        Shape::Torus { tube, .. } => tube < 0.02,
        Shape::Sphere { r, .. } => r < 0.03,
        _ => false,
    }
}

/// Richer, brighter colour: `sat` times the colour's distance from grey, then `val` times
/// everything (so 1.3, 1.1 is "30% more colour, 10% brighter"). White and black stay as they are.
pub fn punch(color: u32, sat: f32, val: f32) -> u32 {
    let ch = |s: u32| ((color >> s) & 0xff) as f32;
    let (r, g, b) = (ch(16), ch(8), ch(0));
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let f = |c: f32| (((lum + (c - lum) * sat) * val).clamp(0.0, 255.0)).round() as u32;
    (f(r) << 16) | (f(g) << 8) | f(b)
}

/// Mark every part of a model as a hero part.
pub fn mark_hero(parts: Vec<Part>) -> Vec<Part> {
    parts.into_iter().map(Part::hero).collect()
}

/// The extra details (step 2c, "Items get a second look").
pub fn item_extras(kind: crate::items::ItemKind) -> Vec<Part> {
    use crate::items::ItemKind as K;
    match kind {
        K::Teddy => {
            let mut v = vec![
                // a stitched seam down the tummy, a patch, and a red bow tie
                Part::new(Shape::Cuboid { w: 0.008, h: 0.17, d: 0.006 }, Surface::matt(0x5a3418)).at(0.0, -0.06, 0.148),
                Part::new(sphere(0.045, 8, 6), Surface::matt(0xd8a46a)).at(-0.1, -0.13, 0.11).stretch(1.0, 1.0, 0.35),
                Part::new(sphere(0.022, 6, 4), Surface::matt(0xd63a2f)).at(0.0, 0.03, 0.13),
            ];
            for k in 0..5 {
                v.push(Part::new(Shape::Cuboid { w: 0.03, h: 0.004, d: 0.006 }, Surface::matt(0x5a3418)).at(0.0, -0.13 + k as f32 * 0.035, 0.149));
            }
            for sx in [-1.0f32, 1.0] {
                v.push(Part::new(Shape::Cone { r: 0.03, h: 0.06, seg: 6 }, Surface::matt(0xd63a2f)).at(sx * 0.035, 0.03, 0.125).turn(0.0, 0.0, -sx * HALF_PI));
            }
            v
        }
        K::WaterBalloon => Vec::new(),
        K::Steak => {
            let mut v = Vec::new();
            // grill marks across the top and streaks of marbling
            for k in 0..3 {
                v.push(
                    Part::new(Shape::Cuboid { w: 0.3, h: 0.006, d: 0.018 }, Surface::matt(0x5a1a14))
                        .at(-0.02, 0.027, -0.07 + k as f32 * 0.07)
                        .turn(0.0, 0.6, 0.0),
                );
            }
            for (x, z, a) in [(-0.06f32, 0.04f32, 0.3f32), (0.07, -0.05, -0.5)] {
                v.push(Part::new(Shape::Cuboid { w: 0.09, h: 0.005, d: 0.01 }, Surface::matt(0xf2d2c8)).at(x, 0.026, z).turn(0.0, a, 0.0));
            }
            v
        }
        K::Snag => {
            let mut v = Vec::new();
            // Tiny beads of blistered casing and a warm highlight along the top.
            for (x, z) in [(-0.11f32, 0.018f32), (-0.035, 0.025), (0.055, 0.02), (0.12, 0.014)] {
                v.push(Part::new(sphere(0.008, 6, 4), Surface::matt(0x9b3c24)).at(x, 0.043, z));
            }
            v.push(Part::new(Shape::Cuboid { w: 0.18, h: 0.006, d: 0.008 }, Surface::matt(0xe69a69)).at(0.0, 0.046, -0.018));
            v
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemKind;

    #[test]
    fn the_polished_items_only_add_to_the_browser_models() {
        for k in ItemKind::ALL {
            let plain = item(k, 0, None);
            let fancy = item_look(k, 0, None, true);
            assert!(fancy.len() >= plain.len());
            assert_eq!(item_look(k, 0, None, false).len(), plain.len());
        }
        assert!(item_extras(ItemKind::Teddy).len() > 3);
    }

    #[test]
    fn every_item_has_a_model() {
        for k in ItemKind::ALL {
            assert!(!item(k, 0, None).is_empty(), "{k:?}");
        }
    }

    #[test]
    fn part_counts_match_the_browser_models() {
        assert_eq!(teddy().len(), 3 + 2 * 4 + 2); // body, belly, head, ears/arms/legs/eyes x2, muzzle, nose
        assert_eq!(stubby().len(), 6);
        assert_eq!(gnome().len(), 6);
        assert_eq!(steak().len(), 3);
        assert_eq!(bum_crack().len(), 3);
        // 5 body parts, then per side: pec, gill, eye white, iris, pupil; plus lip and mouth
        assert_eq!(fish().len(), 5 + 2 * 5 + 2);
        // 8 segments (cylinder + rib), 7 joints, 2 end caps
        assert_eq!(noodle(0).len(), NOODLE_SEGS * 2 + (NOODLE_SEGS - 1) + 2);
        // cup, lip, 7 shafts, 6 joints, 5 + 3 veins, head, rim
        // plus per link 2 ribs and 5 bumps, a head ridge and 8 bumps on the cup
        assert_eq!(dildo(DildoVariant::Classic).len(), 2 + 7 + 6 + 8 + 2 + 7 * 7 + 1 + 8);
    }

    #[test]
    fn fish_is_drawn_three_times_bigger() {
        let body = &fish()[0];
        assert!((body.scale.x - 2.4 * 3.0).abs() < 1e-5);
        assert!((body.scale.z - 0.5 * 3.0).abs() < 1e-5);
        // the nose (lip) sits at 0.235 * 3 along x
        let lip = fish().into_iter().rev().nth(1).unwrap();
        assert!((lip.pos.x - 0.705).abs() < 1e-5);
    }

    #[test]
    fn every_dildo_gets_a_skin_at_random_but_always_the_same_one() {
        let mut seen = std::collections::HashSet::new();
        let mut counts = [0usize; 6];
        for id in 0..600u32 {
            let s = DildoSkin::from_id(id);
            assert_eq!(s, DildoSkin::from_id(id), "repeatable");
            seen.insert(s);
            counts[DildoSkin::ALL.iter().position(|x| *x == s).unwrap()] += 1;
        }
        assert_eq!(seen.len(), 6, "all six turn up");
        assert!(counts.iter().all(|c| (60..140).contains(c)), "roughly an equal share each: {counts:?}");
        // neighbouring items do not all look alike
        let run = (0..12u32).map(DildoSkin::from_id).collect::<std::collections::HashSet<_>>();
        assert!(run.len() >= 3);
    }

    #[test]
    fn each_skin_is_a_different_dildo_on_the_same_body() {
        let studded = dildo_skin(DildoVariant::Classic, DildoSkin::Studded);
        assert_eq!(studded.len(), dildo(DildoVariant::Classic).len(), "studded is the original");
        let mut lens = std::collections::HashSet::new();
        for skin in DildoSkin::ALL {
            let parts = dildo_skin(DildoVariant::Classic, skin);
            // every skin keeps the body: seven links with their joints, so it still flops
            let links: std::collections::HashSet<u8> = parts.iter().filter_map(|p| p.seg.map(|(i, _)| i)).collect();
            assert_eq!(links.len(), 7, "{skin:?}");
            assert!(parts.iter().all(|p| p.pos.x.is_finite() && p.pos.y.is_finite()));
            lens.insert(parts.len());
        }
        assert!(lens.len() >= 5, "the skins are built differently ({lens:?})");
        assert!(dildo_skin(DildoVariant::Classic, DildoSkin::Smooth).len() < studded.len());
        // the item model uses the item's own skin
        let want = dildo_skin(DildoVariant::Jumbo, DildoSkin::from_id(77)).len();
        assert_eq!(item(crate::items::ItemKind::Dildo, 77, Some(DildoVariant::Jumbo)).len(), want);
    }

    #[test]
    fn the_tiny_skin_details_get_no_outline_but_the_body_does() {
        use crate::items::ItemKind;
        let parts = item_look(ItemKind::Dildo, 5, Some(DildoVariant::Classic), true);
        let outlined = parts.iter().filter(|p| p.hero).count();
        assert!(outlined > 5 && outlined < parts.len(), "{outlined} of {}", parts.len());
        assert!(parts.iter().filter(|p| p.hero).all(|p| p.soft), "thin soft line only");
        // everything else keeps its outline
        assert!(item_look(ItemKind::Teddy, 1, None, true).iter().all(|p| p.hero));
    }

    #[test]
    fn dildo_sizes_scale_the_whole_model() {
        let top = |v: DildoVariant| dildo(v).iter().map(|p| p.pos.y).fold(f32::MIN, f32::max);
        let classic = top(DildoVariant::Classic);
        let jumbo = top(DildoVariant::Jumbo);
        let mini = top(DildoVariant::Mini);
        assert!((jumbo / classic - 1.38).abs() < 1e-4);
        assert!((mini / classic - 0.66).abs() < 1e-4);
    }

    #[test]
    fn the_dildo_is_about_a_metre_tall_with_its_head_on() {
        let top = dildo(DildoVariant::Classic)
            .iter()
            .map(|p| p.pos.y)
            .fold(f32::MIN, f32::max);
        // base at -0.2, head near 1.02
        assert!((1.0..1.05).contains(&top), "{top}");
    }

    #[test]
    fn noodle_colours_cycle_with_the_id() {
        assert_eq!(noodle(0)[0].surface.color, NOODLE_COLOURS[0]);
        assert_eq!(noodle(5)[0].surface.color, NOODLE_COLOURS[1]);
        // ribs are a darker shade of the same colour
        let rib = noodle(0)[2].surface.color;
        assert_eq!(rib, shade(NOODLE_COLOURS[0], 0.82));
        assert!(rib < NOODLE_COLOURS[0]);
    }

    #[test]
    fn shade_scales_each_channel() {
        assert_eq!(shade(0x808080, 0.5), 0x404040);
        assert_eq!(shade(0xff0000, 2.0), 0xff0000);
        assert_eq!(shade(0x102030, 1.0), 0x102030);
    }

    #[test]
    fn grouped_parts_are_flattened_correctly() {
        // a part at (1, 0, 0) inside a group turned a quarter about y and scaled by 2
        let p = Part::new(
            Shape::Cuboid {
                w: 1.0,
                h: 1.0,
                d: 1.0,
            },
            Surface::matt(0),
        )
        .at(1.0, 0.0, 0.0)
        .inside(
            V3::new(0.0, 5.0, 0.0),
            Quat::from_axis_angle(V3::new(0.0, 1.0, 0.0), HALF_PI),
            2.0,
        );
        assert!(
            p.pos.x.abs() < 1e-5 && (p.pos.y - 5.0).abs() < 1e-5 && (p.pos.z + 2.0).abs() < 1e-5
        );
        assert!((p.scale.x - 2.0).abs() < 1e-6);
    }

    #[test]
    fn only_the_fish_and_the_can_use_pictures() {
        let textured = |parts: Vec<Part>| parts.iter().filter(|p| p.surface.tex.is_some()).count();
        assert_eq!(textured(stubby()), 1);
        assert_eq!(textured(fish()), 2); // the body and the tail stalk
        assert_eq!(textured(teddy()), 0);
        assert_eq!(textured(dildo(DildoVariant::Gold)), 0);
    }

    #[test]
    fn dildo_colours_match_the_variants() {
        assert_eq!(dildo_colour(DildoVariant::Classic), 0xa44de0);
        assert_eq!(dildo_colour(DildoVariant::Gold), 0xffd23f);
        // the body gets a glow of 22% of its own colour
        let p = &dildo(DildoVariant::Gold)[2];
        assert_eq!(p.surface.color, 0xffd23f);
        assert_eq!(p.surface.emissive, shade(0xffd23f, 0.22));
    }
}
