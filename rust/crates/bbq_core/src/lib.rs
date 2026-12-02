//! Australian BBQ game rules: pure Rust, no engine, no graphics, no clock.
//!
//! Every number here comes from `BEHAVIOUR_SPEC.md` (itself taken from the
//! JavaScript game, version 0.23.1, with the Heist scoring fix from 0.23.2).
//! The section numbers in the comments point at that file.

pub mod finish;
pub mod appearance;
pub mod bots;
pub mod carry;
pub mod character;
pub mod chest;
pub mod dazza;
pub mod dazza_brain;
pub mod drinks;
pub mod drunk_state;
pub mod emotes;
pub mod flight;
pub mod hands;
pub mod heist;
pub mod heist_rooms;
pub mod passage;
pub mod hitting;
pub mod items;
pub mod itemworld;
pub mod looks;
pub mod looks_yard;
pub mod matchflow;
pub mod melee;
pub mod gamepad;
pub mod movement;
pub mod net;
pub mod net_act;
pub mod net_world;
pub mod pose;
pub mod feel;
pub mod rng;
pub mod scoring;
pub mod sim;
pub mod smoko;
pub mod stun;
pub mod teams;
pub mod vec;
pub mod yard;
pub mod bush_servo;

/// Who someone is. Players and bots share one id space.
pub type PlayerId = u32;

/// Yard half-sizes in metres (spec section 1).
pub const YARD_HALF_X: f32 = 40.0;
pub const YARD_HALF_Z: f32 = 29.0;

/// The game mode picked in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    FreeForAll,
    Teams,
    Heist,
    Smoko,
    Race,
}

pub mod magpie;

pub mod reconcile;
