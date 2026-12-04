//! Faces (customization step 3): the mouth on every blob's head, built from small shapes in code
//! so each kind can be picked in the menu and change with the blob's mood (C10.9).
//!
//! Every head that should wear a face gets a `HeadNode` when its model loads. `sync_faces`
//! builds the mouth on it, and builds it again whenever the wanted look or the mood changes
//! (it is only a handful of little parts). The mouth sits on the front of the head just below
//! the eyes, sized to the head, and moves with the head (and its wonky tilt).

use bbq_core::character::Character;
use bbq_core::appearance::{Appearance, Brows, Hair, Hat, Mouth, Palette};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use crate::game::Game;
use crate::menu::Settings;

/// Gaze tuning. Positive input is up; model heads face +Z, opposite the camera's -Z.
pub const GAZE_UP: f32 = 0.88;
pub const GAZE_DOWN: f32 = 0.72;
pub const GAZE_RESPONSE: f32 = 12.0;
const GAZE_NECK_DROP: f32 = 0.22;

/// Whose face this head wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceOwner {
    /// A blob in the yard (its index in `Game::dummies`).
    Blob(usize),
    /// The menu preview (your own look).
    Preview,
    /// Somebody's figure in the online lobby's line-up (by their number in the yard).
    Lobby(u32),
}

/// A blob's head: the face goes on it.
#[derive(Component, Clone, Copy)]
pub struct HeadNode {
    pub owner: FaceOwner,
    /// Draw on this render layer (the preview has its own).
    pub layer: Option<usize>,
}

/// What the mouth is doing (C10.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mood {
    #[default]
    Normal,
    /// Stunned or knocked down: a round "O".
    Ouch,
    /// Drinking: a small round "o" for the sip.
    Sip,
    /// Winding up a throw: gritted teeth.
    Grit,
    /// Ready in the lobby: a big open grin and raised brows.
    Cheer,
}

/// The mouth that is on a head now (so it is only rebuilt when something changes).
#[derive(Component, Clone, Copy, PartialEq)]
struct FaceShown {
    mouth: Mouth,
    brows: Brows,
    brow_colour: u32,
    hair: Hair,
    hair_colour: u32,
    hat: Hat,
    hat_colour: u32,
    /// The colour of the (sunburnt) nose, from the body colour.
    nose: u32,
    mood: Mood,
}

/// The mouth's root on the head; drunk blobs' mouths wobble.
#[derive(Component)]
struct MouthRoot {
    owner: FaceOwner,
    /// The mouth wobbles when drunk; brows do not.
    mouth: bool,
}

#[derive(Resource)]
pub(crate) struct FaceKit {
    pub glint: Handle<Mesh>,
    pub glint_material: Handle<StandardMaterial>,
    ball: Handle<Mesh>,
    sculpted: std::collections::HashMap<String, Handle<Mesh>>,
    /// One material per hair or brow colour, made when first needed.
    hair: std::collections::HashMap<u32, Handle<StandardMaterial>>,
    dark: Handle<StandardMaterial>,
    teeth: Handle<StandardMaterial>,
    tongue: Handle<StandardMaterial>,
}

/// Which part of the body a mesh is, so it can be painted in the look's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TintPart {
    Body,
    Head,
    Foot,
    Singlet,
    Thong,
    Shorts,
}

/// One of the shorts shells on a model: the model has both kinds and the look picks which shows.
#[derive(Component, Clone, Copy)]
pub struct ShortsPiece {
    pub owner: FaceOwner,
    pub kind: bbq_core::appearance::Shorts,
}

/// Optional uniform geometry and the sandals it replaces.
#[derive(Component, Clone, Copy)]
pub(crate) struct OutfitPiece {
    pub owner: FaceOwner,
    pub outfit: Option<u8>,
}

pub(crate) fn is_morphing_top(name: &str) -> bool {
    name.starts_with("Singlet") || matches!(name, "PicnicFabric" | "RoadCrewFabric" | "DuskRunnerFabric")
}

fn sync_outfits(
    game: Res<Game>,
    settings: Res<Settings>,
    online: Option<Res<crate::online::Online>>,
    mut pieces: Query<(&OutfitPiece, &mut Visibility)>,
) {
    for (piece, mut visibility) in &mut pieces {
        let look = match piece.owner {
            FaceOwner::Preview => Some(settings.look),
            FaceOwner::Blob(i) => game.dummies.get(i).map(|blob| blob.look),
            FaceOwner::Lobby(id) => online.as_deref()
                .and_then(|online| crate::lobby::lobby_look(online, &settings, id))
                .map(|entry| entry.1),
        };
        let Some(look) = look else { continue };
        visibility.set_if_neq(if look.tailored_outfit() == piece.outfit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// A mesh that wears one of the look's colours.
#[derive(Component, Clone, Copy)]
pub struct LookTint {
    pub owner: FaceOwner,
    pub part: TintPart,
}

/// The colour a tinted mesh has now.
#[derive(Component, Clone, Copy, PartialEq)]
struct TintShown(u32);

/// The body, head and foot colours from a body colour (the head and hands a little lighter, the
/// feet a little darker, as the blobs have always been).
pub fn shade_of(part: TintPart, base: u32) -> u32 {
    let k = match part {
        TintPart::Head => 1.18,
        TintPart::Foot => 0.78,
        _ => 1.0,
    };
    let ch = |s: u32| {
        let c = ((base >> s) & 0xff) as f32;
        let v = if k > 1.0 { c + (255.0 - c) * (k - 1.0) * 1.6 } else { c * k };
        v.clamp(0.0, 255.0).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn owner_character(
    owner: FaceOwner,
    settings: &Settings,
    cast: &crate::characters::Cast,
    online: Option<&crate::online::Online>,
) -> Option<Character> {
    match owner {
        FaceOwner::Preview => Some(settings.character),
        FaceOwner::Blob(i) => Some(cast.character_of(i)),
        FaceOwner::Lobby(id) => online.and_then(|o| crate::lobby::lobby_look(o, settings, id)).map(|l| l.0),
    }
}

/// Paint every tinted mesh in its owner's colours. Bots keep their own body colours (only their
/// singlet and thongs follow their look); you in the preview, and people online, wear your look.
fn sync_tints(
    mut commands: Commands,
    game: Res<Game>,
    settings: Res<Settings>,
    online: Option<Res<crate::online::Online>>,
    assets: Res<AssetServer>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cast: Res<crate::characters::Cast>,
    mut cache: Local<std::collections::HashMap<(u32, u8, u8, bool, bool), Handle<StandardMaterial>>>,
    lighting: Res<crate::lighting::LookMode>,
    mut images: ResMut<Assets<Image>>,
    mut dirt_kit: Local<crate::dirt::DirtKit>,
    q: Query<(Entity, &LookTint, Option<&TintShown>)>,
) {
    for (e, t, shown) in &q {
        let (look, own_body) = match t.owner {
            FaceOwner::Preview => (settings.look, true),
            FaceOwner::Lobby(id) => match online.as_deref().and_then(|o| crate::lobby::lobby_look(o, &settings, id)) {
                Some(l) => (l.1, true),
                None => continue,
            },
            FaceOwner::Blob(i) => match game.dummies.get(i) {
                Some(d) => (d.look, d.remote.is_some()),
                None => continue,
            },
        };
        let character = owner_character(t.owner, &settings, &cast, online.as_deref());
        let skin = matches!(t.part, TintPart::Body | TintPart::Head | TintPart::Foot);
        let gumdrop = character == Some(Character::Gumdrop) && matches!(t.owner, FaceOwner::Blob(_));
        let satin = skin && gumdrop && crate::poolside_style::active(*lighting, game.rules.mode);
        let mut bot_skin = None;
        let colour = match t.part {
            TintPart::Body | TintPart::Head | TintPart::Foot => {
                if own_body {
                    shade_of(t.part, look.colour(Palette::Body))
                } else if gumdrop && let FaceOwner::Blob(i) = t.owner {
                    // Keep the original bot palette at full precision when swapping finishes.
                    let i = i % crate::characters::BLOB_COLOURS.len();
                    let base = crate::characters::BLOB_COLOURS[i];
                    let (part, colour) = match t.part {
                        TintPart::Head => (1, crate::characters::lighter(base)),
                        TintPart::Foot => (2, crate::characters::darker(base)),
                        _ => (0, base),
                    };
                    bot_skin = Some(colour);
                    (1 << 28) | (i as u32 * 3 + part)
                } else {
                    continue;
                }
            }
            TintPart::Singlet => look.colour(Palette::Singlet),
            TintPart::Thong => look.colour(Palette::Thong),
            TintPart::Shorts => look.colour(Palette::Shorts),
        };
        let worn = matches!(character, Some(Character::Egg | Character::Gumdrop))
            && matches!(t.part, TintPart::Singlet | TintPart::Thong);
        // Work in the same linear colour space as the rest of the material palette.
        let base = bot_skin.unwrap_or_else(|| crate::models::hex(colour)).to_linear();
        let tint = if worn {
            base.mix(&LinearRgba::new(0.66, 0.55, 0.40, 1.0), 0.16)
        } else {
            base
        };
        let dirt = if matches!(t.part, TintPart::Singlet | TintPart::Shorts) { crate::dirt::level_of(look.dirt) } else { 0 };
        let shown_key = colour | (dirt as u32) << 24 | (u32::from(worn) << 31) | (u32::from(satin) << 30);
        if shown.map(|s| s.0) == Some(shown_key) {
            continue;
        }
        let m = cache
            .entry((colour, if skin { 0 } else if t.part == TintPart::Thong { 1 } else { 2 }, dirt, worn, satin))
            .or_insert_with(|| {
                if satin {
                    mats.add(crate::poolside_style::satin(base.into()))
                } else if skin {
                    mats.add(crate::style::body_material(base.into(), &assets))
                } else if matches!(t.part, TintPart::Singlet | TintPart::Shorts) {
                    let picture = dirt_kit.picture(dirt, &mut images);
                    mats.add(crate::style::cloth_material(tint.into(), &assets, picture))
                } else {
                    mats.add(StandardMaterial {
                        base_color: tint.into(),
                        perceptual_roughness: if worn { 0.83 } else { 0.45 },
                        reflectance: if worn { 0.18 } else { 0.35 },
                        base_color_texture: worn.then(|| assets.load("textures/plastic.png")),
                        ..default()
                    })
                }
            })
            .clone();
        commands.entity(e).try_insert((MeshMaterial3d(m), TintShown(shown_key)));
    }
}

/// Which kind of shorts a model node is (the models carry both kinds).
pub fn shorts_kind(name: &str) -> Option<bbq_core::appearance::Shorts> {
    // the shorts and their waistband and cuffs ("Shorts_budgies", "Shorts_budgies_band"...)
    if name.starts_with("Shorts_budgies") {
        Some(bbq_core::appearance::Shorts::Budgies)
    } else if name.starts_with("Shorts_boardies") {
        Some(bbq_core::appearance::Shorts::Boardies)
    } else {
        None
    }
}

/// Show the kind of shorts a look wears (and none of the other kind).
fn sync_shorts(
    game: Res<Game>,
    settings: Res<Settings>,
    online: Option<Res<crate::online::Online>>,
    mut q: Query<(Entity, &ShortsPiece, &mut Visibility, &mut Transform)>,
    mut offsets: Local<std::collections::HashMap<Entity,f32>>,
) {
    offsets.retain(|e,_|q.contains(*e));
    for (e,p, mut v,mut tf) in &mut q {
        let remaining=if game.rules.mode==bbq_core::GameMode::Race {
            match p.owner {FaceOwner::Blob(i)=>game.dummies.get(i).and_then(|d|game.race.racers.get(&d.id)).map_or(0.0,|r|(r.tug_until-game.now).max(0.0)),_=>0.0}
        }else{0.0};
        let elapsed=crate::race::TUG_TIME-remaining;
        let offset=if remaining>0.0 {0.035*(elapsed*24.0).sin()*(-elapsed*4.0).exp()}else{0.0};
        tf.translation.x+=offset-offsets.insert(e,offset).unwrap_or(0.0);

        let look = match p.owner {
            FaceOwner::Preview => settings.look,
            FaceOwner::Lobby(id) => match online.as_deref().and_then(|o| crate::lobby::lobby_look(o, &settings, id)) {
                Some(l) => l.1,
                None => continue,
            },
            FaceOwner::Blob(i) => match game.dummies.get(i) {
                Some(d) => d.look,
                None => continue,
            },
        };
        let want = if look.shorts == p.kind { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
}

pub struct FacePlugin;

impl Plugin for FacePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, make_kit)// after Update, so a model swapped or thrown away this frame is already gone
            .add_systems(PostUpdate, (rig_head_forms, shape_heads, sync_faces, wobble_mouths, sync_tints, gradient_skin, sync_outfits, sync_shorts).chain().after(crate::legs::rig_legs).before(bevy::transform::TransformSystems::Propagate));
    }
}

fn make_kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let m = |c: u32, rough: f32| StandardMaterial { base_color: crate::models::hex(c), perceptual_roughness: rough, reflectance: 0.25, ..default() };
    commands.insert_resource(FaceKit {
        glint: meshes.add(Sphere::new(1.0).mesh().uv(12, 8)),
        glint_material: mats.add(StandardMaterial { base_color: Color::srgb(1.0, 0.97, 0.9), unlit: true, ..default() }),
        sculpted: if crate::style::current() == crate::style::Style::Pop { crate::face_meshes::load(&mut meshes) } else { Default::default() },
        ball: meshes.add(Sphere::new(1.0).mesh().uv(16, 10)),
        hair: Default::default(),
        dark: mats.add(m(if crate::style::current() == crate::style::Style::Pop { 0x24100e } else { 0x3a1812 }, if crate::style::current() == crate::style::Style::Pop { 0.88 } else { 0.55 })),
        teeth: mats.add(m(0xf7f4ea, 0.35)),
        tongue: mats.add(m(0xd9606a, 0.5)),
    });
}

/// How the blob is feeling, from what it is doing.
pub fn mood_of(stunned: bool, down: bool, drinking: bool, winding: bool) -> Mood {
    if stunned || down {
        Mood::Ouch
    } else if drinking {
        Mood::Sip
    } else if winding {
        Mood::Grit
    } else {
        Mood::Normal
    }
}

/// Keep action reactions ahead of happy emotes, without changing any game state.
pub fn blob_mood(d: &crate::game::Dummy) -> Mood {
    let mood = mood_of(d.body.stun > 0.0, d.body.is_down(), d.bot.drunk.is_drinking(), d.bot.winding);
    if mood == Mood::Normal && crate::style::current() == crate::style::Style::Pop
        && matches!(d.anim.emote, Some((bbq_core::pose::Emote::Laugh | bbq_core::pose::Emote::Dance, _))) {
        Mood::Cheer
    } else { mood }
}

/// Staggered short blinks and readable squints; eye shape never changes collision.
pub fn eye_open(mood: Mood, seconds: f32, character: usize) -> f32 {
    let cycle = (seconds + character as f32 * 0.73).rem_euclid(3.7 + (character % 3) as f32 * 0.41);
    let blink = if cycle < 0.18 && mood != Mood::Ouch { (cycle / 0.18 * std::f32::consts::PI).sin().powi(2) } else { 0.0 };
    let opening = match mood { Mood::Normal => 1.0, Mood::Grit => 0.78, Mood::Ouch => 1.12, Mood::Sip => 0.72, Mood::Cheer => 0.9 };
    opening * (1.0 - 0.9 * blink)
}

/// One little piece of a mouth: a squashed ball `size` big at `at` (mouth space: x right, y up,
/// z out of the face), in one of the kit's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blip {
    pub at: Vec3,
    pub size: Vec3,
    pub colour: Colour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Dark,
    Teeth,
    Tongue,
    /// The look's brow colour.
    Hair,
    /// The look's hair colour.
    HairTop,
    /// The look's hat colour, and the darker band or pompom on it.
    Hat,
    HatBand,
    /// A sunburnt nose.
    Nose,
}

/// The shapes of a mouth, for a head of radius 1 (scaled to the head when built). Kept apart
/// from the drawing so it can be tested.
pub fn mouth_shape(mouth: Mouth, mood: Mood) -> Vec<Blip> {
    let b = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, colour| Blip { at: Vec3::new(x, y, z), size: Vec3::new(sx, sy, sz), colour };
    if mouth == Mouth::None {
        return Vec::new();
    }
    // a curve of little dark beads, `lift` how far the ends turn up, `tilt` for lopsided
    let arc = |n: usize, half_w: f32, lift: f32, tilt: f32, thick: f32| -> Vec<Blip> {
        (0..n)
            .map(|k| {
                let u = k as f32 / (n - 1) as f32 * 2.0 - 1.0;
                b(u * half_w, lift * u * u + tilt * u, 0.0, thick * 1.25, thick, thick * 0.55, Colour::Dark)
            })
            .collect()
    };
    match mood {
        Mood::Ouch => vec![b(0.0, -0.01, 0.025, 0.15, 0.19, 0.08, Colour::Dark), b(0.0, -0.06, 0.05, 0.08, 0.05, 0.04, Colour::Tongue)],
        Mood::Sip => vec![b(0.0, 0.0, 0.02, 0.085, 0.085, 0.07, Colour::Dark)],
        Mood::Grit => vec![b(0.0, 0.0, 0.02, 0.32, 0.1, 0.07, Colour::Dark), b(0.0, 0.0, 0.045, 0.29, 0.065, 0.05, Colour::Teeth)],
        Mood::Cheer => mouth_shape(Mouth::Grin, Mood::Normal),
        Mood::Normal => match mouth {
            Mouth::None => Vec::new(),
            // a small, happy smile
            Mouth::Smile => arc(15, 0.24, 0.1, 0.0, 0.07),
            // a big open grin: a dark D with teeth along the top and a bit of tongue
            Mouth::Grin => vec![
                b(0.0, -0.03, 0.025, 0.4, 0.22, 0.08, Colour::Dark),
                b(0.0, 0.045, 0.05, 0.34, 0.07, 0.05, Colour::Teeth),
                b(0.0, -0.085, 0.05, 0.2, 0.07, 0.05, Colour::Tongue),
            ],
            // a lopsided smirk: flat on one side, curling up on the other
            Mouth::Smirk => {
                let mut v = arc(13, 0.2, 0.06, 0.07, 0.065);
                for p in &mut v {
                    p.at.x += 0.05;
                }
                v
            }
        },
    }
}

/// One eyebrow (the right one; the left is its mirror), for a head of radius 1: the pieces in
/// the brow's own space (x along it, towards the middle of the face; y up) and how it sits:
/// (lift above its resting place, tilt in radians: positive = the inner end lower, angry).
pub fn brow_shape(brows: Brows, mood: Mood) -> (Vec<Blip>, f32, f32) {
    let bead = |x: f32, y: f32, w: f32, h: f32| Blip { at: Vec3::new(x, y, 0.0), size: Vec3::new(w, h, h * 0.7), colour: Colour::Hair };
    let pieces: Vec<Blip> = match brows {
        Brows::None => return (Vec::new(), 0.0, 0.0),
        // thick and straight
        Brows::Flat => (0..7).map(|k| bead(-0.17 + k as f32 * 0.057, 0.0, 0.13, 0.1)).collect(),
        // thin and arched: the middle higher than the ends
        Brows::Arched => (0..8)
            .map(|k| {
                let u = k as f32 / 7.0 * 2.0 - 1.0;
                bead(u * 0.19, (1.0 - u * u) * 0.08, 0.09, 0.065)
            })
            .collect(),
        // big and bushy: fat, a bit uneven
        Brows::Bushy => (0..6)
            .map(|k| {
                let wob = [0.0, 0.02, -0.012, 0.024, -0.006, 0.016][k];
                bead(-0.18 + k as f32 * 0.072, wob, 0.17, 0.15)
            })
            .collect(),
    };
    let (lift, tilt) = match mood {
        Mood::Normal => (0.0, 0.0),
        // winding up: angry, inner ends pulled down
        Mood::Grit => (-0.02, 0.38),
        // hurt: worried, inner ends up
        Mood::Ouch => (0.04, -0.35),
        // sipping: eyebrows up, pleased
        Mood::Sip => (0.05, -0.1),
        // ready to go: eyebrows right up
        Mood::Cheer => (0.07, -0.15),
    };
    (pieces, lift, tilt)
}

/// The hair, for a head of radius 1 centred on the origin (x right, y up, z out of the face).
pub fn hair_shape(hair: Hair) -> Vec<Blip> {
    let b = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32| Blip { at: Vec3::new(x, y, z), size: Vec3::new(sx, sy, sz), colour: Colour::HairTop };
    match hair {
        Hair::None => Vec::new(),
        // a little tuft sticking up on top
        Hair::Tuft => vec![
            b(0.0, 1.02, 0.05, 0.4, 0.8, 0.4),
            b(-0.2, 0.96, 0.0, 0.32, 0.6, 0.32),
            b(0.19, 0.97, -0.1, 0.32, 0.64, 0.32),
            b(0.05, 1.28, 0.2, 0.22, 0.44, 0.22),
        ],
        // business at the front, party at the back: a short cap on top and a long flap behind
        Hair::Mullet => vec![
            b(0.0, 0.7, -0.3, 1.98, 0.95, 1.75),
            b(0.0, 0.1, -0.7, 1.7, 1.5, 0.9),
            b(0.0, -0.45, -0.78, 1.45, 1.0, 0.7),
            b(0.0, -0.85, -0.72, 1.1, 0.6, 0.5),
        ],
        // a round bowl cut with a straight fringe
        Hair::Bowl => vec![b(0.0, 0.58, -0.12, 2.14, 1.15, 2.1), b(0.0, 0.84, 0.55, 1.35, 0.3, 0.5)],
    }
}

/// The shapes of a hat, in head radii, round the head's middle (the hair is left out under a hat).
pub fn hat_shape(hat: Hat) -> Vec<Blip> {
    let b = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, colour| Blip { at: Vec3::new(x, y, z), size: Vec3::new(sx, sy, sz), colour };
    match hat {
        Hat::None => Vec::new(),
        // a baseball cap: a round crown and a flat peak out the front
        Hat::Cap => vec![
            b(0.0, 0.8, -0.1, 2.2, 1.05, 2.2, Colour::Hat),
            b(0.0, 0.8, 1.0, 1.5, 0.14, 1.1, Colour::Hat),
            b(0.0, 1.3, -0.05, 0.3, 0.2, 0.3, Colour::HatBand),
        ],
        // an Akubra: a wide flat brim all round, a tall crown and a dark band
        Hat::Akubra => vec![
            b(0.0, 0.86, 0.0, 3.5, 0.14, 3.5, Colour::Hat),
            b(0.0, 1.12, 0.0, 1.85, 0.95, 1.85, Colour::Hat),
            b(0.0, 0.96, 0.0, 1.95, 0.2, 1.95, Colour::HatBand),
        ],
        // a beanie: a snug woolly dome, a turned-up rim and a pompom
        Hat::Beanie => vec![
            b(0.0, 0.82, -0.12, 2.25, 1.15, 2.25, Colour::Hat),
            b(0.0, 0.4, -0.03, 2.32, 0.36, 2.32, Colour::HatBand),
            b(0.0, 1.45, -0.1, 0.5, 0.5, 0.5, Colour::HatBand),
        ],
    }
}

/// The nose colour: the skin with some sunburn in it.
pub fn nose_colour(body: u32) -> u32 {
    let skin = shade_of(TintPart::Head, body);
    let mix = |s: u32, sunburn: u32| (s as f32 * 0.55 + sunburn as f32 * 0.45).round() as u32;
    (mix((skin >> 16) & 0xff, 0xe8) << 16) | (mix((skin >> 8) & 0xff, 0x4a) << 8) | mix(skin & 0xff, 0x45)
}

/// Build or rebuild the mouth on every head whose look or mood has changed.
fn sync_faces(
    mut commands: Commands,
    kit: Option<ResMut<FaceKit>>,
    online: Option<Res<crate::online::Online>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    game: Res<Game>,
    settings: Res<Settings>,
    heads: Query<(Entity, &HeadNode, Option<&FaceShown>)>,
    kids: Query<&Children>,
    meshes_on: Query<&Mesh3d>,
    roots: Query<(Entity, &ChildOf), With<MouthRoot>>,
    meshes: Res<Assets<Mesh>>,
) {
    let Some(mut kit) = kit else { return };
    for (head, node, shown) in &heads {
        let (look, mood): (Appearance, Mood) = match node.owner {
            FaceOwner::Preview => (settings.look, Mood::Normal),
            FaceOwner::Lobby(id) => match online.as_deref().and_then(|o| crate::lobby::lobby_look(o, &settings, id)) {
                // ready: a big grin with teeth (the ready face), otherwise their own mouth
                Some(l) => (l.1, if l.3 { Mood::Cheer } else { Mood::Normal }),
                None => continue,
            },
            FaceOwner::Blob(i) => {
                let Some(d) = game.dummies.get(i) else { continue };
                (d.look, blob_mood(d))
            }
        };
        let mood = crate::visual_review::expression().unwrap_or(mood);
        let want = FaceShown {
            mouth: look.mouth,
            brows: look.brows,
            brow_colour: look.colour(Palette::Brow),
            hair: look.hair,
            hair_colour: look.colour(Palette::Hair),
            hat: look.hat,
            hat_colour: look.colour(Palette::Hat),
            nose: nose_colour(look.colour(Palette::Body)),
            mood,
        };
        if shown == Some(&want) {
            continue;
        }
        // the head's own middle and size, from its mesh. Some models keep the head's points
        // round the head's own origin, others keep them where they sit on the body, so work
        // out the middle from the points themselves (the box round them)
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for e in std::iter::once(head).chain(kids.iter_descendants(head)) {
            // only the head's own mesh, not a mouth we built earlier
            if roots.iter().any(|(r, _)| r == e) {
                continue;
            }
            let Ok(m) = meshes_on.get(e) else { continue };
            let Some(m) = meshes.get(&m.0) else { continue };
            if let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) {
                for v in p {
                    lo = lo.min(Vec3::from(*v));
                    hi = hi.max(Vec3::from(*v));
                }
                any = true;
            }
            break; // the first mesh found is the head itself
        }
        let r = any.then(|| (hi - lo).max_element() * 0.5);
        let centre = (lo + hi) * 0.5;
        let Some(r) = r else { continue }; // the mesh is not loaded yet: try next frame
        for (e, parent) in &roots {
            if parent.parent() == head {
                commands.entity(e).despawn();
            }
        }
        commands.entity(head).try_insert(want);
        let hair_mat = kit
            .hair
            .entry(want.brow_colour)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: crate::models::hex(want.brow_colour), perceptual_roughness: 0.8, ..default() }))
            .clone();
        let top_mat = kit
            .hair
            .entry(want.hair_colour)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: crate::models::hex(want.hair_colour), perceptual_roughness: 0.8, ..default() }))
            .clone();
        let hat_mat = kit
            .hair
            .entry(want.hat_colour)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: crate::models::hex(want.hat_colour), perceptual_roughness: 0.85, ..default() }))
            .clone();
        // the band and pompom: a darker shade of the hat
        let band = {
            let c = want.hat_colour;
            let d = |s: u32| (((c >> s) & 0xff) as f32 * 0.55) as u32;
            (d(16) << 16) | (d(8) << 8) | d(0)
        };
        let band_mat = kit
            .hair
            .entry(band)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: crate::models::hex(band), perceptual_roughness: 0.9, ..default() }))
            .clone();
        let nose_mat = kit
            .hair
            .entry(want.nose)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: crate::models::hex(want.nose), perceptual_roughness: 0.5, ..default() }))
            .clone();
        let pick = |c: Colour| match c {
            Colour::Dark => kit.dark.clone(),
            Colour::Teeth => kit.teeth.clone(),
            Colour::Tongue => kit.tongue.clone(),
            Colour::Hair => hair_mat.clone(),
            Colour::HairTop => top_mat.clone(),
            Colour::Hat => hat_mat.clone(),
            Colour::HatBand => band_mat.clone(),
            Colour::Nose => nose_mat.clone(),
        };
        // a point on the face: (x, y) across and up from the head's middle, in head radii; the
        // part sits on the surface facing out, turned `roll` about that facing
        let on_face = |x: f32, y: f32, roll: f32| -> Transform {
            let (x, y) = (x * r, y * r);
            let z = (r * r - x * x - y * y).max(0.0).sqrt();
            let normal = Vec3::new(x, y, z).normalize();
            Transform::from_translation(centre + normal * r * 0.985)
                .with_rotation(Quat::from_rotation_arc(Vec3::Z, normal) * Quat::from_rotation_z(roll))
        };
        let mut parts: Vec<(Transform, Vec<Blip>, bool)> = Vec::new();
        let sculpted = !kit.sculpted.is_empty();
        let mouth = if sculpted { vec![] } else { mouth_shape(look.mouth, mood) };
        if !mouth.is_empty() {
            parts.push((on_face(0.0, -0.45, 0.0), mouth, true));
        }
        // a sunburnt nose between the eyes and the mouth
        parts.push((on_face(0.0, -0.12, 0.0), vec![Blip { at: Vec3::ZERO, size: Vec3::new(0.125, 0.101, 0.054), colour: Colour::Nose }], false));
        let hat = hat_shape(look.hat);
        let hair = if hat.is_empty() { hair_shape(look.hair) } else { Vec::new() };
        if !hat.is_empty() {
            parts.push((Transform::from_translation(centre), hat, false));
        }
        if !hair.is_empty() {
            // hair is placed round the head's middle, not on the face
            parts.push((Transform::from_translation(centre), hair, false));
        }
        let (brow, lift, tilt) = brow_shape(look.brows, mood);
        if !sculpted && !brow.is_empty() {
            for side in [1.0f32, -1.0] {
                // above each eye; the right brow's x runs towards the middle, the left is mirrored
                let mut pieces = brow.clone();
                for p in &mut pieces {
                    p.at.x *= -side;
                }
                parts.push((on_face(side * 0.36, 0.55 + lift, side * tilt), pieces, false));
            }
        }
        if sculpted {
            let mut smooth = vec![(on_face(0.0, -0.43, 0.0), crate::face_meshes::mouth(look.mouth, mood), true)];
            if let Some(key) = crate::face_meshes::brow(look.brows) {
                for side in [1.0f32, -1.0] {
                    smooth.push((on_face(side * 0.36, 0.55 + lift, side * tilt), vec![(key, Colour::Hair)], false));
                }
            }
            for (tf, pieces, is_mouth) in smooth {
                if pieces.is_empty() { continue; }
                let tf = tf.with_scale(if is_mouth { Vec3::new(0.75, 0.68, 0.58) } else { Vec3::new(0.72, 0.57, 0.69) });
                let mut root = commands.spawn((tf, Visibility::default(), ChildOf(head), MouthRoot { owner: node.owner, mouth: is_mouth }));
                if let Some(l) = node.layer { root.insert(RenderLayers::layer(l)); }
                let root = root.id();
                for (key, colour) in pieces {
                    let mut e = commands.spawn((Mesh3d(kit.sculpted[key].clone()), MeshMaterial3d(pick(colour)), Transform::from_scale(Vec3::splat(r)), bevy::light::NotShadowCaster, ChildOf(root)));
                    if let Some(l) = node.layer { e.insert(RenderLayers::layer(l)); }
                }
            }
        }
        for (tf, blips, is_mouth) in parts {
            let mut root = commands.spawn((tf, Visibility::default(), ChildOf(head)));
            root.insert(MouthRoot { owner: node.owner, mouth: is_mouth });
            if let Some(l) = node.layer {
                root.insert(RenderLayers::layer(l));
            }
            let root = root.id();
            for p in blips {
                let mut e = commands.spawn((
                    Mesh3d(kit.ball.clone()),
                    MeshMaterial3d(pick(p.colour)),
                    Transform::from_translation(p.at * r).with_scale(p.size * r * 0.5),
                    bevy::light::NotShadowCaster,
                    ChildOf(root),
                ));
                if let Some(l) = node.layer {
                    e.insert(RenderLayers::layer(l));
                }
            }
        }
    }
}

/// Drunk blobs' mouths wobble about.
fn wobble_mouths(time: Res<Time>, game: Res<Game>, mut q: Query<(&MouthRoot, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (m, mut tf) in &mut q {
        if !m.mouth {
            continue;
        }
        let drunk = match m.owner {
            FaceOwner::Blob(i) => game.dummies.get(i).map_or(0.0, |d| d.drunk),
            FaceOwner::Preview | FaceOwner::Lobby(_) => 0.0,
        };
        let k = ((drunk - 40.0) / 60.0).clamp(0.0, 1.0);
        // keep the "facing out" part, add a roll about the mouth's own forward axis
        let base = tf.rotation;
        let roll = (t * 2.3 + m_seed(m)).sin() * 0.35 * k;
        let out = base * Vec3::Z;
        tf.rotation = Quat::from_rotation_arc(Vec3::Z, out) * Quat::from_rotation_z(roll);
    }
}

fn m_seed(m: &MouthRoot) -> f32 {
    match m.owner {
        FaceOwner::Blob(i) => i as f32 * 1.7,
        FaceOwner::Preview => 0.0,
        FaceOwner::Lobby(id) => id as f32 * 0.9,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbq_core::appearance::Choice;

    #[test]
    fn blinks_are_brief_staggered_and_reactions_readable() {
        assert!(eye_open(Mood::Normal, 0.09, 0) < 0.2);
        assert!(eye_open(Mood::Normal, 0.09, 1) > 0.9);
        assert!(eye_open(Mood::Normal, 0.3, 0) > 0.99);
        assert!(eye_open(Mood::Ouch, 0.09, 0) > 1.0);
        assert!(eye_open(Mood::Grit, 1.0, 0) < eye_open(Mood::Normal, 1.0, 0));
        for mood in [Mood::Normal, Mood::Grit, Mood::Ouch, Mood::Sip, Mood::Cheer] {
            for frame in 0..600 {
                let value = eye_open(mood, frame as f32 / 60.0, 2);
                assert!(value.is_finite() && (0.05..=1.15).contains(&value));
            }
        }
    }

    #[test]
    fn each_mouth_looks_different_and_none_is_nothing() {
        assert!(mouth_shape(Mouth::None, Mood::Normal).is_empty());
        assert!(mouth_shape(Mouth::None, Mood::Ouch).is_empty(), "no mouth means no mouth, even when hurt");
        let kinds: Vec<Vec<Blip>> = [Mouth::Smile, Mouth::Grin, Mouth::Smirk].iter().map(|m| mouth_shape(*m, Mood::Normal)).collect();
        assert!(kinds.iter().all(|k| !k.is_empty()));
        assert_ne!(kinds[0], kinds[1]);
        assert_ne!(kinds[0], kinds[2]);
        assert_ne!(kinds[1], kinds[2]);
        assert!(kinds[1].iter().any(|b| b.colour == Colour::Teeth), "the grin shows teeth");
    }

    #[test]
    fn the_smile_turns_up_and_the_smirk_is_lopsided() {
        let smile = mouth_shape(Mouth::Smile, Mood::Normal);
        let mid = smile[smile.len() / 2].at.y;
        assert!(smile[0].at.y > mid && smile.last().unwrap().at.y > mid, "ends higher than the middle");
        assert!((smile[0].at.y - smile.last().unwrap().at.y).abs() < 1e-5, "even");
        let smirk = mouth_shape(Mouth::Smirk, Mood::Normal);
        assert!(smirk.last().unwrap().at.y > smirk[0].at.y + 0.05, "one side curls up");
    }

    #[test]
    fn moods_change_the_mouth_for_everyone() {
        for m in Mouth::ALL.iter().copied().filter(|m| *m != Mouth::None) {
            assert_eq!(mouth_shape(m, Mood::Ouch), mouth_shape(Mouth::Smile, Mood::Ouch));
            assert_ne!(mouth_shape(m, Mood::Ouch), mouth_shape(m, Mood::Normal));
            assert!(mouth_shape(m, Mood::Grit).iter().any(|b| b.colour == Colour::Teeth), "gritted teeth");
        }
        assert_eq!(mood_of(true, false, true, true), Mood::Ouch, "hurt beats everything");
        assert_eq!(mood_of(false, false, true, true), Mood::Sip);
        assert_eq!(mood_of(false, false, false, true), Mood::Grit);
        assert_eq!(mood_of(false, false, false, false), Mood::Normal);
    }

    #[test]
    fn each_brow_is_different_and_moods_tilt_them() {
        assert!(brow_shape(Brows::None, Mood::Grit).0.is_empty());
        let kinds: Vec<Vec<Blip>> = [Brows::Flat, Brows::Arched, Brows::Bushy].iter().map(|b| brow_shape(*b, Mood::Normal).0).collect();
        assert!(kinds.iter().all(|k| !k.is_empty() && k.iter().all(|b| b.colour == Colour::Hair)));
        assert_ne!(kinds[0], kinds[1]);
        assert_ne!(kinds[1], kinds[2]);
        let arched = &kinds[1];
        assert!(arched[arched.len() / 2].at.y > arched[0].at.y, "arched is higher in the middle");
        let bushy_h = kinds[2][0].size.y;
        assert!(bushy_h > kinds[0][0].size.y && bushy_h > kinds[1][0].size.y, "bushy is the fattest");
        assert!(brow_shape(Brows::Flat, Mood::Grit).2 > 0.2, "angry when winding up");
        assert!(brow_shape(Brows::Flat, Mood::Ouch).2 < -0.2, "worried when hurt");
        assert_eq!(brow_shape(Brows::Flat, Mood::Normal).2, 0.0);
    }

    #[test]
    fn each_hair_style_is_different_and_leaves_the_eyes_and_mouth_clear() {
        assert!(hair_shape(Hair::None).is_empty());
        let kinds: Vec<Vec<Blip>> = [Hair::Tuft, Hair::Mullet, Hair::Bowl].iter().map(|h| hair_shape(*h)).collect();
        assert!(kinds.iter().all(|k| !k.is_empty()));
        assert_ne!(kinds[0], kinds[1]);
        assert_ne!(kinds[1], kinds[2]);
        // the eyes sit at about (±0.37, 0.2, 0.85) and the mouth at (0, -0.45, 0.89): no hair there
        for h in &kinds {
            for p in h {
                for spot in [Vec3::new(0.37, 0.2, 0.9), Vec3::new(-0.37, 0.2, 0.9), Vec3::new(0.0, -0.45, 0.9)] {
                    let d = (spot - p.at) / (p.size * 0.5);
                    assert!(d.length() > 1.0, "{p:?} covers {spot}");
                }
            }
        }
        assert!(kinds[1].iter().any(|p| p.at.z < -0.5 && p.at.y < 0.1), "the mullet hangs down the back");
    }

    #[test]
    fn each_hat_is_different_and_leaves_the_eyes_brows_and_mouth_clear() {
        assert!(hat_shape(Hat::None).is_empty());
        let kinds: Vec<Vec<Blip>> = [Hat::Cap, Hat::Akubra, Hat::Beanie].iter().map(|h| hat_shape(*h)).collect();
        assert!(kinds.iter().all(|k| !k.is_empty()));
        assert!(kinds[0] != kinds[1] && kinds[1] != kinds[2] && kinds[0] != kinds[2]);
        for h in &kinds {
            for p in h {
                for spot in [Vec3::new(0.37, 0.2, 0.9), Vec3::new(-0.37, 0.2, 0.9), Vec3::new(0.36, 0.55, 0.9), Vec3::new(-0.36, 0.55, 0.9), Vec3::new(0.0, -0.45, 0.9)] {
                    let d = (spot - p.at) / (p.size * 0.5);
                    assert!(d.length() > 1.0, "{p:?} covers {spot}");
                }
            }
        }
        // the Akubra's brim is the widest, the cap has a peak out the front
        assert!(kinds[1].iter().any(|p| p.size.x > 3.0));
        assert!(kinds[0].iter().any(|p| p.at.z > 0.8));
    }

    #[test]
    fn the_nose_is_redder_than_the_skin() {
        for body in bbq_core::appearance::BODY_COLOURS {
            let skin = shade_of(TintPart::Head, body);
            let nose = nose_colour(body);
            // more red against its blue, whatever the skin colour
            let redness = |c: u32| ((c >> 16) & 0xff) as i32 - (c & 0xff) as i32;
            assert!(redness(nose) > redness(skin), "{body:x}: {nose:x} vs {skin:x}");
        }
    }

    #[test]
    fn mouths_fit_on_the_face() {
        for m in Mouth::ALL {
            for mood in [Mood::Normal, Mood::Ouch, Mood::Sip, Mood::Grit, Mood::Cheer] {
                for b in mouth_shape(*m, mood) {
                    assert!(b.at.x.abs() + b.size.x * 0.5 < 0.45, "{m:?} {mood:?} too wide");
                    assert!(b.at.y.abs() + b.size.y * 0.5 < 0.25, "{m:?} {mood:?} too tall");
                }
            }
        }
    }
}

#[derive(Component)]
struct HeadForm { owner: FaceOwner, centre: Vec3, pitch: f32 }

// A parent around the existing head and sibling eyes keeps every expression and eye animation
// in its original coordinate system. No meshes, face features or hit volumes are added.
fn rig_head_forms(
    mut commands: Commands,
    heads: Query<(Entity,&HeadNode,&ChildOf,&Transform),Added<HeadNode>>,
    children: Query<&Children>, names: Query<&Name>,
) {
    for (head,node,parent,tf) in &heads {
        let root=commands.spawn((Transform::default(),Visibility::default(),HeadForm{owner:node.owner,centre:tf.translation,pitch:0.0},ChildOf(parent.parent()))).id();
        commands.entity(root).add_child(head);
        if let Ok(kids)=children.get(parent.parent()) {
            for e in kids.iter() {
                if names.get(e).is_ok_and(|n|n.starts_with("Eye")||n.starts_with("Pupil")) {
                    commands.entity(root).add_child(e);
                }
            }
        }
    }
}
fn shape_heads(
    game:Res<Game>, settings:Res<Settings>, online:Option<Res<crate::online::Online>>,
    time: Res<Time>,
    mut heads:Query<(&mut HeadForm,&mut Transform)>,
) {
    for (mut form,mut tf) in &mut heads {
        let look=match form.owner {
            FaceOwner::Preview=>Some(settings.look),
            FaceOwner::Blob(i)=>game.dummies.get(i).map(|d|d.look),
            FaceOwner::Lobby(id)=>online.as_deref().and_then(|o|crate::lobby::lobby_look(o,&settings,id)).map(|l|l.1),
        };
        let Some(look)=look else {continue};
        let y=look.face_scale();let x=y.sqrt().recip();
        let d = if let FaceOwner::Blob(i)=form.owner {game.dummies.get(i)} else {None};
        let target=d.filter(|d| !d.body.is_down() && !d.fallen && d.seat.is_none())
            .map_or(0.0,|d| d.look_pitch);
        if !d.is_some_and(|d|d.anim.feel.frozen()) {
            form.pitch=gaze_step(form.pitch,target,time.delta_secs());
        }
        *tf=head_form_transform(form.centre,Vec3::new(x,y,x),form.pitch);
    }
}

/// The meshes share paint between every instance of the same shape and clothing.
#[derive(Component)]
struct FinishPaint {
    source: Handle<Mesh>,
    paint: Paint,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Paint {
    Skin,
    Canvas,
    EggSinglet,
    GumdropSinglet,
}

fn gradient_skin(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(Entity, &LookTint, &Mesh3d, Option<&FinishPaint>)>,
    game: Res<Game>,
    settings: Res<Settings>,
    cast: Res<crate::characters::Cast>,
    online: Option<Res<crate::online::Online>>,
    mut cache: Local<std::collections::HashMap<(AssetId<Mesh>, Paint), Handle<Mesh>>>,
) {
    if bbq_core::finish::DETAIL_LEVEL == 0 { return; }
    for (entity, tint, handle, previous) in &q {
        let character = owner_character(tint.owner, &settings, &cast, online.as_deref());
        let tailored = tint.part == TintPart::Singlet && match tint.owner {
            FaceOwner::Preview => settings.look.tailored_outfit().is_some(),
            FaceOwner::Blob(i) => game.dummies.get(i).is_some_and(|d| d.look.tailored_outfit().is_some()),
            FaceOwner::Lobby(id) => online.as_deref()
                .and_then(|o| crate::lobby::lobby_look(o, &settings, id))
                .is_some_and(|l| l.1.tailored_outfit().is_some()),
        };
        let paint = match (tint.part, character) {
            (TintPart::Singlet, _) if tailored || previous.is_some() && !matches!(character, Some(Character::Egg | Character::Gumdrop)) => Paint::Canvas,
            (TintPart::Singlet, Some(Character::Egg)) => Paint::EggSinglet,
            (TintPart::Singlet, Some(Character::Gumdrop)) => Paint::GumdropSinglet,
            (TintPart::Body | TintPart::Head, _) => Paint::Skin,
            _ => continue,
        };
        if previous.is_some_and(|p| p.paint == paint) { continue; }
        let source = previous.map_or_else(|| handle.0.clone(), |p| p.source.clone());
        let key = (source.id(), paint);
        if let Some(mesh) = cache.get(&key) {
            commands.entity(entity).insert((Mesh3d(mesh.clone()), FinishPaint { source, paint }));
            continue;
        }
        let Some(mut mesh) = meshes.get(&source).cloned() else { continue; };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue; };
        let (lo, hi) = positions.iter().copied().map(Vec3::from_array).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let span = (hi - lo).max(Vec3::splat(0.001));
        let colors: Vec<[f32; 4]> = positions.iter().map(|&point| {
            paint_colour(paint, (Vec3::from_array(point) - lo) / span)
        }).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        let mesh = meshes.add(mesh);
        cache.insert(key, mesh.clone());
        commands.entity(entity).insert((Mesh3d(mesh), FinishPaint { source, paint }));
    }
}

fn paint_colour(paint: Paint, uvw: Vec3) -> [f32; 4] {
    // Broad bands keep the singlets identifiable across the yard. The player dye and
    // dirt texture still multiply over this paint, and the pattern follows the belly morph.
    let band = |lo: f32, hi: f32, y: f32| {
        ((y - lo) * 30.0).clamp(0.0, 1.0) * ((hi - y) * 30.0).clamp(0.0, 1.0)
    };
    let ivory = Vec3::new(1.0, 0.91, 0.75);
    let rgb = match paint {
        Paint::EggSinglet => {
            let ochre = Vec3::new(0.89, 0.35, 0.07);
            let blue = Vec3::new(0.045, 0.16, 0.22);
            ochre.lerp(ivory, band(0.40, 0.69, uvw.y))
                .lerp(blue, band(0.24, 0.44, uvw.y))
        }
        Paint::GumdropSinglet => {
            let teal = Vec3::new(0.045, 0.44, 0.40);
            let gold = Vec3::new(0.93, 0.48, 0.10);
            teal.lerp(ivory, band(0.34, 0.62, uvw.y))
                .lerp(gold, band(0.15, 0.33, uvw.y))
        }
        Paint::Canvas => Vec3::ONE,
        Paint::Skin => Vec3::splat(1.0 - 0.055 * (1.0 - uvw.y)),
    };
    [rgb.x, rgb.y, rgb.z, 1.0]
}


fn gaze_step(current: f32, target: f32, dt: f32) -> f32 {
    let target=if target.is_finite(){target.clamp(-GAZE_DOWN,GAZE_UP)}else{0.0};
    current+(target-current)*(1.0-(-GAZE_RESPONSE*dt.clamp(0.0,0.1)).exp())
}
fn head_form_transform(centre: Vec3, scale: Vec3, pitch: f32) -> Transform {
    let rotation=Quat::from_rotation_x(-pitch);
    let neck=centre-Vec3::Y*GAZE_NECK_DROP;
    // Face-length scaling stays centred on the head; the completed shape pivots at the neck.
    Transform { scale,rotation,translation:neck+rotation*(centre*(Vec3::ONE-scale)-neck) }
}

#[cfg(test)]
mod gaze_tests {
    use super::*;
    #[test]
    fn bounded_gaze_smoothly_reverses_and_resets() {
        let mut angle=0.0;
        for _ in 0..60 {angle=gaze_step(angle,1.45,1.0/60.0);}
        assert!((angle-GAZE_UP).abs()<0.001);
        let next=gaze_step(angle,-1.45,1.0/60.0);
        assert!(next<angle && next>-GAZE_DOWN);
        for _ in 0..60 {angle=gaze_step(angle,-1.45,1.0/60.0);}
        assert!((angle+GAZE_DOWN).abs()<0.001);
        for _ in 0..60 {angle=gaze_step(angle,0.0,1.0/60.0);}
        assert!(angle.abs()<0.001);
    }
    #[test]
    fn face_length_stays_centred_and_neck_stays_planted_in_every_pose() {
        let centre=Vec3::new(0.0,1.5,0.0);
        let neck=centre-Vec3::Y*GAZE_NECK_DROP;
        for y in [0.75_f32,1.0,1.6] {
            let scale=Vec3::new(y.sqrt().recip(),y,y.sqrt().recip());
            let neutral=head_form_transform(centre,scale,0.0);
            assert!(neutral.transform_point(centre).distance(centre)<0.0001);
            let unscaled_neck=(neck-neutral.translation)/scale;
            for pitch in [-GAZE_DOWN,0.0,GAZE_UP] {
                let tf=head_form_transform(centre,scale,pitch);
                assert!(tf.transform_point(unscaled_neck).distance(neck)<0.0001);
                let forward=tf.rotation*Vec3::Z;
                assert_eq!(forward.y.signum(),pitch.signum());
            }
        }
    }
}
