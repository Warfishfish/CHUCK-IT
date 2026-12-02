//! Phase 7: Teddy Heist in the game. Teddies in each base with a team flag, stealing, sending
//! strays home, banking for 150, dropping a teddy when you're knocked about, strays that leave
//! the yard going home, the bots' objective goals, and the arena and big scoreboard on screen.
//! The rules themselves are in `bbq_core::heist`.

use bbq_core::flight::{ItemId, ItemState};
use bbq_core::hands::{Picker, can_pick_up};
use bbq_core::heist::{self, Bank, Stray, Touch, Who};
use bbq_core::items::ItemKind;
use bbq_core::teams::Team;
use bbq_core::vec::V3;
use bbq_core::yard::Yard;
use bbq_core::{GameMode, PlayerId, YARD_HALF_X, YARD_HALF_Z};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::Game;
use crate::models::{ModelCache, hex};
use crate::player::{PLAYER_ID, Player};
use crate::yard_scene::YardRes;

/// The Heist round in progress.
pub struct HeistState {
    pub teams: usize,
    pub variant: usize,
    pub bank: Bank,
}

/// A team's number on a teddy (`Item::team`): Red 0, Blue 1, Green 2, Yellow 3.
pub fn team_index(t: Team) -> Option<u8> {
    heist::TEAM_KEYS
        .iter()
        .position(|k| *k == t)
        .map(|i| i as u8)
}

pub fn team_of_index(i: u8) -> Option<Team> {
    heist::TEAM_KEYS.get(i as usize).copied()
}

/// Put a teddy in every base: 2 to start, more with bigger teams (`teddy_count`).
pub fn start(g: &mut Game, yard: &Yard) {
    let teams = yard.heist.unwrap_or(2);
    let keys = heist::team_keys(teams);
    g.heist = Some(HeistState {
        teams,
        variant: yard.heist_variant,
        bank: Bank::new(keys),
    });
    crate::heist_quest::start(g);
    let n = heist::teddy_count(g.dummies.len() + 1, teams);
    let layout = heist::layout_for(teams, yard.heist_variant);
    for (def, team) in layout.into_iter().zip(keys) {
        for i in 0..n {
            let (x, z) = heist::teddy_spot(def, i).unwrap_or_else(|| {
                (
                    def.x + g.rng.range(-1.4, 1.4),
                    def.z + g.rng.range(-1.4, 1.4),
                )
            });
            let id = g.world.spawn(ItemKind::Teddy, x, z, true, &mut g.rng);
            if let Some(it) = g.world.items.get_mut(&id) {
                it.team = team_index(*team);
            }
        }
    }
}

fn base_centre(teams: usize, variant: usize, t: Team) -> Option<V3> {
    heist::base_of_variant(teams, variant, t).map(|b| V3::new(b.x, 0.0, b.z))
}

/// Send a loose teddy back to its base, tossing it in from above.
pub fn return_teddy(g: &mut Game, id: ItemId) {
    let Some(h) = &g.heist else {
        return;
    };
    let (teams, variant) = (h.teams, h.variant);
    let Some(it) = g.world.items.get(&id) else {
        return;
    };
    let Some(team) = it.team.and_then(team_of_index) else {
        return;
    };
    let Some(c) = base_centre(teams, variant, team) else {
        return;
    };
    // already home: nothing to do
    if it.state == ItemState::Ground && it.pos.horiz_dist(c) < heist::HOME_RADIUS {
        return;
    }
    // whoever had it loses it
    if let Some(holder) = it.holder {
        if holder == PLAYER_ID {
            g.slots.remove(id);
        } else if let Some(d) = g.dummies.iter_mut().find(|d| d.id == holder) {
            d.bot.slots.remove(id);
        }
    }
    let (dx, dz) = (g.rng.range(-1.2, 1.2), g.rng.range(-1.2, 1.2));
    let (vx, vz) = (g.rng.range(-1.0, 1.0), g.rng.range(-1.0, 1.0));
    if let Some(it) = g.world.items.get_mut(&id) {
        it.holder = None;
        it.state = ItemState::Flying;
        it.live = false;
        it.thrower = None;
        it.pos = V3::new(c.x + dx, 2.2, c.z + dz);
        it.vel = V3::new(vx, 2.5, vz);
    }
    g.say(format!(
        "A stray {} teddy scurried back to base",
        team.name()
    ));
}

/// What walking over a ground item should do for `who`: pick it up, or (for a Heist teddy)
/// steal it, send your own home, or ignore it. Returns the item to give them, if any.
#[allow(clippy::too_many_arguments)]
pub fn try_pickup(
    g: &mut Game,
    who: PlayerId,
    pos: V3,
    held: usize,
    stunned: bool,
    is_bot: bool,
) -> Option<ItemId> {
    let now = g.now;
    let picker = Picker {
        id: who,
        pos,
        held,
        stunned,
        frozen: false,
        is_bot,
    };
    let mut cands: Vec<(ItemId, f32)> = g
        .world
        .items
        .values()
        .filter(|it| can_pick_up(&picker, it, now))
        .map(|it| (it.id, it.pos.horiz_dist(pos)))
        .collect();
    cands.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (id, _) in cands {
        let team = g.world.items.get(&id).and_then(|it| it.team);
        let Some(ti) = team else {
            return Some(id);
        };
        let (Some(h), Some(mine), Some(theirs)) =
            (g.heist.as_ref(), g.teams.get(who), team_of_index(ti))
        else {
            return Some(id);
        };
        let home = base_centre(h.teams, h.variant, theirs).unwrap_or(V3::ZERO);
        let d = g.world.items[&id].pos.horiz_dist(home);
        match heist::touch_teddy(mine, theirs, d) {
            Touch::Steal => return Some(id),
            Touch::SendHome => {
                return_teddy(g, id);
                return None;
            }
            Touch::Nothing => continue,
        }
    }
    None
}

/// Make a stray that left the yard come home (call with the ids that were removed).
pub fn teddies_left(g: &mut Game, snapshot: &[(ItemId, u8)], removed: &[ItemId]) {
    let Some(h) = &g.heist else {
        return;
    };
    let (teams, variant) = (h.teams, h.variant);
    for (id, ti) in snapshot {
        if !removed.contains(id) {
            continue;
        }
        let Some(team) = team_of_index(*ti) else {
            continue;
        };
        let Some(c) = base_centre(teams, variant, team) else {
            continue;
        };
        let new = g.world.spawn(ItemKind::Teddy, c.x, c.z, false, &mut g.rng);
        let (dx, dz) = (g.rng.range(-1.2, 1.2), g.rng.range(-1.2, 1.2));
        if let Some(it) = g.world.items.get_mut(&new) {
            it.team = Some(*ti);
            it.pos = V3::new(c.x + dx, 2.2, c.z + dz);
            it.state = ItemState::Flying;
        }
        g.say(format!(
            "A {} teddy went over the wall and came back",
            team.name()
        ));
    }
}

/// The team teddies now, with their teams (so a removal can be spotted afterwards).
pub fn team_teddies(g: &Game) -> Vec<(ItemId, u8)> {
    g.world
        .items
        .values()
        .filter_map(|it| it.team.map(|t| (it.id, t)))
        .collect()
}

/// Objective carriers trade speed for a protected route underground.
pub fn tunnel_pace(underground: bool, slots: &bbq_core::hands::Slots, world: &bbq_core::itemworld::ItemWorld) -> f32 {
    if underground && slots.ids().iter()
        .any(|id| world.items.get(id).is_some_and(|item| item.team.is_some()))
    {
        bbq_core::passage::TEDDY_SPEED
    } else {
        1.0
    }
}

/// Bank stolen teddies, and drop them when knocked about. Every fixed step.
pub fn step(g: &mut Game, p: &Player) {
    if !g.rules.in_play() {return;}
    let Some((teams, variant)) = g.heist.as_ref().map(|h| (h.teams, h.variant)) else {
        return;
    };
    let ids: Vec<PlayerId> = std::iter::once(PLAYER_ID)
        .chain(g.dummies.iter().map(|d| d.id))
        .collect();
    for id in ids {
        let (pos, stunned, down) = if id == PLAYER_ID {
            (
                V3::new(p.mover.x, p.mover.y, p.mover.z),
                g.me.body.stun > 0.0,
                g.me.body.is_down(),
            )
        } else if let Some(d) = g.dummies.iter().find(|d| d.id == id) {
            (
                V3::new(d.mover.x, d.mover.y, d.mover.z),
                d.body.stun > 0.0,
                d.body.is_down(),
            )
        } else {
            continue;
        };
        let held: Vec<ItemId> = if id == PLAYER_ID {
            g.slots.ids().to_vec()
        } else {
            g.dummies
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.bot.slots.ids().to_vec())
                .unwrap_or_default()
        };
        let Some(mine) = g.teams.get(id) else {
            continue;
        };
        for item in held {
            let Some(ti) = g.world.items.get(&item).and_then(|it| it.team) else {
                continue;
            };
            let Some(theirs) = team_of_index(ti) else {
                continue;
            };
            // knocked or stunned: it drops where you stand
            if stunned || down {
                drop_held(g, id, item, pos);
                continue;
            }
            let Some(home) = base_centre(teams, variant, mine) else {
                continue;
            };
            if pos.y>=-0.1 && heist::can_bank(mine, theirs, pos.horiz_dist(home), stunned, down) {
                bank(g, p, id, item, mine);
            }
        }
    }
}

fn drop_held(g: &mut Game, who: PlayerId, item: ItemId, pos: V3) {
    if who == PLAYER_ID {
        g.slots.remove(item);
    } else if let Some(d) = g.dummies.iter_mut().find(|d| d.id == who) {
        d.bot.slots.remove(item);
    }
    let (ox, oz) = (g.rng.range(-0.5, 0.5), g.rng.range(-0.5, 0.5));
    let (vx, vz) = (g.rng.range(-1.0, 1.0), g.rng.range(-1.0, 1.0));
    if let Some(it) = g.world.items.get_mut(&item) {
        it.state = ItemState::Flying;
        it.holder = None;
        it.thrower = None;
        it.live = false;
        it.pos = V3::new(pos.x + ox, pos.y + 0.8, pos.z + oz);
        it.vel = V3::new(vx, 2.0, vz);
    }
}

fn bank(g: &mut Game, p: &Player, who: PlayerId, item: ItemId, mine: Team) {
    if who == PLAYER_ID {
        g.slots.remove(item);
    } else if let Some(d) = g.dummies.iter_mut().find(|d| d.id == who) {
        d.bot.slots.remove(item);
    }
    g.world.remove(item);
    let count = g
        .heist
        .as_mut()
        .map(|h| h.bank.add(mine))
        .unwrap_or_default();
    if let Some(at) = crate::smoko_mode::pos(g, p, who) {
        g.fx(crate::fx::FxKind::HeistBank, at);
    }
    let pts = g.board.bank(&g.rules, who);
    let name = crate::round::name_of(g, who);
    g.say(format!(
        "{name} banked a teddy for the {} team! ({count} so far, +{pts})",
        mine.name()
    ));
    if who == PLAYER_ID {
        g.popup(format!("BANKED! +{pts}"), true);
    }
}

/// `Red 2 | Blue 1` with the points.
pub fn tally_text(h: &HeistState) -> String {
    heist::team_keys(h.teams)
        .iter()
        .map(|t| {
            format!(
                "{} {} ({} pts)",
                t.name(),
                h.bank.get(*t),
                h.bank.points(*t)
            )
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

// ------------------------------------------------------------------ the bots' objective

/// The goal for the bot in dummy slot `i`, and whether it is carrying a stolen teddy.
pub fn goal_for_bot(g: &mut Game, p: &Player, i: usize, yard: &bbq_core::yard::Yard) -> (Option<V3>, bool) {
    let Some((teams, variant)) = g.heist.as_ref().map(|h| (h.teams, h.variant)) else {
        return (None, false);
    };
    let id = g.dummies[i].id;
    let Some(my_team) = g.teams.get(id) else {
        return (None, false);
    };
    let carrying_of = |g: &Game, held: &[ItemId]| -> Vec<Team> {
        held.iter()
            .filter_map(|h| {
                g.world
                    .items
                    .get(h)
                    .and_then(|it| it.team)
                    .and_then(team_of_index)
            })
            .collect()
    };
    let mut people = Vec::new();
    people.push(Who {
        id: PLAYER_ID,
        // The human is a real objective for defending bots. Treating them as if they stood at
        // the origin sent defenders to the wrong maze branch whenever a teddy was stolen.
        pos: V3::new(p.mover.x, p.mover.y, p.mover.z),
        team: g.teams.get(PLAYER_ID).unwrap_or(Team::Wildcard),
        is_bot: false,
        carrying: carrying_of(g, g.slots.ids()),
    });
    for d in &g.dummies {
        people.push(Who {
            id: d.id,
            pos: V3::new(d.mover.x, d.mover.y, d.mover.z),
            team: g.teams.get(d.id).unwrap_or(Team::Wildcard),
            is_bot: d.remote.is_none(),
            carrying: carrying_of(g, d.bot.slots.ids()),
        });
    }
    let strays: Vec<Stray> = g
        .world
        .items
        .values()
        .filter_map(|it| {
            it.team.and_then(team_of_index).map(|t| Stray {
                team: t,
                pos: it.pos,
                on_ground: it.state == ItemState::Ground,
            })
        })
        .collect();
    let me = people[i + 1].clone();
    let can_see = |from: V3, to: V3| {
        (from.y - to.y).abs() < 2.0 && from.horiz_dist(to) < 22.0
            && bbq_core::bots::line_of_sight(yard, from, to)
    };
    // Only the nearest available teammate with a clear sightline handles a carrier.
    // Raiders already carrying a teddy stay committed to banking it.
    let observed: Vec<_> = people.iter().filter(|who| {
        if who.team == me.team { return true; }
        if !who.carrying.contains(&me.team) || !can_see(me.pos, who.pos) { return false; }
        let distance = me.pos.horiz_dist(who.pos);
        !people.iter().any(|mate| mate.id != id && mate.team == me.team && mate.is_bot
            && mate.carrying.is_empty()
            && (mate.pos.horiz_dist(who.pos), mate.id) < (distance, id)
            && can_see(mate.pos, who.pos))
    }).cloned().collect();
    let carrying_stolen = me.carrying.iter().any(|t| *t != my_team);
    let hands_free = g.dummies[i].bot.slots.len() < 2;
    let goal = heist::bot_goal_variant(&me, hands_free, teams, variant, &observed, &strays);
    (goal, carrying_stolen)
}

// ------------------------------------------------------------------ the arena on screen

pub struct HeistViewPlugin;

impl Plugin for HeistViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sync_heist_props, update_board, animate_panels, animate_hatch, animate_tunnel_seeps, crate::heist_quest::draw_bubble));
    }
}

#[derive(Component)]
struct HeistProp;

#[derive(Component)]
struct SlidingPanel(usize);

fn animate_panels(yard: Res<YardRes>, mut panels: Query<(&SlidingPanel, &mut Transform)>) {
    if yard.0.heist.is_none() { return; }
    for (index, mut transform) in &mut panels {
        let wall = yard.0.colliders[yard.0.panel_start + index.0];
        let x = (wall.x0 + wall.x1) * 0.5;
        if transform.translation.x != x {
            transform.translation.x = x;
        }
    }
}

#[derive(Component)]
struct Hatch;
fn animate_hatch(yard:Res<YardRes>,mut lids:Query<&mut Transform,With<Hatch>>){
    for mut lid in &mut lids {
        lid.translation.x=bbq_core::passage::HATCH.x+if yard.0.hatch_open {3.1}else{0.0};
    }
}
#[derive(Component)]
struct TunnelSeep {
    floor: Vec3,
    offset: f32,
    ripple: bool,
}

fn animate_tunnel_seeps(
    time: Res<Time>,
    player: Res<Player>,
    mut seeps: Query<(&TunnelSeep, &mut Transform, &mut Visibility)>,
) {
    let here = Vec3::new(player.mover.x, player.mover.y, player.mover.z);
    for (seep, mut transform, mut visible) in &mut seeps {
        let age = (time.elapsed_secs() + seep.offset) % 3.8;
        let close = here.y < -0.65 && (here - seep.floor).length_squared() < 30.0 * 30.0;
        let shown = if seep.ripple {
            let spread = ((age - 0.78) / 0.49).clamp(0.0, 1.0);
            transform.scale = Vec3::splat(0.14 + 0.86 * spread);
            (0.78..1.27).contains(&age)
        } else {
            transform.translation.y = seep.floor.y + 0.035 + 3.43 * (1.0 - (age / 0.78).powi(2));
            age < 0.78
        };
        *visible = if close && shown { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn sync_heist_props(
    mut commands: Commands,
    yard: Res<YardRes>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<HeistProp>>,
    mut shown: Local<Option<(Option<usize>, usize)>>,
) {
    let want = yard.0.heist;
    let variant = yard.0.heist_variant;
    if *shown == Some((want, variant)) {
        return;
    }
    *shown = Some((want, variant));
    for e in &old {
        commands.entity(e).despawn();
    }
    let Some(teams) = want else {
        return;
    };
    let at=bbq_core::passage::HATCH;
    commands.spawn((Mesh3d(meshes.add(Cuboid::new(3.0,0.10,3.0))),MeshMaterial3d(mats.add(StandardMaterial{
        base_color:hex(0xb89142),perceptual_roughness:0.8,..default()
    })),Transform::from_xyz(at.x,0.07,at.z),HeistProp,Hatch));
    let rooms = bbq_core::heist_rooms::rooms(teams);
    // Local light positions follow room rotation across the three maze layouts.
    for (index, origin, target, color, intensity, range, angle) in [
        (0, [-2.14, 1.96, -2.65], [-0.82, 0.98, -2.73], 0xffbf74, 490., 3.8, 0.77),
        (0, [-2.3, 4.1, 1.2], [0.3, 0.1, -1.9], 0xffd49c, 10800., 8.0, 0.68),
        (1, [-2.65, 4.25, 1.4], [0.6, 0.35, -2.1], 0xffcb91, 9000., 8.5, 0.68),
        (1, [-1.81, 1.65, -2.60], [-1.24, 1.0, -2.66], 0xffd58f, 120., 1.65, 0.66),
        (2, [2.0, 3.65, 0.65], [0., 0.4, -2.4], 0x9ae8e3, 6500., 7.0, 0.67),
        (3, [-2.10, 1.78, -3.10], [-1.55, 0.92, -2.36], 0xb7d6ff, 320., 2.65, 0.72),
        (3, [2.10, 1.78, -3.10], [1.55, 0.92, -2.36], 0xb7d6ff, 320., 2.65, 0.72),
        (3, [-2.25, 3.75, 0.8], [0.65, 0.4, -1.6], 0xc7d8ff, 6800., 7.5, 0.65),
    ] {
        let point = |[x, y, z]: [f32; 3]| {
            let p = rooms[index].at(x, z);
            Vec3::new(p.x, y, p.z)
        };
        commands.spawn((
            SpotLight {
                color: hex(color),
                intensity,
                range,
                inner_angle: angle * 0.45,
                outer_angle: angle,
                ..default()
            },
            Transform::from_translation(point(origin)).looking_at(point(target), Vec3::Y),
            HeistProp,
        ));
    }
    let panel = bbq_core::looks_yard::sliding_panel();
    for (i, room) in rooms.into_iter().enumerate() {
        let wall = room.panel(yard.0.panels[i]);
        let at = Transform::from_xyz((wall.x0 + wall.x1) * 0.5, 0., (wall.z0 + wall.z1) * 0.5);
        let entity = cache.spawn_parts(&mut commands, &panel, &mut meshes, &mut mats, at);
        commands.entity(entity).insert((HeistProp, SlidingPanel(i)));
    }
    let parts = bbq_core::looks_yard::heist_look_variant(teams, variant);
    let root = cache.spawn_parts(
        &mut commands,
        &parts,
        &mut meshes,
        &mut mats,
        Transform::default(),
    );
    commands.entity(root).insert(HeistProp);
    let drip = meshes.add(Sphere::new(0.041));
    let ripple = meshes.add(Annulus::new(0.269, 0.28));
    let water = mats.add(StandardMaterial {
        base_color: hex(0x89b5b2).with_alpha(0.53),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for (i, at) in bbq_core::looks_yard::tunnel_seeps(teams).enumerate() {
        let floor = Vec3::new(at.x, at.y, at.z);
        for (ring, mesh) in [(false, &drip), (true, &ripple)] {
            let transform = if ring {
                Transform::from_translation(floor + Vec3::Y * 0.032)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            } else {
                Transform::from_translation(floor).with_scale(Vec3::new(0.62, 1.7, 0.62))
            };
            commands.entity(root).with_child((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(water.clone()),
                bevy::light::NotShadowCaster,
                transform,
                Visibility::Hidden,
                TunnelSeep { floor, offset: i as f32 * 1.09, ripple: ring },
            ));
        }
    }

    // A simple emblem above each bank makes its home readable over the maze walls.
    // These are visual-only markers and sit above the playable base interior.
    for (base, team) in bbq_core::heist::layout_for(teams, variant)
        .into_iter()
        .zip(bbq_core::heist::team_keys(teams).iter().copied())
    {
        let (colour, emblem) = match team {
            bbq_core::teams::Team::Red => (0xe64b38, meshes.add(Cone::new(0.55, 1.0))),
            bbq_core::teams::Team::Blue => (0x3988e8, meshes.add(Cuboid::new(0.78, 0.78, 0.78))),
            bbq_core::teams::Team::Green => (0x42b76a, meshes.add(Sphere::new(0.48))),
            bbq_core::teams::Team::Yellow => (0xf2c744, meshes.add(Cylinder::new(0.48, 0.65))),
            bbq_core::teams::Team::Wildcard => (0xffffff, meshes.add(Cuboid::new(0.6, 0.6, 0.6))),
        };
        let emblem_mat = mats.add(StandardMaterial { base_color: hex(colour), unlit: true, ..default() });
        commands.spawn((Mesh3d(emblem), MeshMaterial3d(emblem_mat),
            Transform::from_xyz(base.x, 2.64, base.z), HeistProp));
    }
    // the big four-sided scoreboard floating over the middle: a dark cube with the picture of
    // the scores on each side (Text2d is not drawn by the 3D camera, so it is a small texture)
    let image = images.add(board_image(&HeistState { teams, variant, bank: Bank::new(heist::team_keys(teams)) }));
    commands.insert_resource(BoardImage(image.clone()));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(7.0, 7.0, 7.0))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: hex(0x14202b),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0.0, 11.0, 0.0),
        HeistProp,
    ));
    let face = mats.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image),
        unlit: true,
        ..default()
    });
    let quad = meshes.add(Rectangle::new(7.0, 7.0));
    for k in 0..4 {
        let yaw = k as f32 * std::f32::consts::FRAC_PI_2;
        let n = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        commands.spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(face.clone()),
            Transform::from_translation(n * 3.52 + Vec3::Y * 11.0)
                .with_rotation(Quat::from_rotation_y(yaw)),
            HeistProp,
        ));
    }

}

#[derive(Resource)]
struct BoardImage(Handle<Image>);

const BOARD_PX: usize = 128;

fn board_image(initial: &HeistState) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: BOARD_PX as u32,
            height: BOARD_PX as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        paint_board(initial),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

/// 3 by 5 pixel digits.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

fn put_px(d: &mut [u8], x: usize, y: usize, c: [u8; 3]) {
    if x < BOARD_PX && y < BOARD_PX {
        let i = (y * BOARD_PX + x) * 4;
        d[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
}

fn rect(d: &mut [u8], x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            put_px(d, xx, yy, c);
        }
    }
}

/// Draw a number with its left edge at `x` (or its right edge, when `right`).
fn number(d: &mut [u8], n: i32, x: usize, y: usize, scale: usize, right: bool) {
    let text = n.max(0).to_string();
    let w = text.len() * 4 * scale - scale;
    let mut x0 = if right { x.saturating_sub(w) } else { x };
    for ch in text.bytes() {
        let g = DIGITS[(ch - b'0') as usize];
        for (row, bits) in g.iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) != 0 {
                    rect(
                        d,
                        x0 + col * scale,
                        y + row * scale,
                        scale,
                        scale,
                        [255, 255, 255],
                    );
                }
            }
        }
        x0 += 4 * scale;
    }
}

fn paint_board(h: &HeistState) -> Vec<u8> {
    let mut d = vec![0u8; BOARD_PX * BOARD_PX * 4];
    rect(&mut d, 0, 0, BOARD_PX, BOARD_PX, [0x14, 0x20, 0x2b]);
    rect(&mut d, 0, 0, BOARD_PX, 3, [0xff, 0xd2, 0x3f]);
    rect(&mut d, 0, BOARD_PX - 3, BOARD_PX, 3, [0xff, 0xd2, 0x3f]);
    let keys = heist::team_keys(h.teams);
    let best = keys.iter().map(|t| h.bank.get(*t)).max().unwrap_or(0);
    let leaders = keys.iter().filter(|t| h.bank.get(**t) == best).count();
    let row_h = (112 / keys.len().max(1)).min(40);
    for (i, t) in keys.iter().enumerate() {
        let y = 8 + i * row_h;
        let c = bbq_core::looks_yard::team_colour(*t);
        let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
        rect(&mut d, 4, y, BOARD_PX - 8, row_h - 3, rgb);
        let n = h.bank.get(*t) as i32;
        let scale = if row_h >= 30 { 4 } else { 3 };
        number(&mut d, n, 10, y + 3, scale, false);
        number(
            &mut d,
            h.bank.points(*t),
            BOARD_PX - 10,
            y + row_h - 3 - 7 - 2,
            1,
            true,
        );
        // a gold bar under the leader
        if best > 0 && leaders == 1 && n as u32 == best {
            rect(
                &mut d,
                4,
                y + row_h - 5,
                BOARD_PX - 8,
                2,
                [0xff, 0xd2, 0x3f],
            );
        }
    }
    d
}

fn update_board(
    game: Res<Game>,
    board: Option<Res<BoardImage>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Vec<u32>>,
) {
    let (Some(h), Some(board)) = (&game.heist, board) else {
        return;
    };
    let sig: Vec<u32> = heist::team_keys(h.teams)
        .iter()
        .map(|t| h.bank.get(*t))
        .collect();
    if *last == sig && !board.is_changed()
        && images
            .get(&board.0)
            .is_some_and(|i| i.data.as_ref().is_some_and(|d| d[3] != 0))
    {
        return;
    }
    *last = sig;
    if let Some(mut img) = images.get_mut(&board.0) {
        img.data = Some(paint_board(h));
    }
}

#[allow(dead_code)]
fn unused(_: GameMode, _: f32, _: f32) {
    let _ = (YARD_HALF_X, YARD_HALF_Z);
}
