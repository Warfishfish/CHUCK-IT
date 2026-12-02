//! Rooms occupy cul-de-sacs only. Local +Z points out through the sliding wall.
use crate::{
    heist::ARENA_A,
    vec::V3,
    yard::{Collider, Kind, Yard},
};

pub const DOOR_X: f32 = -1.2;
pub const FRONT: f32 = 3.3;
pub const WIDTH: f32 = 2.8;
pub const HEIGHT: f32 = 3.2;
const OPEN_SECONDS: f32 = 0.42;
const CLOSE_SECONDS: f32 = 0.8;
const TRIGGER: f32 = 2.65;

#[derive(Clone, Copy)]
pub struct Room {
    pub x: f32,
    pub z: f32,
    pub facing: f32,
}

pub fn rooms(teams: usize) -> [Room; 4] {
    let cells = match teams {
        2 => [(4, 3, 1), (9, 4, 1), (6, 11, -1), (11, 12, -1)],
        3 => [(5, 6, -1), (14, 6, 1), (1, 9, -1), (10, 9, 1)],
        _ => [(3, 3, 1), (10, 2, 1), (5, 13, -1), (12, 12, -1)],
    };
    cells.map(|(x, z, facing)| Room {
        x: (x as f32 - 7.5) * ARENA_A / 8.,
        z: (z as f32 - 7.5) * ARENA_A / 8.,
        facing: facing as f32,
    })
}

impl Room {
    pub fn at(self, x: f32, z: f32) -> V3 {
        V3::new(self.x + x * self.facing, 0., self.z + z * self.facing)
    }
    fn solid(self, x: f32, z: f32, w: f32, d: f32, h: f32) -> Collider {
        let p = self.at(x, z);
        Collider::centred(p.x, p.z, w, d, h).of(Kind::HeistCrate)
    }
    pub fn fittings(self) -> [Collider; 5] {
        [
            self.solid(-3.125, FRONT, 1.05, 0.5, HEIGHT),
            self.solid(1.925, FRONT, 3.45, 0.5, HEIGHT),
            self.solid(0., -2.85, 4.8, 1.2, 1.85),
            self.solid(-2.92, -0.2, 1.0, 1.55, 1.15),
            self.solid(2.92, -0.2, 1.0, 1.55, 1.15),
        ]
    }
    pub fn panel(self, open: f32) -> Collider {
        self.solid(DOOR_X + open * WIDTH, FRONT, WIDTH, 0.24, HEIGHT)
    }
}

impl Yard {
    pub fn set_panels(&mut self, state: [f32; 4]) {
        let Some(teams) = self.heist else { return };
        if self.panels == state {
            return;
        }
        self.panels = state;
        for (i, room) in rooms(teams).into_iter().enumerate() {
            self.colliders[self.panel_start + i] = room.panel(state[i]);
        }
    }

    pub fn move_panels(&mut self, players: impl Iterator<Item = V3> + Clone, dt: f32) {
        let Some(teams) = self.heist else { return };
        let mut state = self.panels;
        for (i, room) in rooms(teams).into_iter().enumerate() {
            let door = room.at(DOOR_X, FRONT);
            // A wider hold zone keeps the panel off anyone crossing or backing out.
            let reach = TRIGGER + if state[i] > 0. { 0.45 } else { 0. };
            let near = players.clone().any(|p| {
                p.y >= -0.1 && (p.x - door.x).abs() < 1.95 && (p.z - door.z).abs() < reach
            });
            let speed = if near {
                1. / OPEN_SECONDS
            } else {
                -1. / CLOSE_SECONDS
            };
            state[i] = (state[i] + dt * speed).clamp(0., 1.);
        }
        self.set_panels(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_room_has_three_solid_sides_and_a_reversible_door() {
        for teams in 2..=4 {
            let mut y = Yard::heist(Default::default(), 0, teams);
            for room in rooms(teams) {
                for (x, z) in [(3.65, 0.), (-3.65, 0.), (0., -3.65), (DOOR_X, FRONT)] {
                    let p = room.at(x, z);
                    assert!(!y.heist_clear(p.x, p.z, 0.1));
                }
                for approach in [-2., 2.] {
                    let p = room.at(DOOR_X, FRONT + approach);
                    y.move_panels(std::iter::once(p), 0.5);
                    for step in -20..=20 {
                        let p = room.at(DOOR_X, FRONT + step as f32 * 0.1);
                        assert!(y.heist_clear(p.x, p.z, 0.6));
                    }
                    y.move_panels(std::iter::empty(), 1.);
                    assert_eq!(y.panels, [0.; 4]);
                }
            }
        }
    }
}

/// Cargo hugs long wall runs, outside the entrances, vault approaches and bases.
pub fn cargo_sites(teams: usize) -> Vec<Room> {
    let mut sites = Vec::new();
    for piece in crate::heist::arena(teams) {
        let c = piece.collider;
        if c.x1 - c.x0 < 14. || c.z1 - c.z0 > 0.4 || c.z0.abs() > 45. {
            continue;
        }
        let x = c.x0 + 3.65;
        let z = c.z1 + 0.65;
        if x.abs() > 45.
            || x.hypot(z) < 13.
            || rooms(teams)
                .iter()
                .any(|r| (r.x - x).abs() < 6. && (r.z - z).abs() < 8.)
            || crate::heist::vault_sites(teams)
                .iter()
                .any(|(a, b)| (a - x).abs() < 5. && (b - z).abs() < 6.)
        {
            continue;
        }
        sites.push(Room { x, z, facing: 1. });
    }
    sites
}

pub fn cargo_solids(site: Room) -> [Collider; 2] {
    [
        site.solid(-0.68, 0., 1.3, 1.15, 1.15),
        site.solid(0.68, 0., 1.3, 1.15, 1.8),
    ]
}
