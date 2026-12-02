//! Online play, step 9.4: the host's picture of the yard, and a guest drawing from it.
//!
//! The host turns its game into a `WorldSnap` (`build_world`) about 15 times a second. A guest's
//! game is a mirror (`Game::mirror`): it does not run the bots, the items or the rules, it
//! copies what the snapshot says (`apply_world`) and in between moves the things that were
//! moving so they do not jump at 15 Hz (`mirror_tick`). Your own blob is still moved by you.
//!
//! People are named by net ids on the wire (the host is 1, guests 2 and up, bots 100 and up) and
//! by local ids in each game (you are `PLAYER_ID`, others online are `REMOTE_ID_BASE` plus their
//! net id, bots 100 and up); `local_of_net` and `net_of_local` turn one into the other.

use std::collections::BTreeMap;

use bbq_core::GameMode;
use bbq_core::dazza::DazzaState;
use bbq_core::flight::{ITEM_GRAV, Item, ItemState};
use bbq_core::items::{DildoVariant, ItemKind};
use bbq_core::net_world::*;
use bbq_core::scoring::{Phase, PlayerStats, Rules};
use bbq_core::teams::Team;
use bbq_core::vec::V3;
use bbq_core::yard::{Features, Yard};

use crate::fx::{FxEvent, FxKind};
use crate::game::{Game, REMOTE_ID_BASE};
use crate::player::{PLAYER_ID, Player, Wanted};
use bbq_core::hands::{self, Press, Release, Situation};
use bbq_core::items::Melee;
use bbq_core::melee::{self, SlapEffect};
use bbq_core::net_act::{GuestAct, HitMsg, MAX_THROW_START};
use bbq_core::pose::SlapKind;

/// How often the host sends the world.
pub const WORLD_HZ: f32 = 15.0;

/// A person's id on this computer, from their number on the network. `my_net` is our own.
pub fn local_of_net(net: u32, my_net: u32) -> u32 {
    if net == my_net {
        PLAYER_ID
    } else if net >= 100 {
        net
    } else {
        REMOTE_ID_BASE + net
    }
}

/// The other way round.
pub fn net_of_local(local: u32, my_net: u32) -> u32 {
    if local == PLAYER_ID {
        my_net
    } else if local >= REMOTE_ID_BASE {
        local - REMOTE_ID_BASE
    } else {
        local
    }
}

fn team_code(t: Team) -> u8 {
    match t {
        Team::Red => 0,
        Team::Blue => 1,
        Team::Green => 2,
        Team::Yellow => 3,
        Team::Wildcard => 4,
    }
}

fn team_of_code(c: u8) -> Option<Team> {
    Some(match c {
        0 => Team::Red,
        1 => Team::Blue,
        2 => Team::Green,
        3 => Team::Yellow,
        4 => Team::Wildcard,
        _ => return None,
    })
}

pub fn kind_code(k: ItemKind) -> u8 {
    ItemKind::ALL.iter().position(|x| *x == k).unwrap_or(0) as u8
}

/// What hit someone, for the message telling them: the item's kind, plus 100 for a bottle of
/// spirits (it knocks harder).
pub fn hit_code(k: ItemKind, bottle: Option<bbq_core::items::Bottle>) -> u8 {
    kind_code(k) + if bottle == Some(bbq_core::items::Bottle::Spirit) { 100 } else { 0 }
}

/// The item's look on the network: a dildo's type, or (for the stubby) which bottle it is.
fn look_code(it: &Item) -> u8 {
    match (it.kind, it.variant, it.bottle) {
        (ItemKind::Dildo, Some(v), _) => DildoVariant::ALL.iter().position(|x| *x == v).unwrap_or(0) as u8,
        (ItemKind::Stubby, _, Some(b)) => b.code(),
        _ => 255,
    }
}

pub(crate) fn mode_code(m: GameMode) -> u8 {
    match m {
        GameMode::FreeForAll => 0,
        GameMode::Teams => 1,
        GameMode::Heist => 2,
        GameMode::Smoko => 3,
        GameMode::Race => 4,
    }
}

fn mode_of_code(c: u8) -> GameMode {
    match c {
        1 => GameMode::Teams,
        2 => GameMode::Heist,
        3 => GameMode::Smoko,
        4 => GameMode::Race,
        _ => GameMode::FreeForAll,
    }
}

/// The host's picture of the yard. `feed_after` is the game time of the last feed line already
/// sent; `fx` are the effects since the last snapshot.
pub fn build_world(g: &Game, yard: &Yard, seq: u32, feed_after: f32, fx: &[FxEvent]) -> WorldSnap {
    let me = PLAYER_ID; // the host is the one building this
    let net = |id: u32| net_of_local(id, me);
    let mut features = 0u8;
    for (on, bit) in [
        (yard.features.bar, FEAT_BAR),
        (yard.features.bbq, FEAT_BBQ),
        (yard.features.chest, FEAT_CHEST),
        (yard.features.smoko, FEAT_SMOKO),
        (g.options.adult, FEAT_ADULT),
        (g.rules.friendly_fire, FEAT_FRIENDLY_FIRE),
        (g.round.timed, FEAT_TIMED),
    ] {
        if on {
            features |= bit;
        }
    }
    let round = RoundSnap {
        phase: g.rules.phase.index(),
        mode: mode_code(g.rules.mode),
        features,
        time_left: g.round.time_left,
        round_no: g.round.mtch.no.min(255) as u8,
        match_len: g.round.mtch.len.min(255) as u8,
        chest_spot: yard.chest_spot.min(255) as u8,
        chest_stock: g.life.chest.stock.min(255) as u8,
        smoko_at: g.life.smoko_at,
        heist_teams: yard.heist.unwrap_or(0).min(255) as u8,
        heist_variant: if yard.heist.is_some() { yard.heist_variant.min(2) as u8 } else { 0 },
        banner: g.round.banner.clone(),
    };
    let items = g
        .world
        .items
        .values()
        .take(MAX_ITEMS)
        .map(|it| ItemSnap {
            id: it.id,
            kind: kind_code(it.kind),
            variant: look_code(it),
            state: match it.state {
                ItemState::Ground => STATE_GROUND,
                ItemState::Held => STATE_HELD,
                ItemState::Flying => STATE_FLYING,
            },
            holder: it.holder.map_or(0, net),
            pos: (it.pos.x, it.pos.y, it.pos.z),
            vel: (it.vel.x, it.vel.y, it.vel.z),
            ground_y: it.ground_y,
            team: it.team.unwrap_or(255),
            uses: it.uses.map_or(255, |u| u.min(254) as u8),
        })
        .collect();
    let bots = g
        .dummies
        .iter()
        .filter(|d| d.remote.is_none())
        .take(MAX_BOTS)
        .map(|d| {
            let mut flags = 0u16;
            for (on, bit) in [
                (d.mover.grounded, BOT_GROUNDED),
                (d.body.stun > 0.0, BOT_STUNNED),
                (d.body.is_down(), BOT_DOWN),
                (d.fallen, BOT_FALLEN),
                (d.bot.drunk.is_drinking(), BOT_DRINKING),
                (d.seat.is_some(), BOT_SEATED),
                (d.naughty_t > 0.0, BOT_NAUGHTY),
                (d.bot.winding, BOT_WINDING),
                (d.crown, BOT_CROWN),
                (d.smelly, BOT_SMELLY),
            ] {
                if on {
                    flags |= bit;
                }
            }
            BotSnap {
                id: d.id,
                pos: (d.mover.x, d.mover.y, d.mover.z),
                vel: (d.mover.vx, d.mover.vz),
                face: d.face,
                flags,
                charge: d.bot.wind_progress,
                seat: d.seat.map_or(255, |s| s.min(254) as u8),
                team: d.team.map_or(255, team_code),
                drunk: d.drunk.clamp(0.0, 100.0).round() as u8,
                belly: (d.belly.clamp(0.0, 2.0) / 2.0 * 255.0).round() as u8,
                selected: d.bot.slots.selected().unwrap_or(0),
                swing: (d.bot.swing_t.clamp(0.0, 2.0) * 100.0) as u8,
            }
        })
        .collect();
    let dz = &g.life.dazza;
    let dazza = DazzaSnap {
        x: dz.pos.x,
        z: dz.pos.z,
        face: dz.face,
        state: DazzaState::ALL.iter().position(|s| *s == dz.state).unwrap_or(0) as u8,
        say_seq: g.life.say_seq,
        swing_seq: g.life.swing_seq,
        flip_seq: g.life.flip_seq,
        say: g.life.say_text.clone(),
    };
    let board = g
        .board
        .iter()
        .take(MAX_BOARD)
        .map(|(id, s)| BoardRow {
            id: net(id),
            score: s.score,
            hits: s.hits.min(65535) as u16,
            taken: s.taken.min(65535) as u16,
            catches: s.catches.min(65535) as u16,
            throws: s.throws.min(65535) as u16,
            streak: s.streak.min(255) as u8,
            banked: s.banked.min(65535) as u16,
            match_points:g.round.totals.get(&id).map_or(0,|t|t.0),
            match_hits:g.round.totals.get(&id).map_or(0,|t|t.1),
        })
        .collect();
    let teams = g.teams.iter().take(MAX_BOARD).map(|(id, t)| (net(id), team_code(t))).collect();
    // lines said as "You ..." by the host mean the host: whoever reads them is somebody else
    let feed = g
        .feed
        .iter()
        .filter(|(_, t)| *t > feed_after)
        .map(|(s, _)| s.clone())
        .rev()
        .take(MAX_FEED)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let fx = fx.iter().take(MAX_FX).map(|e| FxSnap { scale:e.scale,kind: e.kind.index(), at: (e.at.x, e.at.y, e.at.z) }).collect();
    let mut wet = vec![WetSnap { ack: 0, id: 1, remaining: g.me.body.wet_t, pos: (0.0, 0.0, 0.0) }];
    wet.extend(g.dummies.iter().map(|d| WetSnap { ack: 0, id: net(d.id), remaining: d.body.wet_t, pos: (d.mover.x, d.mover.y, d.mover.z) }));
    let mut race=Vec::new();
    if g.rules.mode==GameMode::Race {
        for (id,r) in &g.race.racers {race.push(RaceSnap{id:net(*id),thrower:false,passed:r.passed as u8,finish:r.finish.unwrap_or(-1.),score:0,streak:0,hits:0,disconnected:r.disconnected,return_to:r.return_to.map_or((0.,0.,0.),|(x,z)|(x,1.,z)),tug_remaining:(r.tug_until-g.now).max(0.),carried_by:g.smoko.carries.iter().find(|(_,c)|c.victim==*id).map_or(0,|(o,_)|net(*o)),protected_remaining:(r.protected_until-g.race.elapsed).max(0.)});}
        for (id,t) in &g.race.throwers {race.push(RaceSnap{id:net(*id),thrower:true,passed:0,finish:-1.,score:t.score,streak:t.streak,hits:t.hits,disconnected:t.disconnected,return_to:(0.,0.,0.),tug_remaining:0.,carried_by:0,protected_remaining:0.});}
    }
    let b=&g.magpie;let magpie=(b.phase,if b.target==0{0}else{net(b.target)},(b.pos.x,b.pos.y,b.pos.z));
    let mut charges=Vec::new();
    charges.push((net(PLAYER_ID),if g.wind.charging{g.wind.charge}else{0.0},g.charge.falls.get(&PLAYER_ID).map_or(0.0,|t|(*t-g.now).max(0.0))));
    for d in &g.dummies {if d.remote.is_some(){charges.push((net(d.id),if d.bot.winding{d.bot.wind_progress}else{0.0},g.charge.falls.get(&d.id).map_or(0.0,|t|(*t-g.now).max(0.0))));}}
    let flock=g.flock.iter().map(|b|(b.phase,if b.target==0{0}else{net(b.target)},(b.pos.x,b.pos.y,b.pos.z))).collect();
    let heist = g.heist.as_ref().map(|h| crate::heist_quest::snapshot(g, h, yard, net));
    let wheelbarrow = crate::wheelbarrow::available(g.rules.mode)
        .then(|| g.wheelbarrow.snapshot(net));
    WorldSnap { wheelbarrow, heist, flock, charges, magpie, race, wet, seq, now: g.now, round, items, bots, dazza, board, teams, feed, fx }
}

/// Make this game look like the host's. `my_net` is our own number; `host_name` replaces
/// "You" in the host's feed lines.
pub fn apply_world(g: &mut Game, yard: &mut Yard, snap: &WorldSnap, my_net: u32, host_name: &str) {
    let local = |net: u32| local_of_net(net, my_net);
    g.mirror = true;
    g.flock=snap.flock.iter().map(|&(phase,id,pos)|bbq_core::magpie::Bird{phase,target:if id==0{0}else{local(id)},pos:V3::new(pos.0,pos.1,pos.2),cling:true,..Default::default()}).collect();
    g.charge.falls.clear();
    for &(net_id,c,f) in &snap.charges {
        let id=local(net_id);
        if f>0.0 {g.charge.falls.insert(id,g.now+f);}
        if id==PLAYER_ID {if f>0.0 {g.wind.cancel();g.me.body.down_t=f;g.me.body.stun=g.me.body.stun.max(f);}}
        else if let Some(d)=g.dummies.iter_mut().find(|d|d.id==id) {
            d.bot.winding=c>0.0;d.bot.wind_progress=c;
            if f>0.0 {if d.body.down_t<=0.0 {d.anim.start_slap(bbq_core::pose::SlapKind::SentFlying,crate::charge::FALL_SECONDS);}
                d.body.down_t=f;d.body.stun=d.body.stun.max(f);}
        }
    }
    g.magpie.phase=snap.magpie.0;g.magpie.target=if snap.magpie.1==0{0}else{local(snap.magpie.1)};
    g.magpie.pos=V3::new(snap.magpie.2.0,snap.magpie.2.1,snap.magpie.2.2);

    // ---- the round ----
    let r = &snap.round;
    let was_over = g.rules.phase == Phase::Results;
    if g.rules.mode != mode_of_code(r.mode) || g.round.mtch.no != r.round_no as u32
        || (g.rules.phase != Phase::Countdown && Phase::from_index(r.phase)==Phase::Countdown) {
        g.smoko=Default::default();
    }
    g.rules = Rules {
        mode: mode_of_code(r.mode),
        friendly_fire: r.features & FEAT_FRIENDLY_FIRE != 0,
        phase: Phase::from_index(r.phase),
    };
    g.round.timed = r.features & FEAT_TIMED != 0;
    g.round.time_left = r.time_left;
    g.round.mtch.no = r.round_no as u32;
    g.round.mtch.len = (r.match_len as u32).max(1);
    g.round.setup.mode = g.rules.mode;
    g.round.banner = r.banner.clone();
    g.options.adult = r.features & FEAT_ADULT != 0;
    g.options.smoko_on = g.rules.mode == GameMode::Smoko;
    g.options.naughty = false;
    g.life.seated = None;
    let features = Features {
        bar: r.features & FEAT_BAR != 0,
        bbq: r.features & FEAT_BBQ != 0,
        chest: r.features & FEAT_CHEST != 0,
        smoko: g.rules.mode == GameMode::Smoko,
    };
    let spot = r.chest_spot as usize;
    let heist = (r.heist_teams > 0).then_some(r.heist_teams as usize);
    let heist_variant = if heist.is_some() { r.heist_variant as usize } else { 0 };
    if yard.race != (g.rules.mode==GameMode::Race) || yard.features != features || yard.chest_spot != spot || yard.heist != heist || yard.heist_variant != heist_variant {
        *yard = match heist {
            Some(n) if g.rules.mode == GameMode::Heist => Yard::heist_variant(features, spot, n, heist_variant),
            _ if g.rules.mode == GameMode::Smoko => Yard::smoko(features, spot),
            _ => Yard::new(features, spot),
        };
    }
    if g.rules.mode==GameMode::Race {yard.race=true;yard.colliders.clear();} else {yard.race=false;}
    g.wheelbarrow.apply(snap.wheelbarrow,local);
    yard.set_wheelbarrow(g.wheelbarrow.at, g.wheelbarrow.yaw);
    crate::wheelbarrow::pin_peer(g);
    g.race.racers.clear();g.race.throwers.clear();
    if g.rules.mode==GameMode::Race {g.smoko.carries.clear();}
    if g.rules.mode==GameMode::Race {
        g.race.elapsed=(crate::race::LIMIT-r.time_left).max(0.);
        for row in &snap.race {
            let id=local(row.id);
            if row.thrower {g.race.throwers.insert(id,crate::race::Thrower{score:row.score,streak:row.streak,hits:row.hits,disconnected:row.disconnected,..Default::default()});}
            else {let pos=snap.wet.iter().find(|w|w.id==row.id).map_or((0.,-24.),|w|(w.pos.0,w.pos.2));let mut progress=crate::race::Progress::new(pos);progress.passed=row.passed as usize;progress.finish=(row.finish>=0.).then_some(row.finish);progress.disconnected=row.disconnected;progress.return_to=(row.return_to.1>0.5).then_some((row.return_to.0,row.return_to.2));progress.tug_until=g.now+row.tug_remaining;progress.protected_until=g.race.elapsed+row.protected_remaining;g.race.racers.insert(id,progress);
                if row.carried_by!=0 {g.smoko.carries.insert(local(row.carried_by),crate::smoko_mode::Carry{victim:id,since:g.now});}}
        }
    }
    // the whistle went: work out the results here, from the host's scores, so the results card
    // opens for guests too
    if !was_over && g.rules.phase == Phase::Results && g.round.timed {
        // the board is only copied below, so do this after it is
        g.round.results = None;
    }
    g.life.chest.stock = r.chest_stock as u32;
    g.life.chest.spot = spot;
    g.life.smoko_at = r.smoko_at;

    // ---- the bots (the people online keep their puppets) ----
    crate::round::sync_bot_count(g, snap.bots.len());
    let heard_at = g.now;
    for b in &snap.bots {
        let id = local(b.id);
        let Some(d) = g.dummies.iter_mut().find(|d| d.id == id && d.remote.is_none()) else { continue };
        let pos = V3::new(b.pos.0, b.pos.1, b.pos.2);
        if d.net_target.is_none() {
            d.mover.x = pos.x;
            d.mover.z = pos.z;
        }
        d.net_target = Some((pos, b.vel, heard_at));
        d.mover.y = pos.y;
        d.mover.vx = b.vel.0;
        d.mover.vz = b.vel.1;
        d.mover.grounded = b.flags & BOT_GROUNDED != 0;
        d.face = b.face;
        d.drunk = b.drunk as f32;
        d.belly = b.belly as f32 / 255.0 * 2.0;
        d.fallen = b.flags & BOT_FALLEN != 0;
        d.crown = b.flags & BOT_CROWN != 0;
        d.smelly = b.flags & BOT_SMELLY != 0;
        d.seat = None;
        d.naughty_t = 0.0;
        d.team = team_of_code(b.team);
        d.bot.winding = b.flags & BOT_WINDING != 0;
        d.bot.wind_progress = b.charge;
        // stun and knockdown only matter for how it is drawn: the timers are the host's business
        d.body.stun = if b.flags & BOT_STUNNED != 0 { d.body.stun.max(0.5) } else { 0.0 };
        if b.flags & BOT_DOWN != 0 {
            if !d.body.is_down() {
                d.body.down_t = 1.0;
            }
        } else {
            d.body.down_t = 0.0;
        }
        if b.swing > 0 && d.bot.swing_t <= 0.0 {
            d.anim.start_swing();
        }
        d.bot.swing_t = b.swing as f32 / 100.0;
    }

    // Status comes only from the host, including zero on respawn/round reset.
    g.me.body.wet_t = 0.0;
    for d in &mut g.dummies { d.body.wet_t = 0.0; }
    for s in &snap.wet {
        let id = local(s.id);
        if id == PLAYER_ID { g.me.body.wet_t = s.remaining; }
        else if let Some(d) = g.dummies.iter_mut().find(|d| d.id == id) {
            d.body.wet_t = s.remaining;
            if (s.remaining > 0.0 || g.rules.mode==GameMode::Race) && d.remote.is_some() {
                d.net_target = Some((V3::new(s.pos.0, s.pos.1, s.pos.2), (0.0,0.0), g.now));
            }
        }
    }

    if g.rules.mode==GameMode::Race {
        g.smoko.guest_carrying=g.smoko.carries.contains_key(&PLAYER_ID);
        for d in &mut g.dummies {
            d.dragged=g.smoko.carries.values().any(|c|c.victim==d.id).then_some(bbq_core::pose::DraggerInfo{face:d.face,speed:2.0,walk:g.now*5.0,grounded:true});
        }
    }

    // ---- the items (and who holds what) ----
    let mut items: BTreeMap<u32, Item> = BTreeMap::new();
    for s in &snap.items {
        let Some(&kind) = ItemKind::ALL.get(s.kind as usize) else { continue };
        let mut it = Item::new(s.id, kind, V3::new(s.pos.0, s.pos.1, s.pos.2));
        it.vel = V3::new(s.vel.0, s.vel.1, s.vel.2);
        it.state = match s.state {
            STATE_HELD => ItemState::Held,
            STATE_FLYING => ItemState::Flying,
            _ => ItemState::Ground,
        };
        it.live = it.state == ItemState::Flying;
        it.holder = (s.holder != 0).then(|| local(s.holder));
        it.ground_y = s.ground_y;
        match kind {
            ItemKind::Stubby => it.bottle = bbq_core::items::Bottle::from_code(s.variant),
            _ => it.variant = DildoVariant::ALL.get(s.variant as usize).copied(),
        }
        it.team = (s.team != 255).then_some(s.team);
        it.uses = (s.uses != 255).then_some(s.uses as u32);
        items.insert(s.id, it);
    }
    g.world.items = items;
    // our own hands: whatever the host says we hold (apart from what we have just thrown away)
    let now = g.now;
    let gone_ids: Vec<u32> = g.pending_gone.iter().filter(|(_, until)| *until > now).map(|(id, _)| *id).collect();
    let mine: Vec<u32> = g.world.items.values().filter(|it| it.holder == Some(PLAYER_ID) && !gone_ids.contains(&it.id)).map(|it| it.id).collect();
    let old_selected = g.slots.selected();
    let mut slots = bbq_core::hands::Slots::default();
    for id in g.slots.ids() {
        if mine.contains(id) {
            slots.add(*id);
        }
    }
    for id in &mine {
        if !slots.ids().contains(id) {
            slots.add(*id);
        }
    }
    if g.slots.hands_selected() && g.slots.ids() == slots.ids() {
        slots.select_hands();
    } else if let Some(n) = old_selected.and_then(|sel| slots.ids().iter().position(|x| *x == sel))
    {
        slots.select_slot(n);
    }
    g.slots = slots;
    for d in g.dummies.iter_mut() {
        let selected = snap.bots.iter().find(|b| local(b.id) == d.id).map_or(0, |b| b.selected);
        let mut slots = bbq_core::hands::Slots::default();
        if selected != 0 && g.world.items.get(&selected).is_some_and(|it| it.holder == Some(d.id)) {
            slots.add(selected);
        }
        for it in g.world.items.values() {
            if it.holder == Some(d.id) && it.id != selected {
                slots.add(it.id);
            }
        }
        d.bot.slots = slots;
    }

    // ---- Dazza ----
    let dz = &mut g.life.dazza;
    dz.pos = V3::new(snap.dazza.x, 0.0, snap.dazza.z);
    dz.face = snap.dazza.face;
    dz.state = DazzaState::ALL.get(snap.dazza.state as usize).copied().unwrap_or(DazzaState::Cook);
    if snap.dazza.say_seq != g.life.say_seq && !snap.dazza.say.is_empty() {
        g.life.say_text = snap.dazza.say.clone();
        g.life.say_seq = snap.dazza.say_seq;
    }
    if snap.dazza.swing_seq != g.life.swing_seq {
        g.life.swing_seq = snap.dazza.swing_seq;
    }
    g.life.flip_seq = snap.dazza.flip_seq;

    // ---- scores and teams ----
    g.board.clear();
    for row in &snap.board {
        g.board.set(
            local(row.id),
            PlayerStats {
                score: row.score,
                hits: row.hits as u32,
                taken: row.taken as u32,
                catches: row.catches as u32,
                throws: row.throws as u32,
                streak: row.streak as u32,
                banked: row.banked as u32,
            },
        );
    }
    g.board.ensure(PLAYER_ID);
    g.teams.clear();
    for (id, t) in &snap.teams {
        if let Some(t) = team_of_code(*t) {
            g.teams.set(local(*id), t);
        }
    }
    g.heist = heist.filter(|_| g.rules.mode == GameMode::Heist).map(|teams| {
        crate::heist_app::HeistState {
            teams, variant: heist_variant,
            bank: bbq_core::heist::Bank::from_counts(snap.heist.as_ref().map_or([0; 4], |h| h.banks), teams),
        }
    });
    yard.hatch_open = snap.heist.as_ref().is_some_and(|h| h.hatch_open) && g.rules.in_play();
    if let Some(h) = &snap.heist {
        yard.set_panels(h.panels.map(|value| f32::from(value) / 255.));
    }
    crate::heist_quest::apply_snapshot(g, snap.heist.as_ref(), local);
    if !was_over && g.rules.phase == Phase::Results && g.round.timed {
        crate::round::end_round(g);
        g.round.totals=snap.board.iter().map(|r|(local(r.id),(r.match_points,r.match_hits))).collect();
        g.round.totals.entry(PLAYER_ID).or_default();
        g.round.podium.sort_by_key(|id|(std::cmp::Reverse(g.round.totals[id]),net_of_local(*id,my_net)));

    }
    if g.rules.phase != Phase::Results {
        g.round.results = None;
    }

    // ---- what happened ----
    for line in &snap.feed {
        let line = rename_you(line, host_name);
        g.say(line);
    }
    for f in &snap.fx {
        if let Some(&kind) = FxKind::ALL.get(f.kind as usize) {
            g.fx_scaled(kind, V3::new(f.at.0, f.at.1, f.at.2),f.scale);
        }
    }
}

/// The host's feed says "You hit Kev"; everybody else reads that as the host's name.
fn rename_you(line: &str, host: &str) -> String {
    let mut out = String::with_capacity(line.len() + host.len());
    for (i, word) in line.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        if bare == "You" {
            out.push_str(&word.replacen("You", host, 1));
        } else if bare == "you" {
            out.push_str(&word.replacen("you", host, 1));
        } else {
            out.push_str(word);
        }
    }
    out
}

/// One tick of a mirrored game (and the hands of a guest, see `guest_hands`): move things that were moving between the host's pictures, and
/// forget button presses (the guest's actions go to the host in the next step).
pub fn mirror_tick(g: &mut Game, p: &mut Player, wanted: &mut Wanted, dt: f32) {
    g.now += dt;
    for pop in &mut g.popups {
        pop.t += dt;
    }
    g.popups.retain(|p| p.t < 1.6);
    // our own body still wobbles, stuns and falls over on our own clock
    g.me.body.tick(dt);
    if g.round.panel_in > 0.0 {
        g.round.panel_in -= dt;
    }
    let now = g.now;
    g.pending_gone.retain(|(_, until)| *until > now);
    if g.rules.mode==GameMode::Race {crate::race::guest_input(g,p,wanted,dt);}else{guest_hands(g, p, wanted, dt);}
    *wanted = Wanted { wish: wanted.wish, ..Default::default() };
    // things in the air keep flying until the host says where they really are
    for it in g.world.items.values_mut() {
        if it.state == ItemState::Flying {
            it.pos = it.pos + it.vel * dt;
            it.vel.y -= ITEM_GRAV * it.kind.def().grav * dt;
        }
    }
    // the bots glide towards where the host last said they are (a little ahead, by their speed)
    let now = g.now;
    let k = 1.0 - (-14.0 * dt).exp();
    for d in g.dummies.iter_mut() {
        d.body.wet_t = (d.body.wet_t - dt).max(0.0);
        let Some((pos, vel, at)) = d.net_target else { continue };
        let age = (now - at).clamp(0.0, 0.2);
        let (tx, tz) = (pos.x + vel.0 * age, pos.z + vel.1 * age);
        let far = (tx - d.mover.x).hypot(tz - d.mover.z) > 4.0;
        let k = if far { 1.0 } else { k };
        d.mover.x += (tx - d.mover.x) * k;
        d.mover.z += (tz - d.mover.z) * k;
    }
    // the sky-high messages from the host that nobody has used for a while fade away
    if g.feed.len() > 30 {
        g.feed.remove(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    #[test]
    fn magpie_host_state_and_score_replicate_without_duplicate_penalty(){
        let mut host=app();
        {let mut g=host.world_mut().resource_mut::<Game>();g.magpie.phase=2;g.magpie.target=REMOTE_ID_BASE+2;g.magpie.pos=V3::new(3.0,2.0,4.0);g.board.ensure(REMOTE_ID_BASE+2);let rules=g.rules.clone();g.board.award(&rules,REMOTE_ID_BASE+2,-10);}
        let snap=build_world(host.world().resource::<Game>(),&Yard::default(),1,-1.0,&[]);
        let bbq_core::net::Msg::World(snap)=bbq_core::net::Msg::decode(&bbq_core::net::Msg::World(Box::new(snap)).encode()).unwrap()else{panic!()};
        let mut guest=app();let mut yard=Yard::default();
        let mut g=guest.world_mut().resource_mut::<Game>();
        for _ in 0..2 {apply_world(&mut g,&mut yard,&snap,2,"Host");}
        assert_eq!(g.magpie.target,PLAYER_ID);assert_eq!(g.magpie.phase,2);assert_eq!(g.magpie.pos,V3::new(3.0,2.0,4.0));assert_eq!(g.board.score(PLAYER_ID),-10);
    }

    #[test]
    fn balloon_host_hit_replicates_and_recovers_without_replaying_timer() {
        use bbq_core::net::Msg;
        let mut host=host_with_a_guest();
        let id;
        {
            let mut g=host.world_mut().resource_mut::<Game>();
            let mut rng=bbq_core::rng::Rng::new(2);
            id=g.world.spawn(ItemKind::WaterBalloon,8.0,6.0,false,&mut rng);
            g.world.give(id,PLAYER_ID);
            g.world.throw(id,PLAYER_ID,V3::new(8.0,1.2,4.0),V3::new(0.0,1.5,-14.0),1.0,true);
        }
        for _ in 0..40 {host.world_mut().run_schedule(FixedUpdate);}
        let g=host.world().resource::<Game>();
        let remote=REMOTE_ID_BASE+2;
        assert!(g.dummies.iter().find(|d|d.id==remote).unwrap().body.wet_t>3.0);
        assert_eq!(g.board.get(PLAYER_ID).unwrap().hits,1);
        assert!(!g.world.items.contains_key(&id));assert!(g.net_hits.is_empty());
        let snap=build_world(g,&Yard::default(),1,-1.0,&g.fx_out);
        let Msg::World(snap)=Msg::decode(&Msg::World(Box::new(snap)).encode()).unwrap() else {panic!()};
        let mut guest=app();let mut yard=Yard::default();
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        assert!(guest.world().resource::<Game>().me.body.wet_t>3.0);
        // Host timer ticks; a repeat snapshot is a remaining duration, not a fresh four seconds.
        for _ in 0..260 {host.world_mut().run_schedule(FixedUpdate);}
        let snap=build_world(host.world().resource::<Game>(),&Yard::default(),2,-1.0,&[]);
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        assert_eq!(guest.world().resource::<Game>().me.body.wet_t,0.0);
        assert_eq!(host.world().resource::<Game>().board.get(PLAYER_ID).unwrap().hits,1);
    }
    #[test]
    fn pool_wetness_reaches_guest_and_expires_without_a_new_hit() {
        use bbq_core::net::Msg;
        let mut host=host_with_a_guest();
        let remote=REMOTE_ID_BASE+2;
        {let mut g=host.world_mut().resource_mut::<Game>();
         g.rules.phase=bbq_core::scoring::Phase::Play;
         let d=g.dummies.iter_mut().find(|d|d.id==remote).unwrap();
         d.mover=bbq_core::movement::Mover::new(-20.0,10.0);d.home=(-20.0,10.0);}
        for _ in 0..60 {host.world_mut().run_schedule(FixedUpdate);}
        let snap=build_world(host.world().resource::<Game>(),&Yard::default(),1,-1.0,&[]);
        let Msg::World(snap)=Msg::decode(&Msg::World(Box::new(snap)).encode()).unwrap()else{panic!()};
        let mut guest=app();let mut yard=Yard::default();
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        assert!(guest.world().resource::<Game>().me.body.wet_t>3.9);
        {let mut g=host.world_mut().resource_mut::<Game>();let d=g.dummies.iter_mut().find(|d|d.id==remote).unwrap();
         d.mover=bbq_core::movement::Mover::new(8.0,0.0);d.home=(8.0,0.0);}
        for _ in 0..260 {host.world_mut().run_schedule(FixedUpdate);}
        let snap=build_world(host.world().resource::<Game>(),&Yard::default(),2,-1.0,&[]);
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        assert_eq!(guest.world().resource::<Game>().me.body.wet_t,0.0);
    }

    #[test]
    fn round_end_clears_all_wet_status() {
        for mode in [GameMode::FreeForAll,GameMode::Teams,GameMode::Heist,GameMode::Smoko,GameMode::Race] {
            let mut app=app();let mut g=app.world_mut().resource_mut::<Game>();
            g.rules.mode=mode;g.me.body.wet_t=4.0;
            for d in &mut g.dummies {d.body.wet_t=4.0;}
            crate::round::end_round(&mut g);
            assert_eq!(g.me.body.wet_t,0.0);
            assert!(g.dummies.iter().all(|d|d.body.wet_t==0.0));
        }
    }

    #[test]
    fn ids_go_to_the_network_and_back() {
        // on the host (net id 1): you are 1, a guest numbered 3 is 203, bots are as they are
        assert_eq!(net_of_local(PLAYER_ID, 1), 1);
        assert_eq!(net_of_local(REMOTE_ID_BASE + 3, 1), 3);
        assert_eq!(local_of_net(3, 1), REMOTE_ID_BASE + 3);
        assert_eq!(local_of_net(1, 1), PLAYER_ID);
        // on guest number 3: you are 3 on the wire, the host is a puppet numbered 201
        assert_eq!(net_of_local(PLAYER_ID, 3), 3);
        assert_eq!(local_of_net(3, 3), PLAYER_ID);
        assert_eq!(local_of_net(1, 3), REMOTE_ID_BASE + 1);
        assert_eq!(local_of_net(2, 3), REMOTE_ID_BASE + 2);
        for my in [1, 2, 7] {
            for net in [1u32, 2, 3, 7, 15, 100, 105, 110] {
                assert_eq!(net_of_local(local_of_net(net, my), my), net, "me {my} net {net}");
            }
        }
        assert_eq!(local_of_net(104, 2), 104, "bots keep their numbers");
    }

    #[test]
    fn you_in_the_hosts_feed_becomes_the_hosts_name() {
        assert_eq!(rename_you("You hit Kev (+100)", "Marcus"), "Marcus hit Kev (+100)");
        assert_eq!(rename_you("Kev hit you", "Marcus"), "Kev hit Marcus");
        assert_eq!(rename_you("Kev hit You!", "Marcus"), "Kev hit Marcus!");
        assert_eq!(rename_you("Young Yousuf", "Marcus"), "Young Yousuf");
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(crate::yard_scene::YardRes(bbq_core::yard::Yard::default()));
        app.insert_resource(crate::player::Player {
            mover: bbq_core::movement::Mover::new(8.0, 0.0),
            prev: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            walk: 0.0,
            shake: 0.0,
            fov_base: 85.0,
            fov: 85.0,
            rng: bbq_core::rng::Rng::new(1),
        });
        app.init_resource::<Wanted>();
        app.add_plugins(crate::game::GamePlugin);
        app
    }

    /// A host that has been playing for a while: items about, a bot holding one, scores, a team.
    fn busy_host() -> App {
        let mut app = app();
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.world.clear();
            let mut rng = bbq_core::rng::Rng::new(4);
            let a = g.world.spawn(ItemKind::Teddy, 3.0, 4.0, false, &mut rng);
            let b = g.world.spawn(ItemKind::Dildo, -5.0, 2.0, false, &mut rng);
            if let Some(it) = g.world.items.get_mut(&b) {
                it.variant = Some(DildoVariant::LongJohn);
                it.uses = Some(2);
            }
            // Cheeky mode's rum bottle and a Neon Lucky travel too
            let r = g.world.spawn(ItemKind::Stubby, 6.0, -2.0, false, &mut rng);
            g.world.items.get_mut(&r).unwrap().bottle = Some(bbq_core::items::Bottle::Spirit);
            let n = g.world.spawn(ItemKind::Dildo, -2.0, 6.0, false, &mut rng);
            g.world.items.get_mut(&n).unwrap().variant = Some(DildoVariant::NeonLucky);
            let c = g.world.spawn(ItemKind::Steak, 1.0, 1.0, false, &mut rng);
            g.world.give(c, 100);
            g.dummies[0].bot.slots.add(c);
            let _ = a;
            g.board.ensure(PLAYER_ID);
            g.board.set(PLAYER_ID, PlayerStats { score: 250, hits: 2, ..Default::default() });
            g.board.set(101, PlayerStats { score: -50, taken: 1, ..Default::default() });
            g.teams.set(PLAYER_ID, Team::Red);
            g.teams.set(100, Team::Blue);
            g.life.chest.stock = 2;
            g.life.dazza.pos = V3::new(-5.0, 0.0, -19.0);
            g.life.dazza_says("Oi!");
            g.say("You hit Kev (+100)");
            g.dummies[1].mover.x = 12.5;
            g.dummies[1].mover.z = -3.5;
            g.dummies[1].crown = true;
            g.dummies[1].bot.drunk.add(40.0);
            g.dummies[1].drunk = 40.0;
        }
        app
    }

    #[test]
    fn legacy_smoko_snapshot_flags_cannot_restore_the_removed_area() {
        let host = busy_host();
        let hg = host.world().resource::<Game>();
        let mut snap = build_world(hg, &bbq_core::yard::Yard::default(), 1, 0.0, &[]);
        assert_eq!(snap.round.features & FEAT_SMOKO, 0);
        snap.round.features |= FEAT_SMOKO;
        for bot in &mut snap.bots {
            bot.seat = 0;
            bot.flags |= BOT_NAUGHTY | BOT_SEATED;
        }
        let mut guest = app();
        let mut g = guest.world_mut().resource_mut::<Game>();
        let mut yard = bbq_core::yard::Yard::default();
        apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
        assert!(!yard.features.smoko && !g.options.smoko_on && !g.options.naughty);
        assert!(g.life.seated.is_none());
        assert!(g.dummies.iter().all(|d| d.seat.is_none() && d.naughty_t == 0.0));
        assert_eq!(g.board.score(REMOTE_ID_BASE + 1), hg.board.score(PLAYER_ID));
    }

    #[test]
    fn smoko_network_actions_are_host_validated_and_map_choice_round_trips() {
        let mut host=host_with_a_guest_and(1);
        {
            let mut g=host.world_mut().resource_mut::<Game>();
            g.rules.mode=GameMode::Smoko;
            let d=g.dummies.iter_mut().find(|d|d.id==100).unwrap();
            d.mover=bbq_core::movement::Mover::new(8.0,-1.5);
            d.body=Default::default();
        }
        act(&mut host,GuestAct::Carry{pressed:true});
        assert!(host.world().resource::<Game>().smoko.carries.is_empty(),"standing opponents are not eligible");
        host.world_mut().resource_mut::<Game>().dummies.iter_mut().find(|d|d.id==100).unwrap().body.down_t=4.0;
        act(&mut host,GuestAct::Carry{pressed:true});
        let id=REMOTE_ID_BASE+2;
        assert_eq!(host.world().resource::<Game>().smoko.carries[&id].victim,100);
        {
            let mut p=host.world_mut().remove_resource::<Player>().unwrap();
            let mut g=host.world_mut().resource_mut::<Game>();
            let d=g.dummies.iter_mut().find(|d|d.id==id).unwrap();
            d.mover=bbq_core::movement::Mover::new(0.0,11.0);
            crate::smoko_mode::step(&mut g,&mut p,&mut Wanted::default());
            assert_eq!(g.board.score(id),100);assert_eq!(g.board.score(PLAYER_ID),0);
            host.world_mut().insert_resource(p);
        }
        let hg=host.world().resource::<Game>();
        let snap=build_world(hg,&Yard::smoko(Default::default(),0),1,0.0,&[]);
        let bytes=bbq_core::net::Msg::World(Box::new(snap)).encode();
        let Ok(bbq_core::net::Msg::World(snap))=bbq_core::net::Msg::decode(&bytes) else{panic!()};
        let mut guest=app();let mut g=guest.world_mut().resource_mut::<Game>();let mut y=Yard::default();
        apply_world(&mut g,&mut y,&snap,2,"Host");
        assert_eq!(g.rules.mode,GameMode::Smoko);assert!(y.features.smoko);
        assert_eq!(g.board.score(PLAYER_ID),100);
        let expected=Yard::smoko(y.features,y.chest_spot);
        assert_eq!(y.colliders,expected.colliders);
    }

    #[test]
    fn a_guest_ends_up_with_the_hosts_yard() {
        let host = busy_host();
        let hg = host.world().resource::<Game>();
        let hy = host.world().resource::<crate::yard_scene::YardRes>().0.clone();
        let snap = build_world(hg, &hy, 1, -1.0, &[FxEvent { scale:1.0,kind: FxKind::Hit, at: V3::new(1.0, 2.0, 3.0) }]);
        // the trip over the wire
        let bytes = bbq_core::net::Msg::World(Box::new(snap)).encode();
        let Ok(bbq_core::net::Msg::World(snap)) = bbq_core::net::Msg::decode(&bytes) else { panic!("did not decode") };

        // a guest numbered 3 hears it
        let mut guest = app();
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            let mut yard = bbq_core::yard::Yard::default();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
        }
        let g = guest.world().resource::<Game>();
        assert!(g.mirror);
        assert_eq!(g.world.items.len(), hg.world.items.len());
        for (id, it) in &hg.world.items {
            let got = &g.world.items[id];
            assert_eq!((got.kind, got.variant, got.bottle, got.uses, got.state), (it.kind, it.variant, it.bottle, it.uses, it.state), "item {id}");
            assert!((got.pos.x - it.pos.x).abs() < 1e-5 && (got.pos.z - it.pos.z).abs() < 1e-5);
        }
        // the steak the host's bot 100 holds is that bot's on the guest too
        let holder = g.world.items.values().find(|i| i.kind == ItemKind::Steak).unwrap().holder;
        assert_eq!(holder, Some(100));
        assert!(g.dummies.iter().find(|d| d.id == 100).unwrap().bot.slots.selected().is_some());
        // bots are where they were, and keep their looks
        assert_eq!(g.dummies.iter().filter(|d| d.remote.is_none()).count(), hg.dummies.len());
        let d1 = g.dummies.iter().find(|d| d.id == 101).unwrap();
        assert_eq!((d1.mover.x, d1.mover.z), (12.5, -3.5));
        assert!(d1.crown);
        assert!((d1.drunk - 40.0).abs() < 1.0);
        // the host's own player is net id 1: on this guest that is the puppet 201's score, and
        // the host's team too
        assert_eq!(g.board.score(REMOTE_ID_BASE + 1), 250);
        assert_eq!(g.board.score(101), -50);
        assert_eq!(g.teams.get(REMOTE_ID_BASE + 1), Some(Team::Red));
        assert_eq!(g.teams.get(100), Some(Team::Blue));
        assert_eq!(g.life.chest.stock, 2);
        assert_eq!(g.life.say_text, "Oi!");
        assert!((g.life.dazza.pos.x + 5.0).abs() < 1e-5);
        // what happened: the feed says the host's name, and the effect is queued
        assert!(g.feed.iter().any(|(l, _)| l == "Marcus hit Kev (+100)"), "{:?}", g.feed);
        assert!(g.fx.iter().any(|e| e.kind == FxKind::Hit));
    }

    #[test]
    fn a_mirrored_game_does_not_run_the_yard_but_keeps_things_moving() {
        let mut guest = app();
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            g.mirror = true;
            g.world.clear();
            let mut rng = bbq_core::rng::Rng::new(4);
            let id = g.world.spawn(ItemKind::Teddy, 0.0, 0.0, false, &mut rng);
            let it = g.world.items.get_mut(&id).unwrap();
            it.state = ItemState::Flying;
            it.pos = V3::new(0.0, 2.0, 0.0);
            it.vel = V3::new(6.0, 0.0, 0.0);
        }
        let start_time = guest.world().resource::<Game>().round.time_left;
        for _ in 0..30 {
            guest.world_mut().run_schedule(FixedUpdate);
        }
        let g = guest.world().resource::<Game>();
        let it = g.world.items.values().next().unwrap();
        assert!(it.pos.x > 2.0, "it keeps flying between pictures ({})", it.pos.x);
        assert!(it.pos.y < 2.0, "and falls ({})", it.pos.y);
        assert_eq!(g.round.time_left, start_time, "the clock is the host's, not ours");
        assert!(g.now > 0.4, "but time passes for popups and the like");
    }

    /// A host with one person online (net id 2) standing at (8, 0), the round on.
    fn host_with_a_guest() -> App {
        host_with_a_guest_and(0)
    }

    #[test]
    fn late_joiner_rebuilds_the_hosts_heist_layout() {
        let mut host = host_with_a_guest();
        let mut host_yard = bbq_core::yard::Yard::heist_variant(
            bbq_core::yard::Features::default(),
            0,
            3,
            2,
        );
        host_yard.hatch_open = true;
        host_yard.set_panels([1., 0., 0.4, 0.]);
        {
            let mut game = host.world_mut().resource_mut::<Game>();
            game.rules.mode = bbq_core::GameMode::Heist;
            crate::heist_app::start(&mut game, &host_yard);
            game.heist.as_mut().unwrap().bank.add(Team::Green);
        }
        let snap = {
            let g = host.world().resource::<Game>();
            build_world(g, &host_yard, 1, 0.0, &[])
        };
        assert_eq!(snap.round.heist_teams, 3);
        assert_eq!(snap.round.heist_variant, 0);

        let mut guest = app();
        let mut guest_yard = bbq_core::yard::Yard::default();
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            apply_world(&mut g, &mut guest_yard, &snap, 2, "Marcus");
        }
        assert_eq!(guest_yard.heist, Some(3));
        assert!(guest_yard.hatch_open);
        assert_eq!(guest_yard.panels, [1., 0., 0.4, 0.]);
        assert_eq!(guest.world().resource::<Game>().heist.as_ref().unwrap().bank.get(Team::Green), 1);
        assert_eq!(guest_yard.heist_variant, 0);
        assert_eq!(
            bbq_core::heist::base_of_variant(3, guest_yard.heist_variant, Team::Green),
            bbq_core::heist::base_of_variant(3, 2, Team::Green),
        );
    }

    #[test]
    fn heist_objective_pass_uses_the_same_limits_on_the_host() {
        check_heist_throw(5.0, 3.0);
        check_heist_throw(13.0, 12.0);
    }

    fn check_heist_throw(raw_lift: f32, expected_lift: f32) {
        let mut host = host_with_a_guest();
        let guest = REMOTE_ID_BASE + 2;
        let item = give_guest(&mut host, ItemKind::Teddy, None);
        let at = {
            let mut game = host.world_mut().resource_mut::<Game>();
            game.rules.mode = GameMode::Heist;
            game.world.items.get_mut(&item).unwrap().team = Some(1);
            let started = game.now - 1.0;
            game.charge.starts.insert(guest, (item, started));
            let d = game.dummies.iter().find(|d| d.id == guest).unwrap();
            (d.mover.x, d.mover.y + 1.4, d.mover.z)
        };
        act(&mut host, GuestAct::Throw {
            item, from: at, vel: (0.0, raw_lift, 15.0), charge: 1.0,
        });
        let game = host.world().resource::<Game>();
        let item = &game.world.items[&item];
        assert!(item.live && item.holder.is_none());
        assert!((item.vel.horiz_len() - 12.0).abs() < 0.001);
        assert_eq!(item.vel.y, expected_lift);
    }

    #[test]
    fn heist_guest_can_chuck_the_host_on_release() {
        let mut host = host_with_a_guest();
        {
            let mut game = host.world_mut().resource_mut::<Game>();
            game.rules.mode = GameMode::Heist;
            game.me.body.stun = 3.0;
            game.me.body.down_t = 3.0;
        }
        {
            let mut player = host.world_mut().resource_mut::<Player>();
            player.mover.x = 8.0;
            player.mover.z = 1.0;
        }
        act(&mut host, GuestAct::Carry { pressed: true });
        act(&mut host, GuestAct::Carry { pressed: false });
        act(&mut host, GuestAct::Carry { pressed: true });
        host.world_mut().resource_mut::<Game>().now += 0.5;
        act(&mut host, GuestAct::Carry { pressed: false });
        let game = host.world().resource::<Game>();
        let player = host.world().resource::<Player>();
        assert!(crate::smoko_mode::flight_owner(game, PLAYER_ID).is_some());
        assert!(player.mover.vz < -12.0 && player.mover.vy > 8.0);
    }

    #[test]
    fn guest_drink_is_host_validated_and_consumed_once() {
        let mut host = host_with_a_guest();
        let mut yard = bbq_core::yard::Yard::heist(Default::default(), 0, 2);
        let item = give_guest(&mut host, ItemKind::Stubby, None);
        let player = host.world_mut().remove_resource::<Player>().unwrap();
        {
            let mut game = host.world_mut().resource_mut::<Game>();
            game.rules.mode = GameMode::Heist;
            game.teams.set(REMOTE_ID_BASE + 2, Team::Blue);
            crate::heist_app::start(&mut game, &yard);
            for _ in 0..60 * 31 { crate::heist_quest::tick(&mut game, &player, &mut yard, 1.0 / 60.0); }
            let cook = game.life.dazza.pos;
            game.dummies[0].mover.x = cook.x;
            game.dummies[0].mover.z = cook.z;
            crate::heist_quest::tick(&mut game, &player, &mut yard, 1.0 / 60.0);
        }
        host.world_mut().insert_resource(player);
        act(&mut host, GuestAct::HeistDrink { item });
        act(&mut host, GuestAct::HeistDrink { item });
        let game = host.world().resource::<Game>();
        let snap = build_world(game, &yard, 1, 0.0, &[]).heist.unwrap();
        assert!(!game.world.items.contains_key(&item));
        assert_eq!(snap.requesting, 2);
        assert!(snap.escort);
        assert!(!snap.hatch_open);
    }

    #[test]
    fn a_persons_puppet_keeps_its_place_through_every_update() {
        // a guest's game hears from the host about ten times a second, and each time the list of
        // bots and people is brought up to date: the person's puppet must stay where it is
        let mut app = host_with_a_guest_and(2);
        let mut g = app.world_mut().resource_mut::<Game>();
        let version = g.dummies_version;
        for _ in 0..5 {
            crate::round::sync_bot_count(&mut g, 2);
        }
        assert_eq!(g.dummies_version, version, "nothing changed: the models are not rebuilt");
        for bots in [2, 2, 3, 1, 2] {
            crate::round::sync_bot_count(&mut g, bots);
            let d = g.dummies.iter().find(|d| d.remote.is_some()).expect("still here");
            assert_eq!((d.mover.x, d.mover.z, d.face), (8.0, 0.0, std::f32::consts::PI), "with {bots} bots");
            assert_eq!(g.dummies.iter().filter(|d| d.remote.is_some()).count(), 1);
        }
        // someone who leaves is gone
        g.remotes.clear();
        crate::round::sync_bot_count(&mut g, 2);
        assert!(g.dummies.iter().all(|d| d.remote.is_none()));
    }

    fn host_with_a_guest_and(bots: usize) -> App {
        let mut app = app();
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.world.clear();
            g.rules.phase = Phase::Play;
            g.remotes = vec![crate::game::RemoteInfo { net_id: 2, name: "Davo".into(), character: bbq_core::character::Character::Pear, look: Default::default(), belly: 1.0 }];
            crate::round::sync_bot_count(&mut g, bots);
            let d = g.dummies.iter_mut().find(|d| d.remote.is_some()).unwrap();
            d.mover.x = 8.0;
            d.mover.z = 0.0;
            d.face = std::f32::consts::PI; // looking along -z
        }
        app
    }

    fn give_guest(app: &mut App, kind: ItemKind, variant: Option<DildoVariant>) -> u32 {
        let mut g = app.world_mut().resource_mut::<Game>();
        let mut rng = bbq_core::rng::Rng::new(9);
        let id = g.world.spawn(kind, 8.0, 0.0, false, &mut rng);
        if let Some(it) = g.world.items.get_mut(&id) {
            it.variant = variant;
            it.uses = kind.starting_uses();
        }
        let guest = REMOTE_ID_BASE + 2;
        g.world.give(id, guest);
        g.dummies.iter_mut().find(|d| d.id == guest).unwrap().bot.slots.add(id);
        id
    }

    fn act(app: &mut App, a: GuestAct) {
        let mut player = app.world_mut().remove_resource::<Player>().unwrap();
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            apply_guest_act(&mut g, &mut player, 2, &a);
        }
        app.world_mut().insert_resource(player);
    }

    #[test]
    fn two_player_wheelbarrow_turns_on_the_host_and_replicates() {
        let mut host = host_with_a_guest_and(0);
        let (x,z) = bbq_core::yard::WHEELBARROW_HOME;
        let guest_id = REMOTE_ID_BASE+2;
        {
            let mut g = host.world_mut().resource_mut::<Game>();
            g.wheelbarrow.paint = Some(4);
            let d = g.dummies.iter_mut().find(|d| d.id==guest_id).unwrap();
            d.mover = bbq_core::movement::Mover::new(x,z-1.85);
        }
        host.world_mut().resource_mut::<Player>().mover = bbq_core::movement::Mover::new(x+1.1,z);
        act(&mut host,GuestAct::Wheelbarrow { push:true });
        host.world_mut().resource_mut::<Wanted>().interact_pressed = true;
        host.world_mut().run_schedule(FixedUpdate);
        {
            let mut g = host.world_mut().resource_mut::<Game>();
            assert_eq!(g.wheelbarrow.rider,Some(PLAYER_ID));
            assert_eq!(g.wheelbarrow.pusher,Some(guest_id));
            g.dummies.iter_mut().find(|d| d.id==guest_id).unwrap().mover.z += 0.06;
        }
        host.world_mut().run_schedule(FixedUpdate);
        assert!(host.world().resource::<Game>().wheelbarrow.at.1 > z + 0.04);
        host.world_mut().resource_mut::<Game>().dummies.iter_mut()
            .find(|d| d.id == guest_id).unwrap().mover.x += 0.06;
        host.world_mut().run_schedule(FixedUpdate);
        let host_yaw = host.world().resource::<Game>().wheelbarrow.yaw;
        assert!(host_yaw > 0.01);
        let snap = build_world(host.world().resource::<Game>(), &host.world().resource::<crate::yard_scene::YardRes>().0, 4,0.,&[]);
        let mut guest = app();
        let mut yard = Yard::default();
        let mut g = guest.world_mut().resource_mut::<Game>();
        apply_world(&mut g,&mut yard,&snap,2,"Host");
        assert_eq!(g.wheelbarrow.pusher,Some(PLAYER_ID));
        assert_eq!(g.wheelbarrow.yaw, host_yaw);
        assert_eq!(g.wheelbarrow.paint, Some(4));
        assert!(yard.colliders.iter().any(|c| c.kind==bbq_core::yard::Kind::Wheelbarrow && c.z1>z+0.85));
    }

    #[test]
    fn race_preferences_authority_and_progress_round_trip() {
        let mut host=host_with_a_guest();let guest_id=REMOTE_ID_BASE+2;
        host.world_mut().resource_mut::<Game>().round.timed=false;
        act(&mut host,GuestAct::RaceRole{thrower:true});
        assert_eq!(host.world().resource::<Game>().race.choices[&guest_id],crate::race::Role::Thrower);
        host.world_mut().resource_scope(|w,mut g:Mut<Game>|{w.resource_scope(|w,mut p:Mut<Player>|{
            g.round.setup.mode=GameMode::Race;let mut y=w.resource_mut::<crate::yard_scene::YardRes>();crate::round::start_round(&mut g,&mut p,&mut y);
        });});
        {let mut g=host.world_mut().resource_mut::<Game>();g.rules.phase=Phase::Play;g.race.throwers.get_mut(&guest_id).unwrap().score=500;g.race.throwers.get_mut(&guest_id).unwrap().streak=3;}
        act(&mut host,GuestAct::RaceRole{thrower:false});assert_eq!(host.world().resource::<Game>().race.choices[&guest_id],crate::race::Role::Thrower,"cannot swap role mid-round");
        let item=give_guest(&mut host,ItemKind::WaterBalloon,None);
        let at={let g=host.world().resource::<Game>();let d=g.dummies.iter().find(|d|d.id==guest_id).unwrap();(d.mover.x,1.2,d.mover.z)};
        act(&mut host,GuestAct::Throw{item,from:at,vel:(70.,0.,0.),charge:1.});assert_eq!(host.world().resource::<Game>().world.items[&item].state,ItemState::Held,"reject impossible speed");
        act(&mut host,GuestAct::Throw{item,from:at,vel:(0.,5.,15.),charge:1.});assert_eq!(host.world().resource::<Game>().race.throwers[&guest_id].attempts.len(),1);
        act(&mut host,GuestAct::Throw{item,from:at,vel:(0.,5.,15.),charge:1.});assert_eq!(host.world().resource::<Game>().race.throwers[&guest_id].attempts.len(),1,"duplicate launch ignored");
        let snap=build_world(host.world().resource::<Game>(),&host.world().resource::<crate::yard_scene::YardRes>().0,1,0.,&[]);
        let bytes=bbq_core::net::Msg::World(Box::new(snap)).encode();let bbq_core::net::Msg::World(snap)=bbq_core::net::Msg::decode(&bytes).unwrap()else{panic!()};
        let mut guest=app();guest.world_mut().resource_scope(|w,mut g:Mut<Game>|{let mut y=w.resource_mut::<crate::yard_scene::YardRes>();apply_world(&mut g,&mut y.0,&snap,2,"Host");});
        let g=guest.world().resource::<Game>();assert_eq!(g.race.racers.len(),3);assert_eq!(g.race.throwers[&PLAYER_ID].score,500);assert_eq!(g.race.throwers[&PLAYER_ID].next(),125);assert_eq!(g.race.throwers[&PLAYER_ID].level(),2);assert!(guest.world().resource::<crate::yard_scene::YardRes>().0.race);
    }
    #[test]
    fn a_guests_throw_flies_from_the_host_and_counts_for_them() {
        let mut app = host_with_a_guest();
        let id = give_guest(&mut app, ItemKind::Teddy, None);
        act(&mut app,GuestAct::Charge{item:id,pressed:true});
        app.world_mut().resource_mut::<Game>().now+=0.6;
        act(&mut app, GuestAct::Throw { item: id, from: (8.0, 1.5, 0.0), vel: (0.0, 4.0, -12.0), charge: 0.6 });
        let g = app.world().resource::<Game>();
        let it = &g.world.items[&id];
        assert_eq!(it.state, ItemState::Flying);
        assert_eq!(it.thrower, Some(REMOTE_ID_BASE + 2));
        assert_eq!(it.vel.z, -12.0);
        let guest = g.dummies.iter().find(|d| d.id == REMOTE_ID_BASE + 2).unwrap();
        assert!(guest.bot.slots.is_empty());
        assert_eq!(g.board.get(REMOTE_ID_BASE + 2).map(|s| s.throws), Some(1));
    }

    #[test]
    fn host_times_overhold_and_replicates_recovery() {
        let mut host=host_with_a_guest();let item=give_guest(&mut host,ItemKind::Teddy,None);
        act(&mut host,GuestAct::Charge{item,pressed:true});
        host.world_mut().resource_mut::<Game>().now+=ItemKind::Teddy.def().charge+hands::OVERHOLD+0.1;
        host.world_mut().run_schedule(FixedUpdate);
        let snap={let g=host.world().resource::<Game>();let d=g.dummies.iter().find(|d|d.id==REMOTE_ID_BASE+2).unwrap();assert!(d.bot.slots.is_empty());assert!(d.body.down_t>1.7);assert!(!d.bot.winding);build_world(g,&bbq_core::yard::Yard::default(),1,0.0,&[])};
        let mut guest=app();{let mut g=guest.world_mut().resource_mut::<Game>();let mut y=bbq_core::yard::Yard::default();apply_world(&mut g,&mut y,&snap,2,"Guest");assert!(g.me.body.down_t>1.7);assert!(!g.wind.charging);}
        for _ in 0..120{host.world_mut().run_schedule(FixedUpdate);}
        let g=host.world().resource::<Game>();assert!(!g.charge.falls.contains_key(&(REMOTE_ID_BASE+2)));assert!(g.dummies.iter().find(|d|d.id==REMOTE_ID_BASE+2).unwrap().body.down_t<=0.0);
    }

    #[test]
    fn a_throw_that_could_not_happen_is_ignored() {
        let mut app = host_with_a_guest();
        let id = give_guest(&mut app, ItemKind::Teddy, None);
        // from the other side of the yard
        act(&mut app, GuestAct::Throw { item: id, from: (-20.0, 1.5, 9.0), vel: (0.0, 1.0, -5.0), charge: 0.5 });
        // an item they do not hold
        act(&mut app, GuestAct::Throw { item: 9999, from: (8.0, 1.5, 0.0), vel: (0.0, 1.0, -5.0), charge: 0.5 });
        assert_eq!(app.world().resource::<Game>().world.items[&id].state, ItemState::Held);
        // stunned
        app.world_mut().resource_mut::<Game>().dummies.iter_mut().find(|d| d.remote.is_some()).unwrap().body.stun = 1.0;
        act(&mut app, GuestAct::Throw { item: id, from: (8.0, 1.5, 0.0), vel: (0.0, 1.0, -5.0), charge: 0.5 });
        assert_eq!(app.world().resource::<Game>().world.items[&id].state, ItemState::Held);
        // before the round
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.dummies.iter_mut().find(|d| d.remote.is_some()).unwrap().body.stun = 0.0;
            g.rules.phase = Phase::Countdown;
        }
        act(&mut app, GuestAct::Throw { item: id, from: (8.0, 1.5, 0.0), vel: (0.0, 1.0, -5.0), charge: 0.5 });
        assert_eq!(app.world().resource::<Game>().world.items[&id].state, ItemState::Held);
    }

    #[test]
    fn a_guest_walking_over_an_item_picks_it_up_and_can_choose_and_drop() {
        let mut app = host_with_a_guest();
        let (a, b) = {
            let mut g = app.world_mut().resource_mut::<Game>();
            let mut rng = bbq_core::rng::Rng::new(3);
            let a = g.world.spawn(ItemKind::Teddy, 8.0, 0.0, false, &mut rng);
            let b = g.world.spawn(ItemKind::Steak, 8.2, 0.1, false, &mut rng);
            (a, b)
        };
        for _ in 0..30 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let guest = REMOTE_ID_BASE + 2;
        {
            let g = app.world().resource::<Game>();
            let d = g.dummies.iter().find(|d| d.id == guest).unwrap();
            assert!(d.bot.slots.ids().contains(&a) || d.bot.slots.ids().contains(&b), "picked something up");
        }
        let held: Vec<u32> = app.world().resource::<Game>().dummies.iter().find(|d| d.id == guest).unwrap().bot.slots.ids().to_vec();
        let first = held[0];
        act(&mut app, GuestAct::Select { item: first });
        assert_eq!(app.world().resource::<Game>().dummies.iter().find(|d| d.id == guest).unwrap().bot.slots.selected(), Some(first));
        // throw it away: it lands in front of them and they cannot grab it straight back
        act(&mut app, GuestAct::Drop { item: first });
        let g = app.world().resource::<Game>();
        let it = &g.world.items[&first];
        assert_ne!(it.state, ItemState::Held);
        assert_eq!(it.block.map(|b| b.0), Some(guest));
    }

    #[test]
    fn race_guest_requests_are_host_validated_and_status_roundtrips() {
        let mut host=host_with_a_guest();let id=REMOTE_ID_BASE+2;
        host.world_mut().resource_mut::<Player>().mover=bbq_core::movement::Mover::new(8.0,-1.2);
        {let mut g=host.world_mut().resource_mut::<Game>();g.rules.mode=GameMode::Race;g.options.bots_on=false;
            g.race.racers.insert(id,crate::race::Progress::new((8.,0.)));
            g.race.racers.insert(PLAYER_ID,crate::race::Progress::new((8.,-1.2)));}
        act(&mut host,GuestAct::RaceTug);
        let until=host.world().resource::<Game>().race.racers[&PLAYER_ID].tug_until;
        assert!(until>0.0);
        act(&mut host,GuestAct::RaceTug);
        assert_eq!(host.world().resource::<Game>().race.racers[&PLAYER_ID].tug_until,until);
        act(&mut host,GuestAct::Carry{pressed:true});
        let g=host.world().resource::<Game>();assert_eq!(g.smoko.carries[&id].victim,PLAYER_ID);
        assert_eq!(g.board.score(id),0);
        let snap=build_world(g,&Yard::default(),1,-1.0,&[]);
        let bytes=bbq_core::net::Msg::World(Box::new(snap)).encode();
        let bbq_core::net::Msg::World(snap)=bbq_core::net::Msg::decode(&bytes).unwrap() else{panic!()};
        let mut guest=app();let mut gg=guest.world_mut().resource_mut::<Game>();
        apply_world(&mut gg,&mut Yard::default(),&snap,2,"Host");
        assert_eq!(gg.smoko.carries[&PLAYER_ID].victim,REMOTE_ID_BASE+1);
        assert!(gg.race.racers[&(REMOTE_ID_BASE+1)].tug_until>gg.now);
        assert!(gg.race.racers[&(REMOTE_ID_BASE+1)].return_to.is_some());
        assert!(gg.smoko.guest_carrying);
        drop(gg);
        // Outside Race, the same tug request has no effect.
        {let mut g=host.world_mut().resource_mut::<Game>();g.rules.mode=GameMode::FreeForAll;g.race.tug_ready.clear();g.race.racers.get_mut(&PLAYER_ID).unwrap().tug_until=0.0;}
        act(&mut host,GuestAct::RaceTug);
        assert_eq!(host.world().resource::<Game>().race.racers[&PLAYER_ID].tug_until,0.0);
    }

    #[test]
    fn guest_bare_hit_can_be_followed_by_smoko_pickup_and_is_rate_limited() {
        let mut app=host_with_a_guest();let id=REMOTE_ID_BASE+2;
        {let mut g=app.world_mut().resource_mut::<Game>();g.options.adult=true;g.rules.mode=GameMode::Smoko;g.world.clear();}
        app.world_mut().resource_mut::<Player>().mover=bbq_core::movement::Mover::new(8.0,-1.5);
        act(&mut app,GuestAct::BareSlap);
        {let mut g=app.world_mut().resource_mut::<Game>();assert_eq!(g.me.body.stun,melee::SILLY_STUN);g.me.body.tick(1.0);}
        act(&mut app,GuestAct::BareSlap);
        assert_eq!(app.world().resource::<Game>().me.body.stun,1.5,"replayed input cannot reset stun");
        // Contact is grounded and in reach after the shove lands; carrying uses its existing rules.
        {let mut p=app.world_mut().resource_mut::<Player>();p.mover.y=0.0;}
        act(&mut app,GuestAct::Carry{pressed:true});
        assert_eq!(app.world().resource::<Game>().smoko.carries[&id].victim,PLAYER_ID);
    }

    #[test]
    fn guest_bare_hit_rejects_invalid_requests_and_notifies_remote_victims() {
        for invalid in 0..6 {
            let mut app=host_with_a_guest();
            app.world_mut().resource_mut::<Player>().mover=bbq_core::movement::Mover::new(8.0,-1.5);
            {let mut g=app.world_mut().resource_mut::<Game>();g.options.adult=true;g.world.clear();
                match invalid {0=>g.options.adult=false,1=>g.rules.phase=Phase::Countdown,
                    2=>g.dummies.iter_mut().find(|d|d.remote.is_some()).unwrap().body.stun=1.0,
                    3=>g.dummies.iter_mut().find(|d|d.remote.is_some()).unwrap().face=0.0,_=>{}}
            }
            if invalid==4 {give_guest(&mut app,ItemKind::Teddy,None);}
            if invalid==5 {app.world_mut().resource_mut::<Player>().mover.x=20.0;}
            act(&mut app,GuestAct::BareSlap);assert_eq!(app.world().resource::<Game>().me.body.stun,0.0);
        }
        // Host empty-handed hit must send the same stun to the guest who was hit.
        let mut app=host_with_a_guest();
        {let mut p=app.world_mut().resource_mut::<Player>();p.mover=bbq_core::movement::Mover::new(8.0,1.5);p.yaw=0.0;}
        let mut p=app.world_mut().remove_resource::<Player>().unwrap();
        let mut g=app.world_mut().resource_mut::<Game>();g.options.adult=true;g.slots.clear();
        crate::life::bare_slap(&mut g,&mut p);
        assert!(g.net_hits.iter().any(|(id,h)|*id==REMOTE_ID_BASE+2 && matches!(h,HitMsg::Slap{stun,..} if *stun==melee::SILLY_STUN)));
    }

    #[test]
    fn family_guest_can_slap_after_stowing_one_item_and_keeps_it() {
        let mut host = host_with_a_guest();
        let item = give_guest(&mut host, ItemKind::Teddy, None);
        host.world_mut().resource_mut::<Player>().mover = bbq_core::movement::Mover::new(8.0, -1.5);
        host.world_mut().resource_mut::<Game>().options.adult = false;
        act(&mut host, GuestAct::BareSlap);
        assert_eq!(host.world().resource::<Game>().me.body.stun, 0.0);

        act(&mut host, GuestAct::Select { item: 0 });
        act(&mut host, GuestAct::BareSlap);
        let g = host.world().resource::<Game>();
        assert_eq!(g.me.body.stun, melee::SILLY_STUN);
        assert!(g.fx.iter().any(|cue| cue.kind == FxKind::PalmSlap));
        assert_eq!(g.world.items[&item].holder, Some(REMOTE_ID_BASE + 2));
        assert!(g.dummies.iter().find(|d| d.id == REMOTE_ID_BASE + 2).unwrap().bot.slots.hands_selected());
    }

    #[test]
    fn empty_guest_click_sends_only_host_resolved_bare_action() {
        let mut a=app();let mut p=a.world_mut().remove_resource::<Player>().unwrap();
        let mut g=a.world_mut().resource_mut::<Game>();g.options.adult=true;g.slots.clear();g.rules.phase=Phase::Play;
        let mut w=Wanted::default();w.throw_down=true;guest_hands(&mut g,&mut p,&mut w,1.0/60.0);
        assert_eq!(g.net_acts,vec![GuestAct::BareSlap]);
        w.throw_down=true;guest_hands(&mut g,&mut p,&mut w,1.0/60.0);assert_eq!(g.net_acts.len(),1);
    }

    #[test]
    fn a_guests_slap_hits_the_person_in_front_of_them() {
        let mut app = host_with_a_guest_and(1);
        let id = give_guest(&mut app, ItemKind::Steak, None);
        // a bot 1.5 m in front of them (they look along -z); the host's own player is elsewhere
        app.world_mut().resource_mut::<Player>().mover = bbq_core::movement::Mover::new(-20.0, 10.0);
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.options.bots_on = false;
            let b = g.dummies.iter_mut().find(|d| d.remote.is_none()).unwrap();
            b.mover.x = 8.0;
            b.mover.z = -1.5;
            g.world.items.get_mut(&id).unwrap().holder = Some(REMOTE_ID_BASE + 2);
        }
        act(&mut app, GuestAct::Slap { item: id });
        let g = app.world().resource::<Game>();
        let bot = g.dummies.iter().find(|d| d.remote.is_none()).unwrap();
        assert!(bot.body.stun > 0.5, "stunned ({})", bot.body.stun);
        assert_eq!(g.board.score(REMOTE_ID_BASE + 2), 50, "the guest is paid for it");
        // and they cannot swing again at once
        let before = g.board.score(REMOTE_ID_BASE + 2);
        act(&mut app, GuestAct::Slap { item: id });
        assert_eq!(app.world().resource::<Game>().board.score(REMOTE_ID_BASE + 2), before);
    }

    #[test]
    fn being_hit_online_is_told_to_the_person_hit() {
        let mut app = host_with_a_guest();
        // the host's own player throws a teddy straight at the guest, 6 m away
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            let mut rng = bbq_core::rng::Rng::new(2);
            let id = g.world.spawn(ItemKind::Teddy, 8.0, 6.0, false, &mut rng);
            g.world.give(id, PLAYER_ID);
            g.world.throw(id, PLAYER_ID, V3::new(8.0, 1.2, 4.0), V3::new(0.0, 1.5, -14.0), 0.5, true);
        }
        for _ in 0..40 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let g = app.world().resource::<Game>();
        let guest = REMOTE_ID_BASE + 2;
        assert!(
            g.net_hits.iter().any(|(who, h)| *who == guest && matches!(h, HitMsg::Item { kind, .. } if ItemKind::ALL[*kind as usize] == ItemKind::Teddy)),
            "{:?}",
            g.net_hits
        );
        assert_eq!(g.board.get(PLAYER_ID).map(|s| s.hits), Some(1), "and the thrower scored");
    }

    #[test]
    fn a_slap_on_a_guest_is_told_to_them() {
        let mut app = host_with_a_guest_and(1);
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            let i = g.dummies.iter().position(|d| d.remote.is_some()).unwrap();
            let fx = melee::dildo_slap(&melee::DildoRoll { pose: SlapKind::Cartwheel, crit: false, down: 3.5 });
            note_slap(&mut g, i, V3::new(1.0, 0.0, 0.0), &fx);
            // bots are not told anything
            if let Some(b) = g.dummies.iter().position(|d| d.remote.is_none()) {
                note_slap(&mut g, b, V3::new(1.0, 0.0, 0.0), &fx);
            }
        }
        let g = app.world().resource::<Game>();
        assert_eq!(g.net_hits.len(), 1);
        assert!(matches!(&g.net_hits[0].1, HitMsg::Slap { down: Some((1, d)), .. } if (*d - 3.5).abs() < 1e-5));
    }

    #[test]
    fn a_guest_is_knocked_about_when_the_host_says_so() {
        let mut guest = app();
        let mut p = guest.world_mut().remove_resource::<Player>().unwrap();
        let (x0, vy0) = (p.mover.x, p.mover.vy);
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            apply_hit(&mut g, &mut p, &HitMsg::Item { kind: kind_code(ItemKind::Stubby), dir: (1.0, 0.0, 0.0), flatten: false });
            assert!(g.me.body.stun > 0.0, "stunned");
            assert!(p.mover.vx > 1.0, "shoved the way it was going ({})", p.mover.vx);
            let _ = (x0, vy0);
            apply_hit(&mut g, &mut p, &HitMsg::Slap { dir: (0.0, 0.0, 1.0), knock: 13.0, up: 5.5, stun: 0.5, dizzy: 0.0, down: Some((0, 3.5)) });
            assert!(g.me.body.is_down(), "flattened by the dildo");
        }
        // nonsense is ignored
        let mut g = guest.world_mut().resource_mut::<Game>();
        apply_hit(&mut g, &mut p, &HitMsg::Item { kind: 200, dir: (0.0, 0.0, 1.0), flatten: false });
    }

    #[test]
    fn a_guests_throw_is_sent_to_the_host_and_the_item_leaves_their_hand() {
        let mut guest = app();
        let id = {
            let mut g = guest.world_mut().resource_mut::<Game>();
            g.mirror = true;
            g.world.clear();
            g.rules.phase = Phase::Play;
            let mut rng = bbq_core::rng::Rng::new(9);
            let id = g.world.spawn(ItemKind::Teddy, 8.0, 0.0, false, &mut rng);
            g.world.give(id, PLAYER_ID);
            g.slots.add(id);
            id
        };
        // wind up for a while, then let go
        guest.world_mut().resource_mut::<Wanted>().throw_down = true;
        for _ in 0..30 {
            guest.world_mut().run_schedule(FixedUpdate);
        }
        assert!(guest.world().resource::<Game>().wind.charging, "winding up");
        assert!(!guest.world().resource::<Game>().local_throw_sound);
        guest.world_mut().resource_mut::<Wanted>().throw_up = true;
        guest.world_mut().run_schedule(FixedUpdate);
        let g = guest.world().resource::<Game>();
        let sent: Vec<&GuestAct> = g.net_acts.iter().collect();
        assert!(matches!(sent.as_slice(), [GuestAct::Charge { item: start, pressed:true }, GuestAct::Throw { item, charge, .. }] if *start==id && *item == id && *charge > 0.2), "{sent:?}");
        assert!(g.slots.is_empty(), "the hand is empty at once");
        assert!(g.local_throw_sound, "the cue is ready before a host snapshot arrives");
        // the host's next picture still says we hold it: it must not jump back into the hand
        let snap = {
            let host = busy_host();
            let hg = host.world().resource::<Game>();
            let mut s = build_world(hg, &bbq_core::yard::Yard::default(), 1, 0.0, &[]);
            s.items = vec![ItemSnap { id, kind: kind_code(ItemKind::Teddy), variant: 255, state: STATE_HELD, holder: 3, pos: (8.0, 1.0, 0.0), vel: (0.0, 0.0, 0.0), ground_y: 0.0, team: 255, uses: 255 }];
            s
        };
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            let mut yard = bbq_core::yard::Yard::default();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            assert!(g.slots.is_empty(), "not yet: the host has not caught up");
        }
        // after a moment, if the host still says so, it is ours again
        for _ in 0..60 {
            guest.world_mut().run_schedule(FixedUpdate);
        }
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            let mut yard = bbq_core::yard::Yard::default();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            assert_eq!(g.slots.selected(), Some(id));
        }
    }

    #[test]
    fn guest_snapshot_acquisition_preserves_local_selection() {
        let mut host=host_with_a_guest();
        let guest_id=REMOTE_ID_BASE+2;
        let first={
            let mut g=host.world_mut().resource_mut::<Game>();
            let mut rng=bbq_core::rng::Rng::new(71);
            let id=g.world.spawn(ItemKind::Teddy,8.,0.,false,&mut rng);
            g.world.give(id,guest_id);
            g.dummies.iter_mut().find(|d|d.id==guest_id).unwrap().bot.slots.add(id);
            id
        };
        let mut guest=app();
        let mut yard=Yard::default();
        let snapshot=|host: &App,seq|build_world(host.world().resource::<Game>(), &Yard::default(),seq,-1.,&[]);
        let snap=snapshot(&host,1);
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        let second={
            let mut g=host.world_mut().resource_mut::<Game>();
            let mut rng=bbq_core::rng::Rng::new(72);
            let id=g.world.spawn(ItemKind::WaterBalloon,8.,0.,false,&mut rng);
            g.world.give(id,guest_id);
            assert!(crate::game::accept_caught_item(&mut g,guest_id,id,V3::new(8.,0.3,0.)));
            id
        };
        let snap=snapshot(&host,2);
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        let mut g=guest.world_mut().resource_mut::<Game>();
        assert_eq!(g.slots.ids(),&[first,second]);
        assert_eq!(g.slots.selected(),Some(first));
        g.slots.swap(1);
        apply_world(&mut g,&mut yard,&snap,2,"Host");
        assert_eq!(g.slots.selected(),Some(second));
        drop(g);
        let overflow={
            let mut g=host.world_mut().resource_mut::<Game>();
            let mut rng=bbq_core::rng::Rng::new(73);
            let id=g.world.spawn(ItemKind::Teddy,8.,0.,false,&mut rng);
            g.world.give(id,guest_id);
            assert!(crate::game::accept_caught_item(&mut g,guest_id,id,V3::new(8.,0.3,0.)));
            id
        };
        let snap=snapshot(&host,3);
        apply_world(&mut guest.world_mut().resource_mut::<Game>(),&mut yard,&snap,2,"Host");
        let g=guest.world().resource::<Game>();
        assert_eq!(g.slots.ids(),&[first,second]);
        assert_eq!(g.slots.selected(),Some(second));
        assert_eq!(g.world.items[&overflow].holder,None);
    }

    #[test]
    fn a_guest_sees_what_the_host_says_they_hold() {
        let mut guest = app();
        let snap = {
            let host = busy_host();
            let hg = host.world().resource::<Game>();
            let mut s = build_world(hg, &bbq_core::yard::Yard::default(), 1, 0.0, &[]);
            s.items = vec![
                ItemSnap { id: 7, kind: kind_code(ItemKind::Dildo), variant: 4, state: STATE_HELD, holder: 3, pos: (0.0, 1.0, 0.0), vel: (0.0, 0.0, 0.0), ground_y: 0.0, team: 255, uses: 3 },
                ItemSnap { id: 8, kind: kind_code(ItemKind::Teddy), variant: 255, state: STATE_HELD, holder: 3, pos: (0.0, 1.0, 0.0), vel: (0.0, 0.0, 0.0), ground_y: 0.0, team: 255, uses: 255 },
                ItemSnap { id: 9, kind: kind_code(ItemKind::Steak), variant: 255, state: STATE_HELD, holder: 1, pos: (0.0, 1.0, 0.0), vel: (0.0, 0.0, 0.0), ground_y: 0.0, team: 255, uses: 3 },
            ];
            s
        };
        let mut g = guest.world_mut().resource_mut::<Game>();
        let mut yard = bbq_core::yard::Yard::default();
        apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
        assert_eq!(g.slots.ids(), &[7, 8], "what the host says guest number 3 holds");
        assert_eq!(g.slots.selected(), Some(7), "the first item stays equipped when reserve arrives");
        // somebody else's steak is on the host's puppet, not in our hands
        assert_eq!(g.world.items[&9].holder, Some(REMOTE_ID_BASE + 1));
        // a swap by us stays when the next picture arrives with nothing new
        g.slots.swap(1);
        let kept = g.slots.selected();
        apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
        assert_eq!(g.slots.selected(), kept);
    }

    #[test]
    fn the_whistle_opens_the_results_for_guests_too() {
        let host = busy_host();
        let hg = host.world().resource::<Game>();
        let hy = host.world().resource::<crate::yard_scene::YardRes>().0.clone();
        let mut snap = build_world(hg, &hy, 1, -1.0, &[]);
        snap.round.features |= FEAT_TIMED;
        snap.round.phase = Phase::Play.index();
        let mut guest = app();
        {
            let mut g = guest.world_mut().resource_mut::<Game>();
            let mut yard = bbq_core::yard::Yard::default();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            assert!(g.round.results.is_none(), "still playing");
            // the host's scores at the whistle: the host (net 1) 250, bot 101 on -50
            snap.round.phase = Phase::Results.index();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            let r = g.round.results.as_ref().expect("results are worked out from the host's scores");
            assert!(r.lines[0].contains("wins the round"), "{:?}", r.lines);
            assert_eq!(r.winner, Some(bbq_core::matchflow::Key::Player(REMOTE_ID_BASE + 1)), "the host won");
            assert!(g.round.panel_in > 0.0);
            // another picture of the same whistle does not work them out again
            let wins = g.round.mtch.wins.clone();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            assert_eq!(g.round.mtch.wins, wins);
            // and the next round clears them
            snap.round.phase = Phase::Countdown.index();
            apply_world(&mut g, &mut yard, &snap, 3, "Marcus");
            assert!(g.round.results.is_none());
        }
    }

    #[test]
    fn the_host_sends_only_new_feed_lines() {
        let host = busy_host();
        let g = host.world().resource::<Game>();
        let y = host.world().resource::<crate::yard_scene::YardRes>().0.clone();
        assert_eq!(build_world(g, &y, 1, -1.0, &[]).feed.len(), 1);
        let after = g.feed.last().unwrap().1;
        assert!(build_world(g, &y, 2, after, &[]).feed.is_empty());
    }
}


// ------------------------------------------------------------------ the guest's hands

/// A guest's hands: winding up, swapping, dropping and slapping feel the same as in your own
/// yard, but what you do is sent to the host (`Game::net_acts`) instead of done here. The host's
/// next picture then shows the result (your item in the air, the other person knocked over).
pub fn guest_hands(g: &mut Game, p: &mut Player, wanted: &mut Wanted, dt: f32) {
    if matches!(g.rules.mode, GameMode::Smoko | GameMode::Heist) {
        if std::mem::take(&mut wanted.grab_pressed) { g.net_acts.push(GuestAct::Carry {pressed:true}); }
        if std::mem::take(&mut wanted.grab_released) { g.net_acts.push(GuestAct::Carry {pressed:false}); }
        g.prompt = if g.now < g.smoko.guest_until {"Being carried or thrown — the host controls your landing"} else if g.smoko.guest_carrying {"Deliver to SMOKO • Tap F: drop • Hold F, release: throw"} else {"SMOKO: Knock someone down → F to pick up → deliver (+100)"}.into();
    }
    if g.rules.mode == GameMode::Heist {
        g.prompt = crate::smoko_mode::carry_prompt(g);
        if g.prompt.is_empty() { g.prompt = crate::heist_quest::prompt(g, p).unwrap_or_default(); }
        if std::mem::take(&mut wanted.interact_pressed) && let Some(item) = g.slots.selected() {
            g.net_acts.push(GuestAct::HeistDrink { item });
        }
    }
    let now = g.now;
    crate::wheelbarrow::read(g,p,wanted);
    if let Some(prompt) = crate::wheelbarrow::prompt(g,p) { g.prompt = prompt.into(); }
    else if crate::wheelbarrow::available(g.rules.mode) && g.prompt.starts_with("Wheelbarrow") { g.prompt.clear(); }
    g.catcher.tick(dt);
    let before = g.slots.selected();
    if wanted.swap != 0 {
        if g.slots.cycle_player(wanted.swap) {
            g.wind.cancel();
        }
        wanted.swap = 0;
    }
    if let Some(s) = wanted.slot.take()
        && g.slots.select_slot(s)
    {
        g.wind.cancel();
    }
    if g.slots.selected() != before {
        g.net_acts.push(GuestAct::Select { item: g.slots.selected().unwrap_or(0) });
    }
    let in_play = g.rules.in_play();
    // G: throw it away
    if std::mem::take(&mut wanted.drop_held)
        && g.rules.phase != Phase::Countdown
        && g.me.body.stun <= 0.0
        && let Some(id) = g.slots.selected()
        && !crate::wheelbarrow::issued(g,id)
    {
        gone(g, id);
        g.wind.cancel();
        g.net_acts.push(GuestAct::Drop { item: id });
    }
    let selected_kind = g.slots.selected().and_then(|id| g.world.items.get(&id)).map(|i| i.kind);
    let situation = Situation {
        can_act: in_play && g.me.body.fall_t <= 0.0 && !g.charge.falls.contains_key(&PLAYER_ID),
        stunned_standing: g.me.body.stun > 0.0 && g.me.body.down_t <= 0.0,
        drinking: g.me.drunk.is_drinking(),
        at_smoko: false,
        carrying_someone: g.smoko.guest_carrying,
    };
    if std::mem::take(&mut wanted.throw_down) {
        match g.wind.press(now, selected_kind, &situation) {
            Press::SlapNow => guest_slap(g),
            Press::Refused(hands::Refuse::NothingHeld) => {
                if (g.slots.hands_selected() || g.options.adult && g.slots.is_empty()) && g.life.slap.ready(now,false) {
                    g.life.slap.mark(now);g.life.me_swing=melee::SWING_TIME;
                    g.net_acts.push(GuestAct::BareSlap);
                }
            }
            Press::Charging => crate::charge::send_start(g),
            Press::Refused(_) => {}
        }
    }
    g.wind.tick(dt, selected_kind); // host decides overhold and drops
    if std::mem::take(&mut wanted.throw_up) {
        match g.wind.release(now, selected_kind, situation.can_act) {
            Release::Throw { charge } => {
                if let (Some(id), Some(kind)) = (g.slots.selected(), selected_kind) {
                    let vel = hands::throw_velocity(
                        crate::game::aim_dir(p.yaw, p.pitch),
                        kind.def().speed,
                        charge,
                        V3::new(p.mover.vx, 0.0, p.mover.vz),
                    );
                    let start = crate::game::hand_pos(p);
                    g.net_acts.push(GuestAct::Throw {
                        item: id,
                        from: (start.x, start.y, start.z),
                        vel: (vel.x, vel.y, vel.z),
                        charge,
                    });
                    g.local_throw_sound = true;
                    gone(g, id);
                }
            }
            Release::Slap => guest_slap(g),
            Release::Nothing => {}
        }
    }
    if std::mem::take(&mut wanted.catch) {
        let can = in_play && g.me.body.stun <= 0.0;
        g.catcher.press(can);
        if can {
            g.net_acts.push(GuestAct::Catch);
        }
    }
}

/// The item is out of our hands (thrown or dropped); until the host says so, do not show it.
fn gone(g: &mut Game, id: u32) {
    g.slots.remove(id);
    let until = g.now + 0.7;
    g.pending_gone.push((id, until));
}

/// Swing what is in the hand (if it is time to).
fn guest_slap(g: &mut Game) {
    let Some(id) = g.slots.selected() else { return };
    let Some(item) = g.world.items.get(&id) else { return };
    if item.kind.def().melee == Melee::None {
        return;
    }
    let mul = item.variant.filter(|_| item.kind == ItemKind::Dildo).map_or(1.0, |v| v.def().swing);
    if !(g.rules.in_play() && g.me.body.stun <= 0.0 && g.me.body.fall_t <= 0.0 && g.life.slap.ready_scaled(g.now, true, mul)) {
        return;
    }
    g.life.slap.mark(g.now);
    g.life.me_swing = melee::SWING_TIME * mul;
    g.net_acts.push(GuestAct::Slap { item: id });
}

/// The host says we were hit: knock our own blob about the same way.
pub fn apply_hit(g: &mut Game, p: &mut Player, hit: &HitMsg) {
    g.me.drunk.cancel_drink();
    g.wind.cancel();
    match hit {
        HitMsg::Smoko { pos, vel, locked, carrying } => {
            if !matches!(g.rules.mode,GameMode::Smoko|GameMode::Race|GameMode::Heist) { return; }
            p.mover.x=pos.0; p.mover.y=pos.1; p.mover.z=pos.2;
            p.mover.vx=vel.0; p.mover.vy=vel.1; p.mover.vz=vel.2;
            p.mover.grounded=pos.1<=0.01;
            g.smoko.guest_until=if *locked {g.now+0.3} else {0.0};
            g.smoko.guest_carrying=*carrying;
            if *locked { g.me.body.down_t=0.3; } else if matches!(g.rules.mode, GameMode::Smoko | GameMode::Heist) {g.me.body=Default::default();} else {g.me.body.down_t=0.0;g.me.body.stun=0.0;}
        }
        HitMsg::Item { kind, dir, flatten } => {
            let spirit = *kind >= 100;
            let Some(&kind) = ItemKind::ALL.get((*kind % 100) as usize) else { return };
            let mut item = Item::new(0, kind, V3::ZERO);
            item.bottle = spirit.then_some(bbq_core::items::Bottle::Spirit);
            let dir = V3::new(dir.0, dir.1, dir.2);
            // Balloons use absolute host snapshot status, not a timer-start message.
            if kind == ItemKind::WaterBalloon { return; }
            let res = bbq_core::hitting::apply_item_hit(&mut g.me.body, &mut p.mover, &item, dir, *flatten);
            crate::smoko_mode::extend_knockdown(g.rules.mode, &mut g.me.body, res.effect.knocked_down);
            p.shake = p.shake.max(bbq_core::feel::shake(item.knock()));
        }
        HitMsg::Slap { dir, knock, up, stun, dizzy, down } => {
            let dir = V3::new(dir.0, dir.1, dir.2);
            let fx = SlapEffect {
                knock: *knock,
                up: *up,
                stun: *stun,
                dizzy: *dizzy,
                down: down.map(|(pose, secs)| {
                    (
                        match pose {
                            0 => SlapKind::SentFlying,
                            1 => SlapKind::Cartwheel,
                            _ => SlapKind::Timber,
                        },
                        crate::smoko_mode::knockdown_time(g.rules.mode, secs),
                    )
                }),
                tumble: false,
            };
            melee::apply(&mut g.me.body, &mut p.mover, dir, &fx);
            p.shake = p.shake.max(0.25);
        }
    }
}

// ------------------------------------------------------------------ the host does what guests ask

/// The host noted that somebody playing online was slapped: tell them.
pub fn note_slap(g: &mut Game, i: usize, dir: V3, fx: &SlapEffect) {
    let d = &g.dummies[i];
    if d.remote.is_none() {
        return;
    }
    let down = fx.down.map(|(pose, secs)| {
        (
            match pose {
                SlapKind::SentFlying => 0u8,
                SlapKind::Cartwheel => 1,
                SlapKind::Timber => 2,
            },
            secs,
        )
    });
    let id = d.id;
    g.net_hits.push((id, HitMsg::Slap { dir: (dir.x, dir.y, dir.z), knock: fx.knock, up: fx.up, stun: fx.stun, dizzy: fx.dizzy, down }));
}

/// Somebody playing online walks over things and picks them up, like anybody else.
pub fn puppet_pickup(g: &mut Game, i: usize) {
    let d = &g.dummies[i];
    if d.body.stun > 0.0 || g.rules.phase == Phase::Countdown || d.seat.is_some() || d.dragged.is_some() {
        return;
    }
    let (id, pos, held) = (d.id, V3::new(d.mover.x, d.mover.y, d.mover.z), d.bot.slots.len());
    // a person, not a bot: bots leave the slapping things alone, people take everything
    if let Some(item) = crate::heist_app::try_pickup(g, id, pos, held, false, false) {
        g.world.give(item, id);
        g.dummies[i].bot.slots.add(item);
    }
}

/// Do what a guest asked, as far as the rules allow.
pub fn apply_guest_act(g: &mut Game, p: &mut Player, net_id: u32, act: &GuestAct) {
    let Some(i) = g.dummies.iter().position(|d| d.remote.as_ref().is_some_and(|r| r.net_id == net_id)) else { return };
    if std::env::args().any(|a| a == "--net-debug") {
        println!("NET-HOST guest {net_id} asked: {act:?}");
    }
    let id = g.dummies[i].id;
    if let GuestAct::Wheelbarrow { push } = act {
        crate::wheelbarrow::input(g,p,id,*push);
        return;
    }
    if let GuestAct::Drop { item } = act && crate::wheelbarrow::issued(g,*item) { return; }
    if let GuestAct::RaceRole{thrower}=act {
        if !g.round.timed || g.rules.phase==Phase::Results {g.race.choices.insert(id,if *thrower{crate::race::Role::Thrower}else{crate::race::Role::Racer});}
        return;
    }
    if let GuestAct::Charge{item,pressed}=act {crate::charge::request(g,id,*item,*pressed);return;}
    // Clamp both charge reward and launch speed to time observed by the host.
    let authoritative;
    let act=if let GuestAct::Throw{item,from,vel,charge}=act {
        let elapsed=g.charge.starts.get(&id).filter(|(held,_)|held==item).map_or(0.0,|(_,t)|(g.now-*t).max(0.0));
        if let Some(kind)=g.world.items.get(item).map(|it|it.kind) {
            let c=charge.min((elapsed/kind.def().charge).clamp(0.0,1.0));
            let v=V3::new(vel.0,vel.1,vel.2);if v.len()>kind.def().speed+8.0{return;}let max=kind.def().speed*(0.42+0.58*c)+g.dummies[i].mover.speed()*0.3;
            let v=if v.len()>max {v.normalised()*max}else{v};
            authoritative=GuestAct::Throw{item:*item,from:*from,vel:(v.x,v.y,v.z),charge:c};&authoritative
        }else{act}
    }else{act};
    if matches!(act,GuestAct::Throw{..}|GuestAct::Drop{..}|GuestAct::Select{..}|GuestAct::Slap{..}) {g.charge.starts.remove(&id);g.dummies[i].bot.winding=false;g.dummies[i].bot.wind_progress=0.0;}
    if g.rules.mode==GameMode::Race {
        match act {
            GuestAct::Carry{pressed}=>crate::smoko_mode::input(g,p,id,*pressed),
            GuestAct::RaceTug=>crate::race::tug(g,p,id),
            _=>crate::race::guest_act(g,i,act),
        }
        return;
    }
    let now = g.now;
    let in_play = g.rules.in_play();
    let can_act = in_play && !g.smoko.carries.contains_key(&id) && g.dummies[i].body.stun <= 0.0 && !g.dummies[i].body.is_down() && g.dummies[i].seat.is_none();
    let holds = |g: &Game, item: u32| g.dummies[i].bot.slots.ids().contains(&item);
    match act {
        GuestAct::HeistDrink { item } => {
            if can_act && holds(g, *item) {
                let pos = V3::new(g.dummies[i].mover.x, g.dummies[i].mover.y, g.dummies[i].mover.z);
                crate::heist_quest::hand_over(g, id, pos, *item);
            }
        }
        GuestAct::Charge{..} | GuestAct::RaceRole {..} | GuestAct::RaceTug | GuestAct::Wheelbarrow{..} => {},
        GuestAct::BareSlap => {if can_act {crate::life::guest_bare_slap(g,p,i);}},
        GuestAct::Carry { pressed } => crate::smoko_mode::input(g,p,id,*pressed),
        GuestAct::Select { item } => {
            let slots = &mut g.dummies[i].bot.slots;
            if *item == 0 {
                slots.select_hands();
            } else if let Some(n) = slots.ids().iter().position(|x| x == item) {
                slots.select_slot(n);
            }
        }
        GuestAct::Catch => {
            if in_play && g.dummies[i].body.stun <= 0.0 {
                g.dummies[i].bot.catcher.press(true);
            }
        }
        GuestAct::Drop { item } => {
            if holds(g, *item) && g.rules.phase != Phase::Countdown {
                let d = &g.dummies[i];
                let f = (d.face.sin(), d.face.cos());
                let at = V3::new(d.mover.x + f.0 * 0.7, d.mover.y + 1.1, d.mover.z + f.1 * 0.7);
                g.dummies[i].bot.slots.remove(*item);
                g.world.drop_item(*item, at, Some((id, now + hands::OVERHOLD_BLOCK)));
                if let Some(it) = g.world.items.get_mut(item) {
                    it.vel = V3::new(f.0 * 2.2, 1.0, f.1 * 2.2);
                }
            }
        }
        GuestAct::Throw { item, from, vel, charge } => {
            if !can_act || !holds(g, *item) {
                return;
            }
            let d = &g.dummies[i];
            let start = V3::new(from.0, from.1, from.2);
            // the throw has to start roughly where we last saw them
            if (start.x - d.mover.x).hypot(start.z - d.mover.z) > MAX_THROW_START {
                return;
            }
            if g.world.throw(*item, id, start, V3::new(vel.0, vel.1, vel.2), *charge, true) {
                g.dummies[i].bot.slots.remove(*item);
                g.board.count_throw(id);
                g.dummies[i].anim.feel.weight=g.world.items.get(item).map_or(0.5, |it| bbq_core::feel::weight(it.kind));
                g.dummies[i].anim.start_swing();
                g.dummies[i].bot.swing_t = melee::SWING_TIME;
            }
        }
        GuestAct::Slap { item } => {
            let mul = g.world.items.get(item).filter(|it| it.kind == ItemKind::Dildo).and_then(|it| it.variant).map_or(1.0, |v| v.def().swing);
            if !can_act || !holds(g, *item) || now - g.dummies[i].net_slap_at < 0.4 * mul {
                return;
            }
            let Some(kind) = g.world.items.get(item).map(|it| it.kind) else { return };
            if kind.def().melee == Melee::None {
                return;
            }
            g.dummies[i].net_slap_at = now;
            // make it the item in their hand, then swing it at whoever is in front of them
            let slots = &mut g.dummies[i].bot.slots;
            if let Some(n) = slots.ids().iter().position(|x| x == item) {
                slots.select_slot(n);
            }
            let d = &g.dummies[i];
            let me = V3::new(d.mover.x, d.mover.y, d.mover.z);
            let face = (d.face.sin(), d.face.cos());
            let mut cands: Vec<melee::Candidate> = g
                .dummies
                .iter()
                .filter(|o| o.id != id)
                .map(|o| melee::Candidate {
                    id: o.id,
                    pos: V3::new(o.mover.x, o.mover.y, o.mover.z),
                    down_t: o.body.down_t.max(o.body.fall_t),
                    at_smoko: o.seat.is_some(),
                    teammate: g.teams.same_team(id, o.id),
                })
                .collect();
            cands.push(melee::Candidate {
                id: PLAYER_ID,
                pos: V3::new(p.mover.x, p.mover.y, p.mover.z),
                down_t: g.me.body.down_t.max(g.me.body.fall_t),
                at_smoko: g.life.seated.is_some(),
                teammate: g.teams.same_team(id, PLAYER_ID),
            });
            let reach = melee::REACH * g.world.items.get(item).filter(|it| it.kind == ItemKind::Dildo).and_then(|it| it.variant).map_or(1.0, |v| v.def().reach);
            let sw = match melee::pick_target_reach(me, face, &cands, g.rules.friendly_fire, reach) {
                Some(v) => bbq_core::bots::Swing::At(v),
                None => bbq_core::bots::Swing::Air,
            };
            crate::bots_app::swing(g, p, i, sw);
        }
    }
}
