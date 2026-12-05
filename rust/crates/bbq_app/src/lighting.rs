//! Makes the Rust game light things the way the browser game's three.js did.
//!
//! The browser game (three.js r149) does its colour maths straight on the numbers in the hex
//! codes, with no sRGB step, and its lights are plain multipliers. Bevy works in linear light
//! and encodes to sRGB at the end. To get the same picture we:
//!   * feed hex colours in as *linear* values (`models::hex`),
//!   * turn Bevy's tone mapping off and undo the sRGB encoding with a small full-screen shader
//!     (`assets/shaders/display_raw.wgsl`, see `DisplayRaw`),
//!   * give lights an illuminance that works out to the same plain multiplier (`lux`).
//!
//! Three's hemisphere light has no Bevy twin, so it is a flat ambient light plus a soft light
//! from straight above (`hemisphere`).

use bevy::camera::Exposure;
use bevy::core_pipeline::fullscreen_material::FullscreenMaterial;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::shader::ShaderRef;

use crate::models::hex;

/// Which look the game has: the browser game's exact lights (for the comparison toolkit), or the
/// sun-baked, warmer-and-moodier look of step 2c (`GRAPHICS_2C.md`).
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum LookMode {
    Browser,
    Polished,
}

impl LookMode {
    /// `--look browser|polished`. Screenshots default to `browser` so old comparisons still
    /// work; playing defaults to `polished`.
    pub fn from_args(args: &[String]) -> LookMode {
        let asked = args
            .iter()
            .position(|a| a == "--look")
            .and_then(|i| args.get(i + 1))
            .map(String::as_str);
        match asked {
            Some("browser") => LookMode::Browser,
            Some("polished") => LookMode::Polished,
            _ if args.iter().any(|a| a == "--shot") => LookMode::Browser,
            _ => LookMode::Polished,
        }
    }

    /// The lights for this look.
    pub fn rig(self) -> Rig {
        if self==LookMode::Polished && crate::style::current()==crate::style::Style::Pop && crate::backyard_finish::enabled() {
            return Rig {sky:0xc1d6ee,ground:0xb0b8a5,hemi:0.90,sun:0xffe3bc,sun_intensity:0.87,
                grade:Grade{saturation:0.97,warmth:0.009,contrast:1.008,vignette:0.025}};
        }
        match self {
            LookMode::Browser => Rig {
                sky: SKY,
                ground: GROUND,
                hemi: HEMI_INTENSITY,
                sun: SUN,
                sun_intensity: SUN_INTENSITY,
                grade: Grade::NONE,
            },
            // warm hard sun, cooler and a little dimmer sky fill, dry dusty ground bounce
            LookMode::Polished => match crate::style::current() {
                // Pop: warm afternoon key with cool fill. Keep sky channels above ground
                // channels so the hemisphere approximation never creates negative light.
                crate::style::Style::Pop => Rig {
                    sky: 0xb5d0f5,
                    ground: 0xa4b2a6,
                    hemi: 0.98,
                    sun: 0xffd9ad,
                    sun_intensity: 0.90,
                    grade: Grade { saturation: 1.12, warmth: 0.008, contrast: 1.015, vignette: 0.015 },
                },
                // clay: a strong, low, golden sun with a cool blue shade and warm bounce light
                crate::style::Style::Clay => Rig {
                    sky: 0x9db4e0,
                    ground: 0xb8864c,
                    hemi: 0.36,
                    sun: 0xffb260,
                    sun_intensity: 1.5,
                    grade: Grade { saturation: 1.0, warmth: 0.13, contrast: 1.14, vignette: 0.45 },
                },
                crate::style::Style::Current => Rig {
                sky: 0xbfd6f2,
                ground: 0x8a7a48,
                hemi: 0.50,
                sun: 0xffe3b0,
                sun_intensity: 1.0,
                grade: Grade {
                    saturation: 1.08,
                    warmth: 0.05,
                    contrast: 1.07,
                    vignette: 0.28,
                },
                },
            },
        }
    }
}

/// Everything that differs between the looks.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub sky: u32,
    pub ground: u32,
    pub hemi: f32,
    pub sun: u32,
    pub sun_intensity: f32,
    pub grade: Grade,
}

/// The finishing touches the display shader puts on the picture.
#[derive(Clone, Copy, Debug)]
pub struct Grade {
    pub saturation: f32,
    pub warmth: f32,
    pub contrast: f32,
    pub vignette: f32,
}

impl Grade {
    pub const NONE: Grade = Grade {
        saturation: 1.0,
        warmth: 0.0,
        contrast: 1.0,
        vignette: 0.0,
    };
}

/// The browser game's lights.
pub const SKY: u32 = 0xe6f6ff;
pub const GROUND: u32 = 0x4f6e30;
pub const HEMI_INTENSITY: f32 = 0.62;
pub const SUN: u32 = 0xfff0d2;
pub const SUN_INTENSITY: f32 = 0.88;
/// Where the sun is.
pub const SUN_AT: Vec3 = Vec3::new(24.0, 40.0, 20.0);

/// Bevy's lighting comes out a little different from three's for the same numbers. These
/// were measured with the white-ball test (`--calib`, `rust/tools/fit_light.py`) and bring
/// each light to what the browser game shows.
pub const AMBIENT_FIX: f32 = 2.22;
pub const UP_FIX: f32 = 1.03;
pub const SUN_FIX: f32 = 1.0;

/// What one unit of "browser light" is worth in Bevy's own units (the camera's exposure undone).
pub fn unit() -> f32 {
    1.0 / Exposure::default().exposure()
}

/// Illuminance for a directional light that gives the same plain `colour * n.l * intensity`
/// as a three.js directional light of that intensity.
pub fn lux(intensity: f32) -> f32 {
    intensity * std::f32::consts::PI * unit()
}

/// Undoes Bevy's final sRGB step, so the colour numbers come out as the browser game shows them.
/// Put it on the camera and add `FullscreenMaterialPlugin::<DisplayRaw>`.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
pub struct DisplayRaw {
    /// 1 = on, 0 = off (pass the picture through untouched).
    pub on: f32,
    pub saturation: f32,
    /// Warm (positive) or cool tint, around 0.05.
    pub warmth: f32,
    pub contrast: f32,
    /// How much the corners darken, 0 to 1.
    pub vignette: f32,
}

impl DisplayRaw {
    pub fn on() -> Self {
        Self::with_grade(Grade::NONE)
    }

    pub fn with_grade(g: Grade) -> Self {
        DisplayRaw {
            on: 1.0,
            saturation: g.saturation,
            warmth: g.warmth,
            contrast: g.contrast,
            vignette: g.vignette,
        }
    }
}

impl FullscreenMaterial for DisplayRaw {
    fn fragment_shader() -> ShaderRef {
        "shaders/display_raw.wgsl".into()
    }
}

/// The camera parts that go with `DisplayRaw`. Not HDR on purpose: three clamps each colour to
/// 0..1 before see-through things are blended, and an ordinary 8-bit picture does the same.
pub fn camera_style(look: LookMode) -> (Tonemapping, Exposure, DisplayRaw) {
    (
        Tonemapping::None,
        Exposure::default(),
        DisplayRaw::with_grade(look.rig().grade),
    )
}

fn channels(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

/// Three's hemisphere light, as an ambient light for the camera plus a light from above.
/// For a surface facing along `n` three gives `ground + (sky - ground) * (0.5 + 0.5 * n.y)`.
/// We give the average everywhere and add half the difference from above, which is exact for
/// anything facing up or sideways (undersides come out a little bright).
pub fn hemisphere(look: LookMode) -> (AmbientLight, DirectionalLight, Transform) {
    hemisphere_from_rig(look.rig())
}

pub fn hemisphere_from_rig(r: Rig) -> (AmbientLight, DirectionalLight, Transform) {
    let (s, g) = (channels(r.sky), channels(r.ground));
    let avg = [0, 1, 2].map(|i| (s[i] + g[i]) / 2.0 * r.hemi);
    let up = [0, 1, 2].map(|i| (s[i] - g[i]) / 2.0 * r.hemi);
    let peak = up.iter().cloned().fold(0.0, f32::max);
    (
        AmbientLight {
            color: Color::linear_rgb(
                avg[0] / avg[0].max(avg[1]).max(avg[2]),
                avg[1] / avg[0].max(avg[1]).max(avg[2]),
                avg[2] / avg[0].max(avg[1]).max(avg[2]),
            ),
            brightness: avg[0].max(avg[1]).max(avg[2]) * unit() * AMBIENT_FIX,
            ..default()
        },
        DirectionalLight {
            color: Color::linear_rgb(up[0] / peak, up[1] / peak, up[2] / peak),
            illuminance: lux(peak) * UP_FIX,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 1.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
    )
}

/// The sun, with shadows.
pub fn sun(look: LookMode) -> (DirectionalLight, Transform) {
    let r = look.rig();
    (
        DirectionalLight {
            color: hex(r.sun),
            illuminance: lux(r.sun_intensity) * SUN_FIX,
            shadow_maps_enabled: true,
            ..default()
        },
        // clay: a lower sun, so shadows are long and the light rakes across the surfaces
        Transform::from_translation(if look == LookMode::Polished && crate::style::current() == crate::style::Style::Pop {
            Vec3::new(SUN_AT.x, SUN_AT.y * 0.78, SUN_AT.z)
        } else if crate::style::current() != crate::style::Style::Current {
            Vec3::new(SUN_AT.x, SUN_AT.y * 0.62, SUN_AT.z)
        } else {
            SUN_AT
        })
        .looking_at(Vec3::ZERO, Vec3::Y),
    )
}

/// How the sun's shadow map is shared out by distance (A2.5). The default spends a lot of the map
/// on far away things; here the first slice stops at 8 m, so shadows around the player are
/// crisp, and the last slice reaches 110 m so shadows of the far trees and houses still land.
pub fn sun_cascades() -> bevy::light::CascadeShadowConfig {
    bevy::light::CascadeShadowConfigBuilder {
        num_cascades: 4,
        minimum_distance: 0.1,
        maximum_distance: 110.0,
        first_cascade_far_bound: 8.0,
        overlap_proportion: 0.3,
    }
    .build()
}

/// Whether the polished look's screen effects (ambient occlusion, bloom, SMAA) are on. They are
/// on by default in the polished look; `--fx off` switches them off (to compare, or on a slow
/// computer).
pub fn post_fx_wanted(look: LookMode, args: &[String]) -> bool {
    look == LookMode::Polished && effects_enabled(args)
}

pub fn effects_enabled(args: &[String]) -> bool {
    !args
        .iter()
        .position(|a| a == "--fx")
        .and_then(|i| args.get(i + 1))
        .is_some_and(|v| v == "off")
}

/// The screen effects of the polished look (step 2c):
///  * screen-space ambient occlusion: darkens the sky/ambient light in creases and where things
///    meet the ground, so props and blobs sit into the lawn instead of floating on it;
///  * SMAA, because ambient occlusion cannot be used with the 4x multi-sampling.
pub fn post_fx() -> impl Bundle {
    use bevy::anti_alias::smaa::Smaa;
    use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
    // No bloom: whenever something shiny caught the sun for a frame its glow spread across the
    // whole sky, which made the sky flicker (Marcus, 5 Oct 2026).
    (
        Msaa::Off,
        Smaa::default(),
        bevy::light::ShadowFilteringMethod::Gaussian,
        ScreenSpaceAmbientOcclusion {
            quality_level: if crate::browser_quality::balanced() {
                ScreenSpaceAmbientOcclusionQualityLevel::Medium
            } else {
                ScreenSpaceAmbientOcclusionQualityLevel::High
            },
            constant_object_thickness: 0.25,
        },
    )
}

/// A texture-free sky gradient for the polished Pop lighting. A single unlit draw,
/// no shadows or reflections; keep it centred on the eye so walking never reaches it.
#[derive(Component)]
pub struct AfternoonSky(bool);

pub fn spawn_afternoon_sky(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    dusk: bool,
) {
    use bevy::mesh::VertexAttributeValues;
    let mut mesh = if dusk {
        Sphere::new(180.0).mesh().uv(128, 80)
    } else {
        Sphere::new(180.0).mesh().uv(48, 24)
    };
    if let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        let colours: Vec<[f32; 4]> = positions.iter().map(|p| {
            let height = (p[1] / 180.0).max(0.0);
            if dusk {
                let azimuth = p[0].atan2(p[2]);
                let horizon = Vec3::new(0.56, 0.48, 0.58);
                let zenith = Vec3::new(0.19, 0.26, 0.43);
                let base = horizon.lerp(zenith, (height / 0.66).clamp(0., 1.).powf(0.54));
                // Thin, broken cloud bands retain the last pink light along their lower edges.
                let drift = (azimuth * 5. + 1.2).sin() * 0.34
                    + (azimuth * 9. - 0.6).cos() * 0.18;
                let (band, slope) = (height * 57. + drift + (azimuth * 3.).sin() * 0.45).sin_cos();
                let gaps = (0.63 + (azimuth * 7. + height * 22.).cos() * 0.23
                    + (azimuth * 13. - height * 31.).sin() * 0.17).clamp(0., 1.);
                let height_fade = (1. - ((height - 0.19) / 0.23).abs()).max(0.);
                let band = band.max(0.);
                let cloud = band.powf(2.5) * gaps * height_fade;
                let edge = band * (1. - band) * slope.max(0.) * gaps * height_fade;
                let c = base.lerp(Vec3::new(0.26, 0.29, 0.43), cloud * 0.61)
                    .lerp(Vec3::new(0.80, 0.48, 0.54), edge * 1.7);
                return [c.x, c.y, c.z, 1.];
            }
            let t = (height / 0.7).clamp(0.0, 1.0).powf(if crate::backyard_finish::enabled(){0.85}else{0.5});
            let horizon = if crate::backyard_finish::enabled(){crate::backyard_finish::SKY_HORIZON}else{Vec3::new(0.73, 0.86, 0.94)};
            let zenith = if crate::backyard_finish::enabled(){crate::backyard_finish::SKY_ZENITH}else{Vec3::new(0.24, 0.47, 0.76)};
            let direction=Vec3::from(*p).normalize();
            let toward_sun=direction.dot(Vec3::new(24.0,20.8,20.0).normalize()).max(0.0);
            let haze=toward_sun.powf(8.0)*0.085;
            let c = horizon.lerp(zenith, t).lerp(Vec3::new(1.0,0.89,0.69),haze);
            [c.x, c.y, c.z, 1.0]
        }).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    }
    commands.spawn((
        AfternoonSky(dusk),
        if dusk { Visibility::Hidden } else { Visibility::Inherited },
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            fog_enabled: false,
            cull_mode: Some(bevy::render::render_resource::Face::Front),
            ..default()
        })),
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
        Transform::default(),
    ));
}

pub fn follow_sky(
    camera: Query<&Transform, (With<crate::player::EyeCamera>, Without<AfternoonSky>)>,
    screen: Res<crate::menu::Screen>,
    settings: Res<crate::menu::Settings>,
    game: Res<crate::game::Game>,
    mut sky: Query<(&AfternoonSky, &mut Transform, &mut Visibility)>,
    mut clouds: Query<&mut Visibility, (With<crate::yard_scene::Cloud>, Without<AfternoonSky>)>,
) {
    if let Ok(camera) = camera.single() {
        let dusk = crate::servo_finish::dusk_active(*screen, &settings, &game);
        let mut has_dusk_sky = false;
        for (palette, mut transform, mut visible) in &mut sky {
            transform.translation = camera.translation;
            *visible = if palette.0 == dusk { Visibility::Inherited } else { Visibility::Hidden };
            has_dusk_sky |= palette.0;
        }
        let cloud_visibility = if dusk && has_dusk_sky { Visibility::Hidden } else { Visibility::Inherited };
        for mut visible in &mut clouds {
            if *visible != cloud_visibility { *visible = cloud_visibility; }
        }
    }
}

/// A weak cool light from the opposite side of the sun (polished look): a rim light that
/// separates things from the lawn without flattening the sun's shadows.
pub fn rim_light() -> (DirectionalLight, Transform) {
    (
        DirectionalLight {
            color: hex(0x9cc4ff),
            illuminance: lux(0.20),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-24.0, 14.0, -20.0).looking_at(Vec3::ZERO, Vec3::Y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lux_is_proportional_to_the_browser_intensity() {
        assert!((lux(0.88) / lux(0.44) - 2.0).abs() < 1e-5);
        assert!(lux(0.88) > 1000.0);
    }

    #[test]
    fn hemisphere_averages_sky_and_ground() {
        let (amb, up, _) = hemisphere(LookMode::Browser);
        // green is the brightest channel of the pair: (0xf6 + 0x6e) / 2, at 62%
        let green = ((0xf6 as f32 + 0x6e as f32) / 2.0 / 255.0) * HEMI_INTENSITY;
        let brightest = amb.brightness / unit() / AMBIENT_FIX;
        assert!((brightest - green).abs() < 1e-4, "{brightest} vs {green}");
        assert!(!up.shadow_maps_enabled);
    }

    #[test]
    fn sun_matches_the_browser_numbers() {
        assert_eq!(SUN_AT, Vec3::new(24.0, 40.0, 20.0));
        assert_eq!(SUN, 0xfff0d2);
        assert_eq!(SUN_INTENSITY, 0.88);
    }
}
