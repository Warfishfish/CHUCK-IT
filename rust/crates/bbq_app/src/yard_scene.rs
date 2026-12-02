//! Draws the yard from the shape lists in `bbq_core::looks_yard`, which are copied from the
//! browser game. The rules' own view of the yard (`YardRes`, from `bbq_core::yard`) is separate:
//! this file only draws.

use bbq_core::looks::{Part, Tex};
use bbq_core::looks_yard::{self, HOIST_AT};
use bbq_core::yard::{
    Feature, Features, GARDEN_WALL_X, GARDEN_WALL_Z, POOLSIDE_SHOWER_X, POOLSIDE_SHOWER_Z, TANK_X,
    TANK_Z, Yard,
};
use bevy::prelude::*;

use crate::game::Game;
use crate::models::ModelCache;

/// The rules' view of the yard. Rebuilt whenever a feature is switched.
#[derive(Resource)]
pub struct YardRes(pub Yard);

/// Marks anything that belongs to a switchable feature.
#[derive(Component)]
pub struct FeatureTag(pub Feature);

/// Shown only in Cheeky mode (`true`: the bar's grog, empty stubbies on the lawn) or only in
/// family mode (`false`: the soft-drinks stand). Marcus, 11 Oct 2026: no alcohol in family mode.
#[derive(Component)]
pub struct CheekyOnly(pub bool);

/// Where the trees and clouds go. Any number gives a believable yard.
#[derive(Component)]
struct NormalYard;
#[derive(Component)]
struct WheelbarrowModel;
#[derive(Component)]
enum WheelbarrowPaint {
    Tray,
    Rim,
    Liner,
}

const WHEELBARROW_PALETTE: [[u32; 3]; bbq_core::yard::WHEELBARROW_PAINT_COUNT as usize] = [
    [0x3786c6, 0x80c5e5, 0x3575a7],
    [0xc6573b, 0xef9772, 0xaa4d38],
    [0x739444, 0xb0c779, 0x607d3b],
    [0xe7ab32, 0xffd27b, 0xb78630],
    [0x9467b9, 0xc6a2df, 0x78519c],
];
#[derive(Component)]
struct RefillToss(usize);
#[derive(Component)]
struct RefillArm;
#[derive(Component)]
struct SharedSupplies;
#[derive(Component)]
struct BackyardCover;
#[derive(Component)]
struct RaceMap;
#[derive(Component)]
struct YardFencePart;
#[derive(Component)]
struct YardLawnPart;

const LOOK_SEED: u64 = 0xBB0;

/// Fixed clothesline frame; shared geometry keeps multiplayer clearance exact.
#[derive(Component)]
struct HoistHead;
#[derive(Component)]
struct BreezyHangers;
#[derive(Component)]
struct Pinwheel;
#[derive(Component)]
struct SprinklerRotor;
#[derive(Component)]
struct SprinklerDrop(usize);

pub(crate) const SPRINKLER_ORIGIN: Vec3 = Vec3::new(25.5, 0.53, -7.7);
pub(crate) const SPRINKLER_PERIOD: f32 = 5.4;

pub(crate) fn sprinkler_emitting(time: f32) -> bool {
    time >= 0.0 && time.rem_euclid(SPRINKLER_PERIOD) < 1.7
}
#[derive(Component)]
struct UmbrellaShade;
/// A cloud drifting along +x at 1.2 m/s, wrapping round at 110.
#[derive(Component)]
pub(crate) struct Cloud;
/// The water, whose picture slides along, and the shimmer on the pool floor.
#[derive(Component)]
struct PoolWater;
#[derive(Component)]
struct PoolShimmer;
/// The chest as a whole, its lid, and one of its toys.
#[derive(Component)]
struct ChestRoot;
#[derive(Component)]
struct ChestLid;
/// A magpie's turning head: it watches you.
#[derive(Component)]
struct MagpieHead {
    /// Which way the body faces (turn about y).
    body_yaw: f32,
    seed: f32,
    yaw: f32,
    pitch: f32,
}
#[derive(Component)]
struct MagpieBody(f32);
#[derive(Component)]
struct MagpieWing {
    bird: usize,
    side: f32,
    base: Transform,
}
#[derive(Clone, Copy)]
enum GardenVisitorState {
    Perched,
    FlyingOut(f32),
    AtFence(f32),
    FlyingHome(f32),
}
#[derive(Component)]
struct GardenVisitor {
    index: usize,
    perch: Vec3,
    escape: Vec3,
    state: GardenVisitorState,
}
#[derive(Component)]
struct GardenVisitorWing {
    bird: usize,
    side: f32,
    base: Transform,
}

#[derive(Resource)]
struct GardenBirdAudio {
    takeoff: Handle<AudioSource>,
    call: Handle<AudioSource>,
}
/// One of the yard's other eskies and its lid.
#[derive(Component)]
struct DecorLid(usize);
#[derive(Component)]
struct ChestToy(usize);

/// How far the clothesline, water and shimmer have moved.
#[derive(Resource, Default)]
struct Drift {
    water: Vec2,
    shimmer_y: f32,
}

/// The two sets of palings used by the resting bird. The feet sit forward of the
/// model origin, so place the toes over the narrow fence top at either landing.
#[derive(Resource)]
struct MagpiePerch {
    ends: [Vec3; 2],
    startled_at: Option<f32>,
    throw_was_near: bool,
}

impl MagpiePerch {
    fn from_fence(parts: &[Part]) -> Self {
        let (x, z, _) = looks_yard::MAGPIE_SPOTS[0];
        let ends = [-0.36, 0.36].map(|offset| {
            let x = x + offset;
            let contact = parts
                .iter()
                .filter(|part| (part.pos.z - z).abs() < 0.01)
                .find_map(|part| {
                    let top = crate::shapes::paling_perch(&part.shape, x - part.pos.x)?;
                    Some(crate::models::transform_of(part).transform_point(top))
                })
                .unwrap_or(Vec3::new(x, looks_yard::FENCE_H, z));
            contact + Vec3::Z * (0.045 * 1.35)
        });
        Self {
            ends,
            startled_at: None,
            throw_was_near: false,
        }
    }

    fn hop(&self, time: f32) -> Vec3 {
        // Feet stay planted between hops. Alternate direction at each landing.
        const PERIOD: f32 = 3.2;
        const FLIGHT: f32 = 0.38;
        let from = (time / PERIOD) as usize % 2;
        let progress = ((time % PERIOD - (PERIOD - FLIGHT)) / FLIGHT).clamp(0.0, 1.0);
        self.ends[from].lerp(self.ends[1 - from], progress)
            + Vec3::Y * (0.24 * 4.0 * progress * (1.0 - progress))
    }
}

pub struct YardScenePlugin;

impl Plugin for YardScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<crate::grass::BackyardGrassMaterial>::default())
            .insert_resource(YardRes(Yard::default()))
            .init_resource::<Drift>()
            .add_systems(Startup, (build_yard, load_garden_bird_audio))
            .add_systems(
                Update,
                crate::grass::sync,
            )
            .add_systems(
                PostUpdate,
                crate::lighting::follow_sky.before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                Update,
                (
                    toggle_features,
                    animate_yard,
                    sync_chest,
                    sync_decor_eskies,
                    sync_smoko_map,
                    sync_race_map,
                    sync_race_return_marker,
                    sync_backyard_cover,
                    sync_wheelbarrow.after(crate::visual_review::poolside_fixture),
                    paint_wheelbarrow,
                    animate_magpies,
                    animate_garden_visitors,
                ),
            );
    }
}

fn find(parts: &[Part], tex: Tex) -> Option<usize> {
    parts.iter().position(|p| p.surface.tex == Some(tex))
}

fn build_yard(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<ModelCache>,
    mode: Res<crate::lighting::LookMode>,
) {
    let yard_root = commands
        .spawn((Transform::default(), Visibility::default(), NormalYard))
        .id();
    let supply_root = commands
        .spawn((Transform::default(), Visibility::default(), SharedSupplies))
        .id();
    let mut look = looks_yard::yard_styled(LOOK_SEED, *mode == crate::lighting::LookMode::Polished);
    let poolside = crate::poolside_style::active(*mode, bbq_core::GameMode::FreeForAll);
    if poolside {
        for part in &mut look.world {
            // The four cream coping blocks have a shallow round-over inside their old bounds.
            if part.surface.color == 0xe4e9e5 && (part.pos.y - 0.07).abs() < 0.001 {
                part.surface.color = 0xece1c8;
                part.bevel = 0.035;
            }
        }
    }
    if *mode == crate::lighting::LookMode::Polished
        && crate::style::current() == crate::style::Style::Pop
    {
        for dusk in [false, true] {
            crate::lighting::spawn_afternoon_sky(&mut commands, &mut meshes, &mut mats, dusk);
        }
    }

    let cover = cache.spawn_parts(
        &mut commands,
        &looks_yard::backyard_cover(),
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    commands.entity(cover).insert(BackyardCover);
    commands.entity(yard_root).add_child(cover);

    if crate::backyard_finish::enabled() {
        let trim = cache.spawn_parts(
            &mut commands,
            &crate::backyard_finish::house_trim(),
            &mut meshes,
            &mut mats,
            Transform::default(),
        );
        commands.entity(yard_root).add_child(trim);
    }
    // everything that is always there (lawn, fence, house, trees, pool, props)
    let (world_root, kids) = cache.spawn_parts_with_children(
        &mut commands,
        &look.world,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    for (part, entity) in look.world.iter().zip(kids.iter().copied()) {
        if part.surface.tex == Some(Tex::Paling) {
            commands.entity(entity).insert(YardFencePart);
        }
    }
    if let Some(i) = find(&look.world, Tex::Lawn) {
        commands.entity(kids[i]).insert(YardLawnPart);
    }
    commands.entity(yard_root).add_child(world_root);
    // These Blender-authored props are static visuals. The shower riser and split wall
    // colliders live in bbq_core::yard so their gameplay clearance matches these meshes.
    for (path, transform) in [
        (
            "models/backyard_overflow.glb",
            Transform::from_xyz(TANK_X + 1.58, 0.0, TANK_Z + 0.23),
        ),
        (
            "models/poolside_shower.glb",
            Transform::from_xyz(POOLSIDE_SHOWER_X, 0.0, POOLSIDE_SHOWER_Z),
        ),
        (
            "models/side_gate.glb",
            Transform::from_xyz(GARDEN_WALL_X, 0.0, GARDEN_WALL_Z),
        ),
        // Fixed story props use the yard axes. Their body footprints are in bbq_core::yard.
        ("models/backyard_finish_props.glb", Transform::default()),
        // A Blender-authored open carport restoration and the garages beyond the yard.
        // The +16 m offset keeps the carport in the rear lane and clears the established gum
        // canopy so the restoration details remain visible from the play area.
        (
            "models/backyard_neighbourhood_vignette.glb",
            Transform::from_xyz(16.0, 0.0, 0.0),
        ),
        // The taller, Blender-authored ribbon gum replaces the simplified boundary shade tree.
        ("models/gum_tree_hero.glb", Transform::from_xyz(12.0, 0.0, 33.0)),
    ] {
        let prop = commands
            .spawn((
                WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
                transform,
            ))
            .id();
        commands.entity(yard_root).add_child(prop);
    }
    let cart = commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/wheelbarrow.glb"))),
        Transform::default(), Visibility::default(), WheelbarrowModel, ChildOf(yard_root),
    )).observe(|ready: On<bevy::world_serialization::WorldInstanceReady>,
                children: Query<&Children>,
                names: Query<&bevy::gltf::GltfMaterialName>,
                mut commands: Commands| {
        for entity in children.iter_descendants(ready.entity) {
            let Ok(name) = names.get(entity) else { continue };
            let section = match name.0.as_str() {
                "Wheelbarrow Tray" => WheelbarrowPaint::Tray,
                "Wheelbarrow Rim" => WheelbarrowPaint::Rim,
                "Wheelbarrow Liner" => WheelbarrowPaint::Liner,
                _ => continue,
            };
            commands.entity(entity).insert(section);
        }
    }).id();
    let (sx,sz) = bbq_core::yard::BALLOON_STATION;
    if poolside {
        let mesh = meshes.add(crate::arena_depth::contact_mesh());
        let shadow = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(0.055, 0.075, 0.045, 0.29),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        });
        for (parent, at, scale) in [
            (cart, Vec3::new(0., 0.017, -0.05), Vec3::new(0.94, 1., 1.42)),
            (yard_root, Vec3::new(sx - 0.18, 0.017, sz), Vec3::new(1.12, 1., 0.66)),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()), MeshMaterial3d(shadow.clone()),
                Transform::from_translation(at).with_scale(scale),
                bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver, ChildOf(parent),
            ));
        }
        // Broad poolside bounce, with no additional shadow map.
        commands.spawn((
            PointLight {
                color: Color::srgb(0.79, 0.90, 1.0),
                intensity: 19_000.,
                range: 11.0,
                radius: 2.4,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(-10.8, 3.9, 11.3),
            ChildOf(yard_root),
        ));
    }
    let station = cache.spawn_parts(&mut commands,&crate::wheelbarrow::station_parts(),
        &mut meshes,&mut mats,Transform::from_xyz(sx,0.,sz));
    commands.entity(yard_root).add_child(station);
    let hand = Part::new(bbq_core::looks::Shape::Sphere { r: 0.12, ws: 12, hs: 8 },
        bbq_core::looks::Surface::matt(0xd49964)).stretch(1.4,0.84,1.);
    let arm = cache.spawn_parts(&mut commands,&[hand],&mut meshes,&mut mats,
        Transform::from_xyz(0.0,0.88,0.14));
    commands.entity(arm).insert((RefillArm,ChildOf(station)));
    for i in 0..5 {
        let model = cache.spawn(&mut commands,crate::models::ModelKey::item(
            bbq_core::items::ItemKind::WaterBalloon,None,i as u32),
            &mut meshes,&mut mats,Transform::from_scale(Vec3::splat(0.56)));
        commands.entity(model).insert((RefillToss(i),Visibility::Hidden,ChildOf(yard_root)));
    }

    if *mode == crate::lighting::LookMode::Polished {
        let wind = looks_yard::backyard_wind_parts();
        for (parts, transform, marker) in [
            (
                &wind.umbrella_shade,
                Transform::from_xyz(-20.0, 0.0, 18.2),
                0u8,
            ),
            (
                &wind.pinwheel_blades,
                Transform::from_xyz(-11.0, 2.02, 20.0),
                1,
            ),
            (
                &wind.clothesline_hangers,
                Transform::from_xyz(HOIST_AT.x, HOIST_AT.y, HOIST_AT.z),
                2,
            ),
            (
                &wind.sprinkler_rotor,
                Transform::from_translation(SPRINKLER_ORIGIN),
                3,
            ),
            (
                &wind.sprinkler_trail,
                Transform::from_translation(SPRINKLER_ORIGIN),
                4,
            ),
        ] {
            let (prop, children) = cache.spawn_parts_with_children(
                &mut commands, parts, &mut meshes, &mut mats, transform,
            );
            match marker {
                0 => {
                    commands.entity(prop).insert(UmbrellaShade);
                }
                1 => {
                    commands.entity(prop).insert(Pinwheel);
                }
                2 => {
                    commands.entity(prop).insert(BreezyHangers);
                }
                3 => {
                    commands.entity(prop).insert(SprinklerRotor);
                }
                _ => {
                    for (index, drop) in children.into_iter().enumerate() {
                        commands.entity(drop).insert((SprinklerDrop(index), Visibility::Hidden));
                    }
                }
            }
            commands.entity(yard_root).add_child(prop);
        }
    }
    if let Some(i) = find(&look.world, Tex::PoolWater) {
        commands.entity(kids[i]).insert(PoolWater);
    }
    if let Some(i) = find(&look.world, Tex::Caustics) {
        commands.entity(kids[i]).insert(PoolShimmer);
    }

    // the switchable parts
    for (parts, feature) in [(&look.bar, Feature::Bar), (&look.bbq, Feature::Bbq)] {
        let e = cache.spawn_parts(
            &mut commands,
            parts,
            &mut meshes,
            &mut mats,
            Transform::default(),
        );
        commands.entity(e).insert(FeatureTag(feature));
        commands.entity(supply_root).add_child(e);
    }
    // what is on the bar depends on the mode: grog in Cheeky mode, soft drinks in family mode
    for (parts, cheeky) in [(&look.bar_grog, true), (&look.bar_soft, false)] {
        let e = cache.spawn_parts(
            &mut commands,
            parts,
            &mut meshes,
            &mut mats,
            Transform::default(),
        );
        commands.entity(e).insert((
            FeatureTag(Feature::Bar),
            CheekyOnly(cheeky),
            Visibility::Hidden,
        ));
        commands.entity(supply_root).add_child(e);
    }
    let e = cache.spawn_parts(
        &mut commands,
        &look.litter,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    commands
        .entity(e)
        .insert((CheekyOnly(true), Visibility::Hidden));
    commands.entity(yard_root).add_child(e);

    // The former Smoko area is open lawn. Shared prop builders remain in looks_yard.

    // the clothesline head
    let e = cache.spawn_parts(
        &mut commands,
        &look.hoist_head,
        &mut meshes,
        &mut mats,
        Transform::from_xyz(HOIST_AT.x, HOIST_AT.y, HOIST_AT.z),
    );
    commands.entity(e).insert(HoistHead);
    commands.entity(yard_root).add_child(e);
    if *mode == crate::lighting::LookMode::Polished {
        // Frame transform shares the authoritative clearance geometry.
        let top = looks_yard::hoist_lean().1;
        commands
            .entity(e)
            .insert(Transform::from_xyz(top.x, top.y, top.z));
    }

    // One continuous Blender mesh per cloud; no detached underside discs/puffs.
    for (index, (at, _)) in look.clouds.iter().enumerate() {
        commands.spawn((
            WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(
                format!("models/cloud_soft_{}.glb", index % 3),
            ))),
            Transform::from_xyz(at.x, at.y, at.z)
                .with_scale(Vec3::splat(0.85 + (index % 4) as f32 * 0.12))
                .with_rotation(Quat::from_rotation_y(index as f32 * 1.7)),
            Visibility::Inherited,
            Cloud,
        )).observe(|ready: On<bevy::world_serialization::WorldInstanceReady>,
                      children: Query<&Children>, mut commands: Commands| {
            for entity in children.iter_descendants(ready.entity) {
                commands.entity(entity).insert((
                    bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver,
                ));
            }
        });
    }

    // the chest: a box, a lid on a hinge, and up to three toys inside
    let root = commands
        .spawn((Transform::default(), Visibility::Hidden, ChestRoot))
        .id();
    let base = cache.spawn_parts(
        &mut commands,
        &look.chest_base,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    let lid = cache.spawn_parts(
        &mut commands,
        &look.chest_lid,
        &mut meshes,
        &mut mats,
        Transform::from_xyz(look.chest_pivot.x, look.chest_pivot.y, look.chest_pivot.z),
    );
    commands.entity(lid).insert(ChestLid);
    commands.entity(supply_root).add_child(root);
    commands.entity(root).add_children(&[base, lid]);
    for k in 0..bbq_core::chest::MAX_STOCK as usize {
        let (at, rot, scale) = looks_yard::chest_toy_place(k);
        let toy = cache.spawn(
            &mut commands,
            crate::models::ModelKey::item(
                bbq_core::items::ItemKind::Dildo,
                Some(looks_yard::chest_toy_variant(k)),
                0,
            ),
            &mut meshes,
            &mut mats,
            Transform {
                translation: Vec3::new(at.x, at.y, at.z),
                rotation: Quat::from_xyzw(rot.x, rot.y, rot.z, rot.w),
                scale: Vec3::splat(scale),
            },
        );
        commands.entity(toy).insert((
            ChestToy(k),
            crate::items_view::Wobble::with_seed(k as f32),
            crate::items_view::FlopDrive::in_chest(),
        ));
        commands.entity(root).add_child(toy);
    }

    commands.insert_resource(MagpiePerch::from_fence(&look.world));

    // magpies on the fence, watching you
    for i in 0..look.magpies.len().max(bbq_core::magpie::MAX_FLOCK + 1) {
        let (at, yaw) = look
            .magpies
            .get(i)
            .copied()
            .unwrap_or((bbq_core::magpie::PERCH, 0.0));
        let m = looks_yard::magpie();
        let root = commands
            .spawn((
                Transform::from_xyz(at.x, at.y, at.z)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(1.35)),
                Visibility::default(),
                MagpieBody(i as f32),
            ))
            .id();
        let (body, parts) = cache.spawn_parts_with_children(
            &mut commands,
            &m.body,
            &mut meshes,
            &mut mats,
            Transform::default(),
        );
        for (index, side) in [(4, -1.0), (5, -1.0), (8, 1.0), (9, 1.0)] {
            commands.entity(parts[index]).insert(MagpieWing {
                bird: i,
                side,
                base: crate::models::transform_of(&m.body[index]),
            });
        }
        let head = cache.spawn_parts(
            &mut commands,
            &m.head,
            &mut meshes,
            &mut mats,
            Transform::from_xyz(m.neck.x, m.neck.y, m.neck.z),
        );
        let head_motion = move || MagpieHead {
            body_yaw: yaw,
            seed: i as f32 * 3.7,
            yaw: 0.0,
            pitch: 0.0,
        };
        commands.entity(head).insert(head_motion());
        commands.entity(yard_root).add_child(root);
        commands.entity(root).add_children(&[body, head]);
        if *mode == crate::lighting::LookMode::Polished
            && crate::style::current() == crate::style::Style::Pop
        {
            crate::hero_model::swap(
                &mut commands,
                &assets,
                root,
                "models/magpie_pop.glb",
                vec![body, head],
                ["MagpieBody", "MagpieHead", "MagpieWingL", "MagpieWingR"],
                move |commands, [_, (neck, _), left, right]| {
                    commands.entity(neck).insert(head_motion());
                    for ((wing, base), side) in [(left, -1.0), (right, 1.0)] {
                        commands.entity(wing).insert(MagpieWing {
                            bird: i,
                            side,
                            base,
                        });
                    }
                },
            );
        }
    }

    // Two small backyard magpies drink at the new birdbath. They are separate from the
    // gameplay swooper: running close makes them lift off and settle on the back fence.
    if *mode == crate::lighting::LookMode::Polished {
        let model = looks_yard::magpie();
        for i in 0..2 {
            let yaw = if i == 0 { 0.35 } else { -0.55 };
            let perch = Vec3::new(-14.22 + i as f32 * 0.42, 0.78, 21.48 + i as f32 * 0.10);
            let escape = Vec3::new(
                -7.2 + i as f32 * 1.1,
                looks_yard::FENCE_H,
                bbq_core::YARD_HALF_Z + 0.05,
            );
            let root = commands
                .spawn((
                    Transform::from_translation(perch)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::splat(0.82)),
                    Visibility::default(),
                    GardenVisitor {
                        index: i,
                        perch,
                        escape,
                        state: GardenVisitorState::Perched,
                    },
                ))
                .id();
            let (body, parts) = cache.spawn_parts_with_children(
                &mut commands,
                &model.body,
                &mut meshes,
                &mut mats,
                Transform::default(),
            );
            for (index, side) in [(4, -1.0), (5, -1.0), (8, 1.0), (9, 1.0)] {
                commands.entity(parts[index]).insert(GardenVisitorWing {
                    bird: i,
                    side,
                    base: crate::models::transform_of(&model.body[index]),
                });
            }
            let head = cache.spawn_parts(
                &mut commands,
                &model.head,
                &mut meshes,
                &mut mats,
                Transform::from_xyz(model.neck.x, model.neck.y, model.neck.z),
            );
            commands.entity(head).insert(MagpieHead {
                body_yaw: yaw,
                seed: 31.0 + i as f32 * 4.7,
                yaw: 0.0,
                pitch: 0.0,
            });
            commands.entity(yard_root).add_child(root);
            commands.entity(root).add_children(&[body, head]);
        }
    }

    // the yard's other eskies: they open, but hold nothing yet
    for (i, e) in look.eskies.iter().enumerate() {
        let root = commands
            .spawn((
                Transform::from_xyz(e.at.x, e.at.y, e.at.z)
                    .with_rotation(Quat::from_rotation_y(e.turn)),
                Visibility::default(),
            ))
            .id();
        let base = cache.spawn_parts(
            &mut commands,
            &e.base,
            &mut meshes,
            &mut mats,
            Transform::default(),
        );
        let lid = cache.spawn_parts(
            &mut commands,
            &e.lid,
            &mut meshes,
            &mut mats,
            Transform::from_xyz(look.chest_pivot.x, look.chest_pivot.y, look.chest_pivot.z)
                .with_rotation(Quat::from_rotation_x(-0.08)),
        );
        commands.entity(lid).insert(DecorLid(i));
        commands.entity(supply_root).add_child(root);
        commands.entity(root).add_children(&[base, lid]);
    }

    // the sun, with shadows, and the soft light from the sky
    let sun = commands
        .spawn((
            crate::lighting::sun(*mode),
            crate::servo_finish::YardLight::Sun,
        ))
        .id();
    if *mode == crate::lighting::LookMode::Polished {
        commands.entity(sun).insert(crate::lighting::sun_cascades());
    }
    if *mode == crate::lighting::LookMode::Polished {
        // a cool, weak light from the far side: it lifts the shaded sides so blobs and props stand
        // out against the lawn
        commands.spawn(crate::lighting::rim_light());
    }
    let (_, sky, sky_at) = crate::lighting::hemisphere(*mode);
    commands.spawn((sky, sky_at, crate::servo_finish::YardLight::Fill));
}

fn paint_wheelbarrow(
    game: Res<Game>,
    look: Res<crate::lighting::LookMode>,
    panels: Query<(&WheelbarrowPaint, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let paint = WHEELBARROW_PALETTE[usize::from(game.wheelbarrow.paint.unwrap_or_default())];
    let enamel = crate::poolside_style::active(*look, game.rules.mode);
    for (section, handle) in &panels {
        let roughness = match section {
            WheelbarrowPaint::Tray => 0.46,
            WheelbarrowPaint::Rim => 0.44,
            WheelbarrowPaint::Liner => 0.64,
        };
        let tint = crate::models::hex(match section {
            WheelbarrowPaint::Tray => paint[0],
            WheelbarrowPaint::Rim => paint[1],
            WheelbarrowPaint::Liner => paint[2],
        });
        if materials.get(&handle.0).is_some_and(|mat| {
            mat.base_color != tint || (enamel && mat.perceptual_roughness != roughness)
        }) && let Some(mut mat) = materials.get_mut(&handle.0)
        {
            mat.base_color = tint;
            if enamel {
                mat.perceptual_roughness = roughness;
                mat.metallic = 0.04;
                mat.reflectance = 0.34;
                mat.clearcoat = 0.28;
                mat.clearcoat_perceptual_roughness = 0.48;
            }
        }
    }
}

fn sync_wheelbarrow(
    game: Res<Game>,
    mut models: Query<&mut Transform, (With<WheelbarrowModel>, Without<RefillToss>, Without<RefillArm>)>,
    mut tosses: Query<(&RefillToss, &mut Transform, &mut Visibility), Without<RefillArm>>,
    mut arms: Query<&mut Transform, (With<RefillArm>, Without<RefillToss>)>,
) {
    let (x,z) = game.wheelbarrow.at;
    let rotation = Quat::from_rotation_y(game.wheelbarrow.yaw);
    for mut transform in &mut models {
        transform.rotation = rotation;
        transform.translation = Vec3::new(x, 0., z);
    }
    let progress = game.wheelbarrow.delivery;
    let (sx,sz) = bbq_core::yard::BALLOON_STATION;
    for (balloon,mut transform,mut visibility) in &mut tosses {
        let t = (progress - balloon.0 as f32*0.145)/0.39;
        if progress > 0.0 && (0.0..1.0).contains(&t) {
            *visibility = Visibility::Inherited;
            let from = Vec3::new(sx+0.1,1.2,sz+0.14);
            let to = Vec3::new(x+(balloon.0 as f32-2.)*0.095,0.80,z);
            transform.translation = from.lerp(to,t) + Vec3::Y * (3.8*t*(1.-t));
            transform.rotation = Quat::from_rotation_z(t*3.);
        } else {
            *visibility = Visibility::Hidden;
        }
    }
    for mut arm in &mut arms {
        let toss = if progress > 0.0 { (progress/0.145*std::f32::consts::TAU).sin().max(0.0) } else { 0.0 };
        arm.translation.y = 0.88 + toss*0.28;
        arm.rotation = Quat::from_rotation_z(toss*0.55);
    }
}

/// Pool water, clouds and small garden details move independently; the solid clothesline frame
/// stays aligned with its clearance geometry while only the light hangers sway in the breeze.
fn animate_yard(
    game: Res<Game>,
    mode: Res<crate::lighting::LookMode>,
    time: Res<Time>,
    mut drift: ResMut<Drift>,
    mut scenery: Query<(
        &mut Transform,
        Option<&HoistHead>,
        Option<&Cloud>,
        Option<&BreezyHangers>,
        Option<&Pinwheel>,
        Option<&SprinklerRotor>,
        Option<&UmbrellaShade>,
    ), Without<SprinklerDrop>>,
    mut spray: Query<(&SprinklerDrop, &mut Transform, &mut Visibility)>,
    water: Query<&MeshMaterial3d<StandardMaterial>, (With<PoolWater>, Without<PoolShimmer>)>,
    shimmer: Query<&MeshMaterial3d<StandardMaterial>, (With<PoolShimmer>, Without<PoolWater>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut tf, head, cloud, hangers, pinwheel, rotor, shade) in &mut scenery {
        if head.is_some() && game.rules.mode != bbq_core::GameMode::Smoko {
            tf.rotation = if *mode == crate::lighting::LookMode::Polished {
                let q = looks_yard::hoist_lean().0;
                Quat::from_xyzw(q.x, q.y, q.z, q.w)
            } else {
                Quat::IDENTITY
            };
        }
        if cloud.is_some() {
            tf.translation.x += dt * 1.2;
            if tf.translation.x > 110.0 {
                tf.translation.x = -110.0;
            }
        }
        if hangers.is_some() && game.rules.mode != bbq_core::GameMode::Smoko {
            tf.rotation = Quat::from_rotation_z((t * 1.65).sin() * 0.035)
                * Quat::from_rotation_x((t * 1.12 + 0.7).sin() * 0.022);
        }
        if pinwheel.is_some() && game.rules.mode != bbq_core::GameMode::Smoko {
            tf.rotation = Quat::from_rotation_z(t * 5.7);
        }
        if rotor.is_some() && game.rules.mode != bbq_core::GameMode::Smoko {
            tf.rotation = Quat::from_rotation_y(0.95 + (t * 0.82).sin() * 0.82);
        }
        if shade.is_some() && game.rules.mode != bbq_core::GameMode::Smoko {
            tf.translation.x = -20.0 + (t * 0.12).sin() * 0.24;
            tf.translation.z = 18.2 + (t * 0.12).cos() * 0.18;
        }
    }
    let backyard = matches!(game.rules.mode, bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams);
    for (SprinklerDrop(index), mut tf, mut visibility) in &mut spray {
        let age = (t + *index as f32 * 0.618_034).fract();
        let launch = t - age;
        let emitting = backyard && sprinkler_emitting(launch);
        *visibility = if emitting { Visibility::Inherited } else { Visibility::Hidden };
        if !emitting { continue; }
        let lane = (*index % 6) as f32;
        let angle = 0.95 + (launch * 0.82).sin() * 0.82 + (lane - 2.5) * 0.20;
        let speed = 2.4 + lane * 0.16;
        let along = Vec3::new(angle.sin(), 0.0, angle.cos());
        tf.translation = along * (0.19 + age * speed)
            + Vec3::Y * (0.06 + 2.08 * age - 2.64 * age * age);
        let tangent = along * speed + Vec3::Y * (2.08 - 5.28 * age);
        tf.rotation = Quat::from_rotation_arc(Vec3::Y, tangent.normalize());
        tf.scale = Vec3::new(0.70, 1.3 + (1.0 - age) * 1.65, 0.70);
    }
    // Smoko hides the Backyard pool: do not invalidate its GPU materials each frame.
    if game.rules.mode == bbq_core::GameMode::Smoko {
        return;
    }
    drift.water += Vec2::new(dt * 0.02, dt * 0.013);
    drift.shimmer_y += dt * 0.018;
    for h in &water {
        if let Some(mut m) = mats.get_mut(&h.0) {
            m.uv_transform = bevy::math::Affine2::from_scale_angle_translation(
                Vec2::new(2.0, 1.3),
                0.0,
                drift.water,
            );
        }
    }
    let (pw, pd) = (
        bbq_core::yard::POOL_X1 - bbq_core::yard::POOL_X0,
        bbq_core::yard::POOL_Z1 - bbq_core::yard::POOL_Z0,
    );
    for h in &shimmer {
        if let Some(mut m) = mats.get_mut(&h.0) {
            m.uv_transform = bevy::math::Affine2::from_scale_angle_translation(
                Vec2::new(pw / 2.5, pd / 2.5),
                0.0,
                Vec2::new((t * 0.35).sin() * 0.12, drift.shimmer_y),
            );
        }
    }
}

/// Put the chest at its spot, open the lid when there is something in it, show the toys.
fn sync_chest(
    game: Res<Game>,
    yard: Res<YardRes>,
    time: Res<Time>,
    mut root: Query<
        (&mut Transform, &mut Visibility),
        (With<ChestRoot>, Without<ChestLid>, Without<ChestToy>),
    >,
    mut lid: Query<&mut Transform, (With<ChestLid>, Without<ChestRoot>, Without<ChestToy>)>,
    mut toys: Query<(&ChestToy, &mut Visibility), (Without<ChestRoot>, Without<ChestLid>)>,
) {
    let stock = game.life.chest.stock as usize;
    let on = yard.0.features.chest && game.options.adult;
    let (at, turn) = looks_yard::chest_place(yard.0.chest_spot);
    for (mut tf, mut vis) in &mut root {
        tf.translation = Vec3::new(at.x, 0.0, at.z);
        tf.rotation = Quat::from_rotation_y(turn);
        *vis = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    // the lid eases open when there is stock (right back, past upright, so the tall toys have
    // room), shut (-0.08) when empty
    let want = if stock > 0 { -1.8 } else { -0.08 };
    let k = 1.0 - (-6.0 * time.delta_secs()).exp();
    for mut tf in &mut lid {
        let (x, _, _) = tf.rotation.to_euler(EulerRot::XYZ);
        tf.rotation = Quat::from_rotation_x(x + (want - x) * k);
    }
    for (toy, mut vis) in &mut toys {
        *vis = if toy.0 < stock {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// The yard's other eskies: the lid eases open for a few seconds after R, then shuts.
fn sync_decor_eskies(
    game: Res<Game>,
    time: Res<Time>,
    mut lids: Query<(&DecorLid, &mut Transform)>,
) {
    if game.rules.mode == bbq_core::GameMode::Smoko {
        return;
    }
    let k = 1.0 - (-6.0 * time.delta_secs()).exp();
    for (l, mut tf) in &mut lids {
        let want = if game.life.decor_open.get(l.0).copied().unwrap_or(0.0) > 0.0 {
            -1.15
        } else {
            -0.08
        };
        let (x, _, _) = tf.rotation.to_euler(EulerRot::XYZ);
        tf.rotation = Quat::from_rotation_x(x + (want - x) * k);
    }
}

/// Magpies turn their heads to follow you, cock them now and then, and bob a little.
fn animate_magpies(
    time: Res<Time>,
    game: Res<Game>,
    player: Res<crate::player::Player>,
    mut perch: ResMut<MagpiePerch>,
    mut heads: Query<
        (&mut MagpieHead, &mut Transform, &GlobalTransform),
        (
            Without<MagpieBody>,
            Without<MagpieWing>,
            Without<GardenVisitorWing>,
        ),
    >,
    mut bodies: Query<
        (&MagpieBody, &mut Transform, &mut Visibility),
        (Without<MagpieHead>, Without<MagpieWing>),
    >,
    mut wings: Query<(&MagpieWing, &mut Transform), (Without<MagpieBody>, Without<MagpieHead>)>,
) {
    // These perched Backyard birds belong to the hidden NormalYard hierarchy.
    if game.rules.mode == bbq_core::GameMode::Smoko {
        return;
    }
    let t = time.elapsed_secs();
    let k = 1.0 - (-7.0 * time.delta_secs()).exp();
    let active_magpie = matches!(
        game.rules.mode,
        bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams
    );
    let resting = perch.hop(t);
    let throw_near = active_magpie
        && game.magpie.phase == 0
        && game.world.items.values().any(|item| {
            item.state == bbq_core::flight::ItemState::Flying
                && item.live
                && Vec3::new(item.pos.x, item.pos.y, item.pos.z).distance_squared(resting)
                    < 2.0_f32.powi(2)
        });
    // A fast throw spends only a few frames in range. Finish a single flight arc
    // and wingbeat even after the projectile has passed.
    if game.magpie.phase != 0 || !active_magpie {
        perch.startled_at = None;
    } else if throw_near && !perch.throw_was_near {
        perch.startled_at = Some(t);
    }
    perch.throw_was_near = throw_near;
    let reaction = perch.startled_at.map_or(0.0, |start| {
        let progress = ((t - start) / 0.9).clamp(0.0, 1.0);
        4.0 * progress * (1.0 - progress)
    });
    for (mut h, mut tf, gt) in &mut heads {
        if h.seed == 0.0
            && game.magpie.phase > 0
            && matches!(
                game.rules.mode,
                bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams
            )
        {
            tf.rotation = Quat::IDENTITY;
            continue;
        }
        let at = gt.translation();
        let (dx, dz) = (player.mover.x - at.x, player.mover.z - at.z);
        let dist = dx.hypot(dz).max(0.1);
        // turn towards you, but only as far as a neck goes
        let mut want = dx.atan2(dz) - h.body_yaw;
        want =
            (want + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let want = want.clamp(-1.9, 1.9);
        let pitch = (-(1.5 - at.y).atan2(dist) * 0.6).clamp(-0.5, 0.5);
        h.yaw += (want - h.yaw) * k;
        h.pitch += (pitch - h.pitch) * k;
        // now and then it cocks its head the way magpies do
        let cock = ((t * 0.5 + h.seed).sin() - 0.7).max(0.0) * 1.6;
        let nod = (t * 3.1 + h.seed).sin().max(0.97) - 0.97;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, h.yaw, h.pitch + nod * 6.0, cock * 0.5);
    }
    for (w, mut tf) in &mut wings {
        *tf = w.base;
        if ((w.bird == 0 && (game.magpie.phase > 0 || reaction > 0.0))
            || (w.bird > 0 && game.flock.get(w.bird - 1).is_some_and(|b| b.phase > 0)))
            && active_magpie
        {
            tf.rotation =
                Quat::from_rotation_z(w.side * (0.7 + (t * 24.0).sin() * 0.65)) * tf.rotation;
            tf.scale.y *= 2.0;
        }
    }
    for (b, mut tf, mut visibility) in &mut bodies {
        let index = b.0 as usize;
        if index > 0 {
            if let Some(bird) = game.flock.get(index - 1) {
                *visibility = Visibility::Inherited;
                let next = Vec3::new(bird.pos.x, bird.pos.y, bird.pos.z);
                let delta = next - tf.translation;
                tf.translation = tf
                    .translation
                    .lerp(next, 1.0 - (-24.0 * time.delta_secs()).exp());
                if delta.length_squared() > 0.0001 {
                    tf.rotation = Quat::from_rotation_y(delta.x.atan2(delta.z));
                }
                continue;
            } else if index >= 2 {
                *visibility = Visibility::Hidden;
                continue;
            }
        }
        *visibility = Visibility::Inherited;
        if b.0 == 0.0
            && matches!(
                game.rules.mode,
                bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams
            )
        {
            let bird = &game.magpie;
            let next = Vec3::new(bird.pos.x, bird.pos.y, bird.pos.z);
            if bird.phase == 0 {
                tf.translation = resting + Vec3::new(0.32, 0.85, 0.45) * reaction;
                tf.rotation = Quat::from_rotation_y(std::f32::consts::PI - 0.7 * reaction);
                continue;
            }
            let d = next - tf.translation;
            tf.translation = tf
                .translation
                .lerp(next, 1.0 - (-24.0 * time.delta_secs()).exp());
            // Use replicated motion for heading, so guests never need a private target aim.
            if bird.phase > 0 {
                if d.x * d.x + d.z * d.z > 0.000001 {
                    tf.rotation = Quat::from_rotation_y(d.x.atan2(d.z))
                        * Quat::from_rotation_x(if bird.phase == 2 { 0.3 } else { -0.15 });
                }
            } else {
                tf.rotation = Quat::from_rotation_y(std::f32::consts::PI);
            }
            continue;
        }
        if b.0 == 0.0 {
            tf.translation.x = 14.0;
            tf.translation.z = bbq_core::YARD_HALF_Z + 0.05;
            tf.rotation = Quat::from_rotation_y(std::f32::consts::PI);
        }
        tf.translation.y =
            bbq_core::looks_yard::FENCE_H + ((t * 1.7 + b.0 * 2.0).sin().max(0.92) - 0.92) * 0.25;
    }
}

fn load_garden_bird_audio(mut commands: Commands, assets: Res<AssetServer>) {
    let directory = if crate::fx::sound_preview_enabled() { "preview" } else { "yard" };
    commands.insert_resource(GardenBirdAudio {
        takeoff: assets.load(format!("audio/{directory}/magpie-takeoff.wav")),
        call: assets.load(format!("audio/{directory}/magpie-call.wav")),
    });
}

fn play_garden_bird(commands: &mut Commands, cue: &Handle<AudioSource>, volume: f32) {
    commands.spawn((
        AudioPlayer::new(cue.clone()),
        PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(volume)),
    ));
}

/// The birdbath visitors react to the local player only, separately from the gameplay flock.
fn animate_garden_visitors(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    player: Res<crate::player::Player>,
    settings: Res<crate::menu::Settings>,
    screen: Res<crate::menu::Screen>,
    sounds: Res<GardenBirdAudio>,
    mut next_call: Local<f32>,
    mut visitors: Query<(&mut GardenVisitor, &mut Transform)>,
    mut wings: Query<(&GardenVisitorWing, &mut Transform), Without<GardenVisitor>>,
) {
    let now = time.elapsed_secs();
    let in_yard = *screen == crate::menu::Screen::Playing
        && matches!(game.rules.mode, bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams);
    if !in_yard {
        *next_call = now + 6.0;
    }
    let sound_on = in_yard && settings.sound && settings.master_volume > 0;
    let mut airborne = [false; 2];
    for (mut visitor, mut tf) in &mut visitors {
        let (px, pz) = (player.mover.x, player.mover.z);
        let near = ((px - tf.translation.x).powi(2) + (pz - tf.translation.z).powi(2)).sqrt();
        if matches!(visitor.state, GardenVisitorState::Perched) && near < 4.8 {
            visitor.state = GardenVisitorState::FlyingOut(now);
            if sound_on && visitor.index == 0 {
                play_garden_bird(&mut commands, &sounds.takeoff, 0.36 * (1.0 - near / 12.0));
            }
        }
        if let GardenVisitorState::AtFence(since) = visitor.state {
            if now - since > 2.8 && near > 8.0 {
                visitor.state = GardenVisitorState::FlyingHome(now);
            }
        }
        let (from, to, t, at_fence) = match visitor.state {
            GardenVisitorState::Perched => {
                if sound_on && visitor.index == 0 && now >= *next_call && near < 20.0 {
                    play_garden_bird(&mut commands, &sounds.call, 0.37 * (1.0 - near / 20.0));
                    *next_call = now + 21.0;
                }
                tf.translation =
                    visitor.perch + Vec3::Y * (0.025 * (now * 3.0 + visitor.index as f32).sin());
                airborne[visitor.index] = false;
                continue;
            }
            GardenVisitorState::FlyingOut(start) => {
                let q = ((now - start) / 0.78).clamp(0.0, 1.0);
                if q >= 1.0 {
                    visitor.state = GardenVisitorState::AtFence(now);
                }
                (visitor.perch, visitor.escape, q, true)
            }
            GardenVisitorState::AtFence(_) => {
                tf.translation =
                    visitor.escape + Vec3::Y * (0.035 * (now * 4.0 + visitor.index as f32).sin());
                airborne[visitor.index] = false;
                continue;
            }
            GardenVisitorState::FlyingHome(start) => {
                let q = ((now - start) / 0.86).clamp(0.0, 1.0);
                if q >= 1.0 {
                    visitor.state = GardenVisitorState::Perched;
                }
                (visitor.escape, visitor.perch, q, false)
            }
        };
        airborne[visitor.index] = true;
        tf.translation = from.lerp(to, t) + Vec3::Y * (1.45 * 4.0 * t * (1.0 - t));
        let d = to - from;
        if d.x * d.x + d.z * d.z > 0.0001 {
            tf.rotation = Quat::from_rotation_y(d.x.atan2(d.z))
                * Quat::from_rotation_x(if at_fence { -0.18 } else { 0.12 });
        }
    }
    for (wing, mut tf) in &mut wings {
        tf.rotation = wing.base.rotation;
        let flutter = if airborne[wing.bird] {
            0.72 + (now * 27.0 + wing.bird as f32).sin() * 0.58
        } else {
            (now * 3.7 + wing.bird as f32 * 2.1).sin().max(0.0) * 0.10
        };
        tf.rotation *= Quat::from_rotation_z(wing.side * flutter);
    }
}

/// F1 bar, F2 BBQ, F3 chest.
fn toggle_features(
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<crate::game::Game>,
    mut yard_res: ResMut<YardRes>,
    mut tags: Query<
        (Option<&FeatureTag>, Option<&CheekyOnly>, &mut Visibility),
        Or<(With<FeatureTag>, With<CheekyOnly>)>,
    >,
    mut supply: Query<(&FeatureTag, &mut Transform)>,
    mut last: Local<Option<(Features, bool)>>,
) {
    // the menu changes the features (and Cheeky mode) too, not only the F keys
    for (tag, mut tf) in &mut supply {
        if matches!(tag.0, Feature::Bbq) {
            tf.translation.z = if yard_res.0.features.smoko {
                bbq_core::bush_servo::BBQ_OFFSET_Z
            } else {
                0.
            };
        }
    }
    let cheeky = game.options.adult;
    let mut changed = *last != Some((yard_res.0.features, cheeky));
    for (key, f) in [
        (KeyCode::F1, Feature::Bar),
        (KeyCode::F2, Feature::Bbq),
        (KeyCode::F3, Feature::Chest),
    ] {
        if keys.just_pressed(key) && game.rules.mode != bbq_core::GameMode::Race {
            let mut feats: Features = yard_res.0.features;
            feats.toggle(f);
            let spot = yard_res.0.chest_spot;
            yard_res.0 = match yard_res.0.heist {
                Some(teams) => Yard::heist(feats, spot, teams),
                None if game.rules.mode == bbq_core::GameMode::Smoko => Yard::smoko(feats, spot),
                None => Yard::new(feats, spot),
            };
            changed = true;
        }
    }
    if changed {
        let feats = yard_res.0.features;
        *last = Some((feats, cheeky));
        for (tag, only, mut vis) in &mut tags {
            let on = tag.is_none_or(|t| feats.get(t.0)) && only.is_none_or(|o| o.0 == cheeky);
            *vis = if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

#[derive(Component)]
struct SmokoMap;
/// Only the selected Smoko map creates these props; other maps keep their open lawn.
fn sync_smoko_map(
    mut commands: Commands,
    game: Res<Game>,
    roots: Query<Entity, With<SmokoMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<ModelCache>,
    mode: Res<crate::lighting::LookMode>,
    assets: Res<AssetServer>,
    screen: Res<crate::menu::Screen>,
    settings: Res<crate::menu::Settings>,
) {
    let active =
        crate::menu::displayed_mode(*screen, &settings, &game) == bbq_core::GameMode::Smoko;
    if !active {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    if !roots.is_empty() {
        return;
    }
    let _ = mode;
    let parts = bbq_core::bush_servo::parts_with_shelter(false);
    let e = cache.spawn_parts(
        &mut commands,
        &parts,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    commands.entity(e).insert(SmokoMap);
    let offset =
        if std::env::args().any(|a| a == "--shot") && std::env::args().any(|a| a == "--servo-ne") {
            (17., 9.5) // capture-only placement study
        } else if std::env::args().any(|a| a == "--servo-nw") {
            (-6., 9.5)
        } else {
            bbq_core::bush_servo::SERVO_OFFSET
        };
    commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_servo.glb"))),
        Transform::from_xyz(offset.0, 0., offset.1),
        ChildOf(e),
    ));
    commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_props.glb"))),
        Transform::default(),
        ChildOf(e),
    ));
    commands.spawn((
        WorldAssetRoot(
            assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_surroundings.glb")),
        ),
        Transform::default(),
        ChildOf(e),
    ));
    commands.spawn((
        WorldAssetRoot(
            assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_landscape.glb")),
        ),
        Transform::default(),
        ChildOf(e),
    )).observe(|ready: On<bevy::world_serialization::WorldInstanceReady>,
                children: Query<&Children>,
                materials: Query<&bevy::gltf::GltfMaterialName>,
                mut commands: Commands| {
        // The broader arena canopies and baked picnic shade handle the shade pattern.
        // Tiny leaf and scrub silhouettes are too small for a stable shadow-map footprint.
        for entity in children.iter_descendants(ready.entity) {
            if materials.get(entity).is_ok_and(|name| name.0.starts_with("Gum foliage ")) {
                commands.entity(entity).insert(bevy::light::NotShadowCaster);
            }
        }
    });
    commands.spawn((
        WorldAssetRoot(
            assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_shelter.glb")),
        ),
        Transform::from_xyz(0., 0., 10.),
        ChildOf(e),
    ));
    // Shared desktop/browser detail kit, authored in Blender inside existing prop footprints.
    commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_detail_pass.glb"))),
        Transform::default(), ChildOf(e),
    ));
    // Small hardware and shoulder dressing share the existing shelter footprint.
    commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_dusk_details.glb"))),
        Transform::default(), ChildOf(e),
    )).observe(|ready: On<bevy::world_serialization::WorldInstanceReady>,
                children: Query<&Children>, mut commands: Commands| {
        for entity in children.iter_descendants(ready.entity) {
            commands.entity(entity).insert(bevy::light::NotShadowCaster);
        }
    });
    // A concept-led roadside repair cluster: retired tyres, a sun-faded sign, a parts crate,
    // an old esky and a braced timber rail. It sits beyond the oval's outer shoulder.
    commands.spawn((
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/smoko_roadside_cluster.glb"))),
        Transform::from_xyz(18.5, 0.0, -16.0),
        ChildOf(e),
    ));
}

fn sync_race_map(
    mut commands: Commands,
    game: Res<Game>,
    screen: Res<crate::menu::Screen>,
    settings: Res<crate::menu::Settings>,
    yard: Res<YardRes>,
    mut normal: Query<
        &mut Visibility,
        (
            With<NormalYard>,
            Without<SharedSupplies>,
            Without<YardFencePart>,
            Without<YardLawnPart>,
        ),
    >,
    mut supplies: Query<
        &mut Visibility,
        (
            With<SharedSupplies>,
            Without<NormalYard>,
            Without<YardFencePart>,
            Without<YardLawnPart>,
        ),
    >,
    roots: Query<Entity, With<RaceMap>>,
    mut fences: Query<
        &mut Visibility,
        (
            With<YardFencePart>,
            Without<NormalYard>,
            Without<SharedSupplies>,
            Without<YardLawnPart>,
        ),
    >,
    mut lawns: Query<
        &mut Visibility,
        (
            With<YardLawnPart>,
            Without<NormalYard>,
            Without<SharedSupplies>,
            Without<YardFencePart>,
        ),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<ModelCache>,
) {
    let displayed = crate::menu::displayed_mode(*screen, &settings, &game);
    let active = displayed == bbq_core::GameMode::Race;
    for mut v in &mut normal {
        v.set_if_neq(if active || matches!(displayed, bbq_core::GameMode::Smoko | bbq_core::GameMode::Heist) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut v in &mut supplies {
        v.set_if_neq(if active || displayed == bbq_core::GameMode::Heist {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut v in &mut fences {
        v.set_if_neq(if displayed == bbq_core::GameMode::Heist {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut v in &mut lawns {
        v.set_if_neq(if yard.0.heist.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if !active {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    if !roots.is_empty() {
        return;
    }
    use bbq_core::looks::{Shape, Surface};
    let block = |w: f32, h: f32, d: f32, x: f32, y: f32, z: f32, c: u32| {
        Part::new(Shape::Cuboid { w, h, d }, Surface::matt(c)).at(x, y, z)
    };
    // Keep Race Oval on its original grass tile; the backyard's newer lawn is map-specific.
    let mut lawn_surface = Surface::matt(0xd4e4b6).textured(bbq_core::looks::Tex::RaceLawn);
    lawn_surface.repeat = (12., 9.);
    let mut lawn = Part::new(
        Shape::Cylinder {
            top: 1.,
            bottom: 1.,
            h: 0.2,
            seg: 96,
            caps: true,
        },
        lawn_surface,
    )
    .at(0., -0.12, 0.);
    lawn.scale = bbq_core::vec::V3::new(60., 1., 42.);
    let mut parts = vec![lawn];
    // Many short shared strips make a smooth constant-width racing surface.
    for i in 0..96 {
        let t = i as f32 * std::f32::consts::TAU / 96.;
        let u = (i + 1) as f32 * std::f32::consts::TAU / 96.;
        let a = crate::race::oval(t);
        let b = crate::race::oval(u);
        let dx = b.0 - a.0;
        let dz = b.1 - a.1;
        let len = dx.hypot(dz);
        let yaw = dx.atan2(dz);
        parts.push(
            block(
                crate::race::WIDTH,
                0.04,
                len + 0.12,
                (a.0 + b.0) * 0.5,
                0.015,
                (a.1 + b.1) * 0.5,
                0xd48b57,
            )
            .turn(0., yaw, 0.),
        );
        for side in [-1., 1.] {
            let off = crate::race::WIDTH * 0.5 * side;
            parts.push(
                block(
                    0.12,
                    0.035,
                    len + 0.08,
                    (a.0 + b.0) * 0.5 + dz / len * off,
                    0.055,
                    (a.1 + b.1) * 0.5 - dx / len * off,
                    0xfff5cf,
                )
                .turn(0., yaw, 0.),
            );
        }
        let a = (50. * t.sin(), -35. * t.cos());
        let b = (50. * u.sin(), -35. * u.cos());
        let dx = b.0 - a.0;
        let dz = b.1 - a.1;
        parts.push(
            block(
                0.14,
                1.1,
                dx.hypot(dz) + 0.04,
                (a.0 + b.0) * 0.5,
                0.55,
                (a.1 + b.1) * 0.5,
                0x99623a,
            )
            .turn(0., dx.atan2(dz), 0.),
        );
    }
    for i in 0..8 {
        let a = crate::race::TRACK[i];
        let b = crate::race::TRACK[(i + 1) % 8];
        let dx = b.0 - a.0;
        let dz = b.1 - a.1;
        let len = dx.hypot(dz);
        let yaw = dx.atan2(dz);
        // Repeated arrow chevrons on the racing surface communicate direction without colour alone.
        for t in [0.3, 0.65] {
            let (x, z) = crate::race::oval((i as f32 + t) * std::f32::consts::TAU / 8.);
            for side in [-1., 1.] {
                parts.push(
                    block(
                        0.12,
                        0.04,
                        0.85,
                        x + dz / len * side * 0.27,
                        0.08,
                        z - dx / len * side * 0.27,
                        0xffdf43,
                    )
                    .turn(0., yaw - side * 0.7, 0.),
                );
            }
        }
        // Checkpoint gate: two posts, overhead numbered panel, open lane below.
        let n = (i + 1) % 8;
        let at = crate::race::TRACK[n];
        for side in [-1., 1.] {
            parts.push(block(
                0.16,
                3.3,
                0.16,
                at.0 + dz / len * 2.65 * side,
                1.65,
                at.1 - dx / len * 2.65 * side,
                0xfdf2c6,
            ));
        }
        parts.push(
            block(
                5.5,
                0.7,
                0.16,
                at.0,
                3.3,
                at.1,
                if n == 0 { 0x173c36 } else { 0x225c88 },
            )
            .turn(0., yaw, 0.),
        );
        // Seven-segment gate numbers (finish is 8), made from cheap shared cuboids.
        let digit = if n == 0 { 8 } else { n };
        let masks = [
            0, 0b0110000, 0b1101101, 0b1111001, 0b0110011, 0b1011011, 0b1011111, 0b1110000,
            0b1111111,
        ];
        let segments = [
            (0., 0.24, 0.3, 0.055),
            (0.17, 0.12, 0.055, 0.22),
            (0.17, -0.12, 0.055, 0.22),
            (0., -0.24, 0.3, 0.055),
            (-0.17, -0.12, 0.055, 0.22),
            (-0.17, 0.12, 0.055, 0.22),
            (0., 0., 0.3, 0.055),
        ];
        for (k, (x, y, w, h)) in segments.iter().enumerate() {
            if masks[digit] & (1 << (6 - k)) != 0 {
                parts.push(
                    block(
                        *w,
                        *h,
                        0.2,
                        at.0 + x * yaw.cos(),
                        3.3 + y,
                        at.1 - x * yaw.sin(),
                        0xffdc43,
                    )
                    .turn(0., yaw, 0.),
                );
            }
        }
    }
    // Chequered finish stripe across the lane at gate 8.
    for x in 0..2 {
        for z in 0..10 {
            parts.push(block(
                0.4,
                0.04,
                0.48,
                -0.2 + x as f32 * 0.4,
                0.09,
                -26.4 + z as f32 * 0.48,
                if (x + z) % 2 == 0 { 0xffffff } else { 0x172823 },
            ));
        }
    }
    // Timber boundary, trees and spectator seats give the circuit a backyard identity.
    for i in 0..10 {
        let t = i as f32 * std::f32::consts::TAU / 10.;
        let x = 48.5 * t.sin();
        let z = -33.5 * t.cos();
        if z < -25. {
            continue;
        }
        parts.push(block(0.5, 3., 0.5, x, 1.5, z, 0x825433));
        parts.push(
            Part::new(
                Shape::Sphere {
                    r: 1.7,
                    ws: 8,
                    hs: 6,
                },
                Surface::matt(0x386b37),
            )
            .at(x, 4., z),
        );
    }
    for t in [-0.7_f32, -0.35, 0., 0.35, 0.7] {
        parts.extend(looks_yard::place(
            looks_yard::chair_styled(0),
            bbq_core::vec::V3::new(48.5 * t.sin(), 0., -33.5 * t.cos()),
            bbq_core::vec::Quat::from_euler_xyz(0., -t, 0.),
            1.0,
        ));
    }
    // Four distinct spectator landmarks beyond the racing lane and throwing sightlines.
    // North: a striped marquee; east: corrugated shed; west: tyre/plant garden.
    for (x, z) in [(-17.0, 33.0), (17.0, 33.0)] {
        for dx in [-2.4, 2.4] {
            for dz in [-1.4, 1.4] {
                parts.push(block(0.12, 3.2, 0.12, x + dx, 1.6, z + dz, 0xf7eccf));
            }
        }
        for i in 0..8 {
            parts.push(block(
                0.64,
                0.18,
                3.4,
                x - 2.24 + i as f32 * 0.64,
                3.2,
                z,
                if i % 2 == 0 { 0xe36e42 } else { 0xffe4b1 },
            ));
        }
        parts.push(block(3.5, 0.18, 1.1, x, 0.9, z, 0x9a673f));
        for dx in [-1.4, 1.4] {
            parts.push(block(0.16, 0.9, 0.7, x + dx, 0.45, z, 0x493f38));
        }
    }
    // Garden shed sits beyond the oval boundary; never an invisible track obstacle.
    parts.push(block(5., 3., 4., 55., 1.5, 6., 0x849c8c));
    for i in 0..20 {
        parts.push(block(
            0.07,
            2.9,
            0.05,
            52.6 + i as f32 * 0.25,
            1.5,
            3.97,
            0xaac0a7,
        ));
    }
    parts.push(block(5.6, 0.18, 4.6, 55., 3.15, 6., 0xb65e42).turn(0., 0., 0.08));
    parts.push(block(1.4, 2.2, 0.08, 55., 1.1, 3.94, 0x3b6665));
    parts.push(block(0.12, 0.12, 0.12, 55.5, 1.2, 3.86, 0xffd457));
    for (x, z) in [(-47., -11.), (-48., 7.), (43., 18.), (9., 33.)] {
        for j in 0..3 {
            let dx = (j as f32 - 1.) * 0.9;
            parts.push(
                Part::new(
                    Shape::Cylinder {
                        top: 0.45,
                        bottom: 0.34,
                        h: 0.6,
                        seg: 8,
                        caps: true,
                    },
                    Surface::matt(0xba764e),
                )
                .at(x + dx, 0.3, z),
            );
            parts.push(
                Part::new(
                    Shape::Sphere {
                        r: 0.6,
                        ws: 8,
                        hs: 6,
                    },
                    Surface::matt(if j % 2 == 0 { 0x69834b } else { 0x87974b }),
                )
                .at(x + dx, 0.95, z),
            );
        }
    }
    // Bunting sits high above spectators, leaving the near-bend aiming corridor open.
    for side in [-1., 1.] {
        for i in 0..7 {
            let x = side * 12. + i as f32 * 0.75;
            let z = 31.;
            parts.push(
                block(
                    0.65,
                    0.55,
                    0.06,
                    x,
                    3.5,
                    z,
                    if i % 3 == 0 {
                        0xe96c42
                    } else if i % 3 == 1 {
                        0xf3cc4e
                    } else {
                        0x4c99a6
                    },
                )
                .turn(0., 0., 0.08 * (i as f32 - 3.)),
            );
        }
    }
    let e = cache.spawn_parts(
        &mut commands,
        &parts,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    commands.entity(e).insert(RaceMap);
    // One vertex-coloured mesh keeps the complete route and both boundary lines inexpensive.
    commands.spawn((
        Mesh3d(meshes.add(race_terrace_mesh())),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::default(),
        ChildOf(e),
    ));
}

fn race_terrace_mesh() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let edge = 0.003; // About 8–13 cm, matching the legal radial boundaries.
    for (inner, outer, hex) in [
        (1.0, 1.0 + edge, 0xfff5cf),
        (1.0 + edge, crate::race::TERRACE_OUTER - edge, 0xe6bd79),
        (
            crate::race::TERRACE_OUTER - edge,
            crate::race::TERRACE_OUTER,
            0xfff5cf,
        ),
    ] {
        let color = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
            .to_linear()
            .to_f32_array();
        let start = positions.len() as u32;
        for i in 0..=crate::race::TERRACE_SEGMENTS {
            let angle = i as f32 * std::f32::consts::TAU / crate::race::TERRACE_SEGMENTS as f32;
            for radius in [inner, outer] {
                let (x, z) = crate::race::terrace_at(angle, radius);
                positions.push([x, 0.04, z]);
                colors.push(color);
            }
            if i < crate::race::TERRACE_SEGMENTS {
                let n = start + i as u32 * 2;
                indices.extend([n, n + 2, n + 1, n + 1, n + 2, n + 3]);
            }
        }
    }
    let count = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn sync_backyard_cover(game: Res<Game>, mut q: Query<&mut Visibility, With<BackyardCover>>) {
    for mut v in &mut q {
        v.set_if_neq(
            if matches!(
                game.rules.mode,
                bbq_core::GameMode::FreeForAll | bbq_core::GameMode::Teams
            ) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

#[derive(Component)]
struct RaceReturnMarker;
fn sync_race_return_marker(
    mut commands: Commands,
    game: Res<Game>,
    mut q: Query<(Entity, &mut Transform), With<RaceReturnMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let target = if game.rules.mode == bbq_core::GameMode::Race {
        game.race
            .racers
            .get(&crate::player::PLAYER_ID)
            .and_then(|r| r.return_to)
    } else {
        None
    };
    let Some((x, z)) = target else {
        for (e, _) in &q {
            commands.entity(e).despawn();
        }
        return;
    };
    if let Ok((_, mut tf)) = q.single_mut() {
        tf.translation = Vec3::new(x, 0.14, z);
        return;
    }
    commands.spawn((
        RaceReturnMarker,
        Mesh3d(meshes.add(Torus::new(0.8, 1.0))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.84, 0.2),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(x, 0.14, z),
        bevy::light::NotShadowCaster,
    ));
}

#[cfg(test)]
mod smoko_polish_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    #[test]
    fn smoko_leaves_hidden_water_unchanged_but_clouds_move_and_backyard_resumes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::game::GamePlugin);
        app.insert_resource(crate::lighting::LookMode::Polished)
            .init_resource::<Drift>()
            .init_resource::<Assets<StandardMaterial>>();
        app.world_mut().resource_mut::<Game>().rules.mode = bbq_core::GameMode::Smoko;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        let mat = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        app.world_mut()
            .spawn((PoolWater, MeshMaterial3d(mat.clone())));
        let cloud = app.world_mut().spawn((Cloud, Transform::default())).id();
        app.world_mut().run_system_once(animate_yard).unwrap();
        assert_eq!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&mat)
                .unwrap()
                .uv_transform,
            bevy::math::Affine2::IDENTITY
        );
        assert!(app.world().get::<Transform>(cloud).unwrap().translation.x > 0.0);
        app.world_mut().resource_mut::<Game>().rules.mode = bbq_core::GameMode::FreeForAll;
        app.world_mut().run_system_once(animate_yard).unwrap();
        assert_ne!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&mat)
                .unwrap()
                .uv_transform,
            bevy::math::Affine2::IDENTITY
        );
    }
}

#[cfg(test)]
mod bird_audio_tests {
    use super::*;

    #[test]
    fn birdbath_calls_are_spaced_and_takeoff_plays_once() {
        let mut app = App::new();
        app.add_plugins((crate::game::GamePlugin, crate::player::PlayerPlugin))
            .insert_resource(crate::menu::Screen::Playing)
            .init_resource::<crate::menu::Settings>()
            .init_resource::<Time>();
        let sources = Assets::<AudioSource>::default();
        let takeoff = sources.reserve_handle();
        let call = sources.reserve_handle();
        app.insert_resource(GardenBirdAudio { takeoff: takeoff.clone(), call: call.clone() });
        let world = app.world_mut();
        world.resource_mut::<Game>().rules.mode = bbq_core::GameMode::FreeForAll;
        world.resource_mut::<crate::player::Player>().mover = bbq_core::movement::Mover::new(10.0, 0.0);
        for index in 0..2 {
            world.spawn((
                GardenVisitor { index, perch: Vec3::ZERO, escape: Vec3::Z * 5.0, state: GardenVisitorState::Perched },
                Transform::default(),
            ));
        }
        let mut count = world.query::<&AudioPlayer>();
        let mut schedule = Schedule::default();
        schedule.add_systems(animate_garden_visitors);
        schedule.run(world);
        schedule.run(world);
        assert_eq!(count.iter(world).map(|player| player.0.id()).collect::<Vec<_>>(), [call.id()]);

        world.resource_mut::<crate::player::Player>().mover = bbq_core::movement::Mover::new(3.0, 0.0);
        schedule.run(world);
        schedule.run(world);
        assert_eq!(count.iter(world).filter(|player| player.0.id() == takeoff.id()).count(), 1);
        assert_eq!(count.iter(world).count(), 2);
    }
}
