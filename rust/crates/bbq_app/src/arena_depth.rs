//! Bush Servo shelter fixtures, local dusk lighting and ground contact.
use crate::{game::Game, lighting::LookMode};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

// Two downward pools under the shelter, with smaller lights at the tables and shopfront.
const SHELTER_LIGHT: f32 = 252_000.;
const PICNIC_LIGHT: f32 = 16_000.;
const SHOP_LIGHT: f32 = 141_000.;
pub const CONTACT_ALPHA: f32 = 0.32;
pub const CHARACTER_CONTACT_ALPHA: f32 = 0.24;
#[derive(Component)]
struct DepthRoot;
#[derive(Component)]
struct ContactActor(usize);
#[derive(Resource)]
struct Kit {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    actor: Handle<StandardMaterial>,
    spill: Handle<StandardMaterial>,
}
pub struct ArenaDepthPlugin;
impl Plugin for ArenaDepthPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sync, actors).chain());
    }
}
pub(crate) fn contact_mesh() -> Mesh {
    let mut p = vec![[0., 0., 0.]];
    let mut c = vec![[1., 1., 1., 1.]];
    let mut ix = Vec::new();
    for ring in 1..=4 {
        let r = ring as f32 / 4.;
        for j in 0..32 {
            let a = j as f32 * std::f32::consts::TAU / 32.;
            p.push([r * a.cos(), 0., r * a.sin()]);
            c.push([1., 1., 1., (1. - r * r).powi(2)]);
        }
    }
    for j in 0..32 {
        ix.extend([0, 1 + (j + 1) % 32, 1 + j]);
    }
    for ring in 0..3 {
        for j in 0..32 {
            let a = 1 + ring * 32 + j;
            let b = 1 + ring * 32 + (j + 1) % 32;
            ix.extend([a, b, b + 32, a, b + 32, a + 32]);
        }
    }
    let n = vec![[0., 1., 0.]; p.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
    .with_inserted_indices(Indices::U32(ix))
}
fn material(alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.12, 0.095, 0.065, alpha),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    }
}
fn sync(
    mut commands: Commands,
    game: Res<Game>,
    screen: Res<crate::menu::Screen>,
    settings: Res<crate::menu::Settings>,
    look: Res<LookMode>,
    roots: Query<Entity, With<DepthRoot>>,
    kit: Option<Res<Kit>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let active = crate::menu::displayed_mode(*screen, &settings, &game)
        == bbq_core::GameMode::Smoko
        && *look == LookMode::Polished
        && crate::style::current() == crate::style::Style::Pop;
    if !active {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    if !roots.is_empty() {
        return;
    }
    let root = commands
        .spawn((DepthRoot, Transform::default(), Visibility::default()))
        .id();
    // The bake in picnic_canopy.py covers x [-12,16], z [-12,16].
    // Plane3d UV (0,0) is its +X,+Z corner in Bevy; set the UVs explicitly.
    let mut shade_plane = Plane3d::default().mesh().size(28., 28.).build();
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
        shade_plane.attribute(Mesh::ATTRIBUTE_POSITION)
    {
        let uv: Vec<[f32; 2]> = points
            .iter()
            .map(|p| [0.5 + p[0] / 28., 0.5 + p[2] / 28.])
            .collect();
        shade_plane.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    }
    commands.spawn((
        Mesh3d(meshes.add(shade_plane)),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color_texture: Some(assets.load("textures/smoko_picnic_shade.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            // Draw after intersecting ground wear and before the player's effects.
            depth_bias: 24.,
            ..default()
        })),
        Transform::from_xyz(2., 0.024, 2.),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    let (mesh, mat, spill) = if let Some(k) = kit {
        (k.mesh.clone(), k.material.clone(), k.spill.clone())
    } else {
        let mesh = meshes.add(contact_mesh());
        let mat = mats.add(material(CONTACT_ALPHA));
        // A soft, additive colour pass simulates the reflected tube light on dry earth.
        // Place it under the road paint, shade texture and existing contact shadows.
        let spill = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(0.68, 0.32, 0.10, 0.36),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            cull_mode: None,
            ..default()
        });
        commands.insert_resource(Kit {
            mesh: mesh.clone(),
            material: mat.clone(),
            actor: mats.add(material(CHARACTER_CONTACT_ALPHA)),
            spill: spill.clone(),
        });
        (mesh, mat, spill)
    };
    for (x, z, w, depth) in [
        (0., 12.5, 6.4, 4.9),
        (-0.7, 7.5, 5.7, 4.2),
        (-7.7, -2.7, 2.5, 1.8),
        (9.3, -2.7, 2.7, 1.9),
        (-18.2, -14.8, 7.1, 3.2),
        (-8.1, -14.8, 6.8, 3.0),
    ] {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(spill.clone()),
            Transform::from_xyz(x, 0.003, z).with_scale(Vec3::new(w, 1., depth)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }
    spawn_fixtures(&mut commands, &mut meshes, &mut mats, root);
    let mut patches = vec![
        (8.5, -2.5, 1.55, 0.85),
        (-8.5, -2.5, 1.55, 0.85),
        (3.04, 14.46, 0.8, 0.5),
        (-11., -1.5, 0.8, 0.5),
        (5.6, 15.9, 0.8, 0.5),
    ];
    for x in [-4., 4.] {
        for z in [6., 14.] {
            patches.push((x, z, 0.45, 0.45));
        }
    }
    for (x, z, w, d) in patches {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(x, 0.012, z).with_scale(Vec3::new(w, 1., d)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }
}
fn spawn_fixtures(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    root: Entity,
) {
    let enamel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.14, 0.10),
        perceptual_roughness: 0.72,
        metallic: 0.25,
        ..default()
    });
    let diffuser = materials.add(StandardMaterial {
        // Keep the diffuser amber even on graphics profiles without bloom.
        base_color: Color::linear_rgb(1., 0.81, 0.47),
        unlit: true,
        ..default()
    });
    let strip_housing = meshes.add(Cuboid::new(2.15, 0.095, 0.18));
    let strip_diffuser = meshes.add(Cuboid::new(1.98, 0.095, 0.19));
    let post_plate = meshes.add(Cuboid::new(0.24, 0.34, 0.032));
    let bolt = meshes.add(Sphere::new(0.026).mesh().uv(8, 5));
    let pendant_rod = meshes.add(Cylinder::new(0.025, 0.42));
    let lantern_base = meshes.add(Cylinder::new(0.125, 0.055));
    let lantern_glass = meshes.add(Cylinder::new(0.088, 0.14));
    let mut fixture = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, at: Vec3| {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at),
            NotShadowCaster,
            ChildOf(root),
        ));
    };
    for (x, z) in [
        (-2.53, 13.89),
        (0., 10.0),
        (2.53, 13.89),
        (-2.53, 6.11),
        (2.53, 6.11),
    ] {
        // The outer strips follow the existing lintels, and the centre strip sits on the ridge beam.
        let y = if z == 10. { 3.94 } else { 3.43 };
        fixture(&strip_housing, &enamel, Vec3::new(x, y, z));
        fixture(&strip_diffuser, &diffuser, Vec3::new(x, y - 0.055, z));
    }
    // Exposed steel plates and bolt heads give the stained posts a visible base detail.
    for (x, z, face) in [(-4., 6., -1.), (4., 6., -1.), (-4., 14., 1.), (4., 14., 1.)] {
        let front = z + face * 0.14;
        fixture(&post_plate, &enamel, Vec3::new(x, 0.37, front));
        for offset in [-0.062, 0.062] {
            fixture(
                &bolt,
                &enamel,
                Vec3::new(x + offset, 0.45, front + face * 0.020),
            );
        }
    }
    for x in [-0.77, 0.77] {
        fixture(&pendant_rod, &enamel, Vec3::new(x, 4.17, 10.));
    }
    for x in [-8.5, 8.5] {
        // Place the lamps on the existing picnic-table footprint.
        fixture(&lantern_base, &enamel, Vec3::new(x + 0.86, 0.99, -2.64));
        fixture(&lantern_glass, &diffuser, Vec3::new(x + 0.86, 1.07, -2.64));
        fixture(&lantern_base, &enamel, Vec3::new(x + 0.86, 1.16, -2.64));
    }

    for (at, target, intensity) in [
        (Vec3::new(0., 3.12, 13.5), Vec3::new(0., 0., 13.1), SHELTER_LIGHT),
        (Vec3::new(-0.5, 3.17, 7.4), Vec3::new(-0.6, 0., 7.9), SHELTER_LIGHT * 0.82),
    ] {
        // Wide cones keep the timber rafters from picking up an inverse-square hotspot.
        commands.spawn((
            SpotLight {
                color: Color::srgb(1., 0.77, 0.48),
                intensity,
                range: 9.5,
                radius: 0.7,
                inner_angle: 0.72,
                outer_angle: 1.15,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(at).looking_at(target, Vec3::Y),
            ChildOf(root),
        ));
    }
    for (at, intensity, range) in [
        (Vec3::new(-7.64, 1.38, -2.64), PICNIC_LIGHT, 3.9),
        (Vec3::new(9.36, 1.38, -2.64), PICNIC_LIGHT, 3.9),
        (Vec3::new(-18.2, 2.81, -14.0), SHOP_LIGHT, 7.8),
        (Vec3::new(-8.1, 2.81, -14.0), SHOP_LIGHT * 0.91, 7.8),
    ] {
        commands.spawn((
            PointLight {
                color: Color::srgb(1., 0.74, 0.43),
                intensity,
                range,
                radius: 0.5,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            ChildOf(root),
        ));
    }
}

fn in_slice(x: f32, z: f32) -> bool {
    (x.abs() < 6. && (4.5..16.).contains(&z))
        || ((x.abs() - 8.5).abs() < 4. && (-5.5..1.).contains(&z))
}
fn actors(
    mut commands: Commands,
    game: Res<Game>,
    root: Query<Entity, With<DepthRoot>>,
    kit: Option<Res<Kit>>,
    mut patches: Query<(Entity, &ContactActor, &mut Transform, &mut Visibility)>,
) {
    let (Some(root), Some(kit)) = (root.iter().next(), kit) else {
        return;
    };
    for (e, actor, mut t, mut v) in &mut patches {
        let Some(d) = game.dummies.get(actor.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let m = &d.mover;
        // Do not paint a floating shadow on a table, carried body or airborne character.
        *v = if in_slice(m.x, m.z) && m.y.abs() < 0.12 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        t.translation = Vec3::new(m.x, 0.018, m.z);
    }
    for i in 0..game.dummies.len() {
        if patches.iter().any(|(_, a, _, _)| a.0 == i) {
            continue;
        }
        commands.spawn((
            ContactActor(i),
            Mesh3d(kit.mesh.clone()),
            MeshMaterial3d(kit.actor.clone()),
            Transform::from_scale(Vec3::new(0.65, 1., 0.5)),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_is_local_and_soft() {
        assert!(in_slice(0., 10.));
        assert!(in_slice(8.5, -2.5));
        for (x, z) in [(0., 30.), (25., 0.), (0., -20.)] {
            assert!(!in_slice(x, z));
        }
        let m = contact_mesh();
        assert_eq!(m.count_vertices(), 129);
        assert_eq!(m.indices().unwrap().len(), 672);
    }
}
