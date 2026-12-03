//! How a player has customised their blob (Marcus, 6 Oct 2026): mouth, eyebrows, hair, legs
//! (8 Oct 2026) and the colours of the body, singlet, thongs, hair and brows. Looks only:
//! nothing here changes speed or hit sizes. The body shape itself is `Character`.
//!
//! Colours are picked from small palettes (an index each), not a free colour wheel, so every
//! blob still looks good in the yard. Saved in `settings.txt` as plain words and numbers
//! (`to_lines` / `read_line`), and sent online as 9 bytes (`to_bytes` / `from_bytes`). Anything
//! odd or old falls back to the default instead of failing.

use crate::rng::Rng;

/// One feature with a few kinds, the first always "none".
pub trait Choice: Copy + PartialEq + Sized + 'static {
    const ALL: &'static [Self];
    fn name(self) -> &'static str;
    fn index(self) -> u8 {
        Self::ALL.iter().position(|x| *x == self).unwrap_or(0) as u8
    }
    fn from_index(i: u8) -> Self {
        Self::ALL.get(i as usize).copied().unwrap_or(Self::ALL[0])
    }
    fn from_name(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|x| x.name().eq_ignore_ascii_case(s.trim()))
    }
    /// The next one along (wrapping), for the menu's arrows.
    fn step(self, dir: i32) -> Self {
        let n = Self::ALL.len() as i32;
        let i = (self.index() as i32 + dir.signum()).rem_euclid(n);
        Self::ALL[i as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mouth {
    None,
    /// A small, happy smile.
    #[default]
    Smile,
    /// A big open grin with teeth.
    Grin,
    /// A lopsided, cheeky smirk.
    Smirk,
}

impl Choice for Mouth {
    const ALL: &'static [Mouth] = &[Mouth::None, Mouth::Smile, Mouth::Grin, Mouth::Smirk];
    fn name(self) -> &'static str {
        match self {
            Mouth::None => "None",
            Mouth::Smile => "Smile",
            Mouth::Grin => "Grin",
            Mouth::Smirk => "Smirk",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Brows {
    None,
    /// Thick and straight.
    #[default]
    Flat,
    /// Thin and arched (surprised-looking).
    Arched,
    /// Big and bushy.
    Bushy,
}

impl Choice for Brows {
    const ALL: &'static [Brows] = &[Brows::None, Brows::Flat, Brows::Arched, Brows::Bushy];
    fn name(self) -> &'static str {
        match self {
            Brows::None => "None",
            Brows::Flat => "Flat",
            Brows::Arched => "Arched",
            Brows::Bushy => "Bushy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Hair {
    #[default]
    None,
    /// A little tuft sticking up on top.
    Tuft,
    /// Business at the front, party at the back.
    Mullet,
    /// A round bowl cut.
    Bowl,
}

impl Choice for Hair {
    const ALL: &'static [Hair] = &[Hair::None, Hair::Tuft, Hair::Mullet, Hair::Bowl];
    fn name(self) -> &'static str {
        match self {
            Hair::None => "None",
            Hair::Tuft => "Tuft",
            Hair::Mullet => "Mullet",
            Hair::Bowl => "Bowl",
        }
    }
}

/// Legs (C9.6, Marcus 8 Oct 2026): the blobs have none unless you pick some. Legs stand the
/// blob up a little taller; only the drawing changes, the hit sizes stay the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Legs {
    #[default]
    None,
    /// Short and stumpy.
    Stumpy,
    /// Thin stick legs.
    Skinny,
    /// Continuous length percentage; legacy presets remain readable.
    Length(u8),
}

impl Choice for Legs {
    fn index(self) -> u8 { match self {Self::None=>0,Self::Stumpy=>1,Self::Skinny=>2,Self::Length(n)=>3+n.min(100)} }
    fn from_index(i:u8)->Self {match i {0=>Self::None,1=>Self::Stumpy,2=>Self::Skinny,3..=103=>Self::from_percent(i-3),_=>Self::None}}
    const ALL: &'static [Legs] = &[Legs::None, Legs::Stumpy, Legs::Skinny];
    fn name(self) -> &'static str {
        match self {
            Legs::None => "None",
            Legs::Stumpy => "Stumpy",
            Legs::Skinny => "Skinny",
            Legs::Length(_) => "Custom",
        }
    }
}

impl Legs {
    pub const MAX_LIFT: f32 = 0.60;
    pub const DEFAULT_PERCENT: u8 = 0;
    pub fn percent(self) -> u8 { match self { Self::None=>0, Self::Stumpy=>33, Self::Skinny=>50, Self::Length(n)=>n.min(100) } }
    pub fn from_percent(n: u8) -> Self { match n.min(100) {0=>Self::None,33=>Self::Stumpy,50=>Self::Skinny,n=>Self::Length(n)} }

    /// How far the legs lift the body, head and hands (m). The feet stay on the ground.
    pub fn lift(self) -> f32 {
        match self {
            Legs::None => 0.0,
            Legs::Stumpy => 0.2,
            Legs::Skinny => 0.30,
            Legs::Length(n) => n.min(100) as f32 / 100.0 * Self::MAX_LIFT,
        }
    }

    /// How thick a leg is: its radius at the hip and at the ankle (m).
    pub fn radii(self) -> (f32, f32) {
        match self {
            Legs::None => (0.0, 0.0),
            Legs::Stumpy => (0.105, 0.09),
            Legs::Skinny | Legs::Length(_) => (0.055, 0.035),
        }
    }
}

/// Shorts (C11.3, Marcus 9 Oct 2026): none (the default), Budgies (budgie smugglers: snug
/// swimmers; they replaced the stubbies on 10 Oct 2026) or baggy Boardies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Shorts {
    #[default]
    None,
    /// Budgie smugglers: snug swimmers sitting low under the tummy.
    Budgies,
    /// Long, baggy boardies.
    Boardies,
}

impl Choice for Shorts {
    const ALL: &'static [Shorts] = &[Shorts::None, Shorts::Budgies, Shorts::Boardies];
    fn name(self) -> &'static str {
        match self {
            Shorts::None => "None",
            Shorts::Budgies => "Budgies",
            Shorts::Boardies => "Boardies",
        }
    }
}

/// Hats (C11.4, Marcus 9 Oct 2026): none (the default), a cap, a wide-brimmed Akubra or a
/// beanie. A hat covers the hair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Hat {
    #[default]
    None,
    /// A baseball cap with a peak at the front.
    Cap,
    /// A wide-brimmed bush hat.
    Akubra,
    /// A woolly beanie with a pompom.
    Beanie,
}

impl Choice for Hat {
    const ALL: &'static [Hat] = &[Hat::None, Hat::Cap, Hat::Akubra, Hat::Beanie];
    fn name(self) -> &'static str {
        match self {
            Hat::None => "None",
            Hat::Cap => "Cap",
            Hat::Akubra => "Akubra",
            Hat::Beanie => "Beanie",
        }
    }
}

/// How many bytes a look takes in the online messages.
pub const LOOK_BYTES: usize = 15;
/// How dirty the singlet and shorts are by default (0 spotless to 100 filthy; Marcus, 10 Oct 2026:
/// "make the t-shirts a little bit dirty").
pub const DIRT_DEFAULT: u8 = 30;

/// The colour palettes (0xRRGGBB). Everything but the body has 5 colours (Marcus, 9 Oct 2026); the
/// body keeps its 10 skin colours. Sun-baked but clear, picked to sit well in the yard.
pub const BODY_COLOURS: [u32; 10] = crate::finish::PALETTE.body;
pub const WORKWEAR_SINGLET: u8 = 5;
pub const SINGLET_COLOURS: [u32; 9] = [
    0xf4f1e6, 0xd63a2f, 0x2f7fe0, 0xf2c230, 0x111111, 0x536442, 0xa74f46, 0x435c8c, 0x714762,
];
pub const OUTFIT_NAMES: [&str; 7] = [
    "Bush worker", "Pool party", "Footy arvo", "Servo Workwear",
    "Picnic Regular", "Road Crew", "Dusk Runner",
];

pub fn outfit_from_flag(name: &str) -> Option<u8> {
    ["servo", "picnic", "road", "dusk"].iter().position(|&flag| flag == name).map(|i| i as u8 + 3)
}
pub const THONG_COLOURS: [u32; 5] = [0xe8443a, 0x2f8ee8, 0xf4c20d, 0x30c26b, 0xff7ab8];
pub const SHORTS_COLOURS: [u32; 5] = [0x2f5fa8, 0x1b1b1b, 0xc2a878, 0xd63a2f, 0xf2c230];
pub const HAT_COLOURS: [u32; 5] = [0xd63a2f, 0x2f5fa8, 0xc2a878, 0x1b1b1b, 0x2e9e4f];
pub const HAIR_COLOURS: [u32; 5] = [0x3b2a1a, 0xb87333, 0xe8c26a, 0x111111, 0xd9d9d9];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Appearance {
    pub mouth: Mouth,
    pub brows: Brows,
    pub hair: Hair,
    /// Indexes into the palettes above.
    pub body: u8,
    pub singlet: u8,
    pub thong: u8,
    pub hair_colour: u8,
    /// The brows' colour (from the hair palette).
    pub brow_colour: u8,
    pub legs: Legs,
    pub shorts: Shorts,
    pub shorts_colour: u8,
    pub hat: Hat,
    pub hat_colour: u8,
    /// How grubby the singlet and shorts are: 0 spotless to 100 filthy (the Dirty slider).
    pub dirt: u8,
    /// 0: squat oval, 50: original head, 100: long oval.
    pub face_length: u8,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            mouth: Mouth::Smile,
            brows: Brows::Flat,
            hair: Hair::None,
            body: 0,
            singlet: 0,
            thong: 0,
            hair_colour: 0,
            brow_colour: 0,
            legs: Legs::None,
            shorts: Shorts::None,
            shorts_colour: 0,
            hat: Hat::None,
            hat_colour: 0,
            dirt: DIRT_DEFAULT,
            face_length: 50,
        }
    }
}

/// Which palette a colour index belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    Body,
    Singlet,
    Thong,
    Hair,
    Brow,
    Shorts,
    Hat,
}

impl Palette {
    pub fn colours(self) -> &'static [u32] {
        match self {
            Palette::Body => &BODY_COLOURS,
            Palette::Singlet => &SINGLET_COLOURS,
            Palette::Thong => &THONG_COLOURS,
            Palette::Hair | Palette::Brow => &HAIR_COLOURS,
            Palette::Shorts => &SHORTS_COLOURS,
            Palette::Hat => &HAT_COLOURS,
        }
    }
}

impl Appearance {
    pub const FACE_DEFAULT:u8=50;
    pub fn face_scale(self)->f32 {let n=self.face_length.min(100) as f32; if n<=50.0 {0.75+n*0.005}else{1.0+(n-50.0)*0.012}}

    pub fn tailored_outfit(self) -> Option<u8> {
        (WORKWEAR_SINGLET..SINGLET_COLOURS.len() as u8)
            .contains(&self.singlet).then(|| self.singlet - WORKWEAR_SINGLET)
    }

    /// Outfit recipes preserve the chosen body/face/legs and only change wardrobe colours.
    pub fn outfit(mut self, preset: u8) -> Self {
        match preset {
            0 => {self.hat=Hat::Akubra;self.hat_colour=2;self.shorts=Shorts::Boardies;
                  self.shorts_colour=2;self.singlet=0;self.thong=0;self.dirt=45;}
            1 => {self.hat=Hat::Cap;self.hat_colour=1;self.shorts=Shorts::Budgies;
                  self.shorts_colour=3;self.singlet=2;self.thong=2;self.dirt=10;}
            2 => {self.hat=Hat::Beanie;self.hat_colour=3;self.shorts=Shorts::Boardies;
                  self.shorts_colour=1;self.singlet=3;self.thong=1;self.dirt=25;}
            3..=6 => {
                self.hat = Hat::None;
                self.shorts = Shorts::Boardies;
                self.shorts_colour = [1, 2, 0, 1][(preset - 3) as usize];
                self.singlet = WORKWEAR_SINGLET + preset - 3;
                self.dirt = [12, 11, 15, 7][(preset - 3) as usize];
            }
            _ => {}
        }
        self.tidy()
    }

    pub fn colour_index(&self, p: Palette) -> u8 {
        match p {
            Palette::Body => self.body,
            Palette::Singlet => self.singlet,
            Palette::Thong => self.thong,
            Palette::Hair => self.hair_colour,
            Palette::Brow => self.brow_colour,
            Palette::Shorts => self.shorts_colour,
            Palette::Hat => self.hat_colour,
        }
    }

    /// The colour itself (an out-of-range index wraps round, so it is always a real colour).
    pub fn colour(&self, p: Palette) -> u32 {
        let c = p.colours();
        c[self.colour_index(p) as usize % c.len()]
    }

    /// Move a colour along its palette (the menu's arrows), wrapping.
    pub fn step_colour(&mut self, p: Palette, dir: i32) {
        let n = p.colours().len() as i32;
        let v = ((self.colour_index(p) as i32 + dir.signum()).rem_euclid(n)) as u8;
        match p {
            Palette::Body => self.body = v,
            Palette::Singlet => self.singlet = v,
            Palette::Thong => self.thong = v,
            Palette::Hair => self.hair_colour = v,
            Palette::Brow => self.brow_colour = v,
            Palette::Shorts => self.shorts_colour = v,
            Palette::Hat => self.hat_colour = v,
        }
    }

    /// Pull every index back inside its palette (after loading or receiving).
    pub fn tidy(mut self) -> Self {
        let fix = |v: u8, p: Palette| v % p.colours().len() as u8;
        self.body = fix(self.body, Palette::Body);
        self.singlet = fix(self.singlet, Palette::Singlet);
        self.thong = fix(self.thong, Palette::Thong);
        self.hair_colour = fix(self.hair_colour, Palette::Hair);
        self.brow_colour = fix(self.brow_colour, Palette::Brow);
        self.shorts_colour = fix(self.shorts_colour, Palette::Shorts);
        self.hat_colour = fix(self.hat_colour, Palette::Hat);
        self.dirt = self.dirt.min(100);
        self.face_length = self.face_length.min(100);
        self
    }

    /// A random look (the Randomise button, and the bots). Half of them have no legs (the look
    /// Marcus likes best); legs are picked last so the rest of a bot's look is as it was.
    pub fn random(rng: &mut Rng) -> Self {
        let pick = |rng: &mut Rng, n: usize| rng.index(n) as u8;
        let mut a = Appearance {
            mouth: Mouth::from_index(pick(rng, Mouth::ALL.len())),
            brows: Brows::from_index(pick(rng, Brows::ALL.len())),
            hair: Hair::from_index(pick(rng, Hair::ALL.len())),
            body: pick(rng, BODY_COLOURS.len()),
            singlet: pick(rng, usize::from(WORKWEAR_SINGLET)),
            thong: pick(rng, THONG_COLOURS.len()),
            hair_colour: pick(rng, HAIR_COLOURS.len()),
            brow_colour: pick(rng, HAIR_COLOURS.len()),
            legs: Legs::None,
            shorts: Shorts::None,
            shorts_colour: pick(rng, SHORTS_COLOURS.len()),
            hat: Hat::None,
            hat_colour: pick(rng, HAT_COLOURS.len()),
            dirt: DIRT_DEFAULT,
            face_length: 50,
        };
        // about half wear a hat (picked after everything else so the rest of a look is as it was)
        a.hat = Hat::from_index(rng.index(6).saturating_sub(2) as u8);
        a.dirt = rng.index(81) as u8; // some clean, some grubby
        // about half wear shorts, of either kind (picked last so the rest of a look is as it was)
        a.shorts = Shorts::from_index(rng.index(4).saturating_sub(1) as u8);
        a.legs = match rng.index(4) {
            0 | 1 => Legs::None,
            2 => Legs::Stumpy,
            _ => Legs::Skinny,
        };
        a
    }

    /// `key=value` lines for `settings.txt`.
    pub fn to_lines(&self) -> String {
        format!(
            "mouth={}\nbrows={}\nhair={}\nbody_colour={}\nsinglet_colour={}\nthong_colour={}\nhair_colour={}\nbrow_colour={}\nlegs={}\nshorts={}\nshorts_colour={}\nhat={}\nhat_colour={}\ndirt={}\nleg_length={}\nface_length={}\n",
            self.mouth.name(),
            self.brows.name(),
            self.hair.name(),
            self.body,
            self.singlet,
            self.thong,
            self.hair_colour,
            self.brow_colour,
            self.legs.name(),
            self.shorts.name(),
            self.shorts_colour,
            self.hat.name(),
            self.hat_colour,
            self.dirt,
            self.legs.percent(), self.face_length
        )
    }

    /// Read one `key=value` line from `settings.txt`. Returns false if the key is not ours.
    /// A bad value leaves that part as it was.
    pub fn read_line(&mut self, key: &str, value: &str) -> bool {
        let num = |v: &str| v.trim().parse::<u8>().ok();
        match key {
            "mouth" => self.mouth = Mouth::from_name(value).unwrap_or(self.mouth),
            "brows" => self.brows = Brows::from_name(value).unwrap_or(self.brows),
            "hair" => self.hair = Hair::from_name(value).unwrap_or(self.hair),
            "body_colour" => self.body = num(value).unwrap_or(self.body),
            "singlet_colour" => self.singlet = num(value).unwrap_or(self.singlet),
            "thong_colour" => self.thong = num(value).unwrap_or(self.thong),
            "hair_colour" => self.hair_colour = num(value).unwrap_or(self.hair_colour),
            "brow_colour" => self.brow_colour = num(value).unwrap_or(self.brow_colour),
            "face_length" => { if let Some(n)=num(value) {self.face_length=n.min(100);} },
            "leg_length" => { if let Some(n)=num(value) {self.legs=Legs::from_percent(n);} },
            "legs" => self.legs = Legs::from_name(value).unwrap_or(self.legs),
            "shorts" => self.shorts = Shorts::from_name(value).unwrap_or(self.shorts),
            "shorts_colour" => self.shorts_colour = num(value).unwrap_or(self.shorts_colour),
            "hat" => self.hat = Hat::from_name(value).unwrap_or(self.hat),
            "hat_colour" => self.hat_colour = num(value).unwrap_or(self.hat_colour),
            "dirt" => self.dirt = num(value).unwrap_or(self.dirt),
            _ => return false,
        }
        *self = self.tidy();
        true
    }

    /// The look as 14 bytes, for the online messages.
    pub fn to_bytes(&self) -> [u8; LOOK_BYTES] {
        [
            self.mouth.index(),
            self.brows.index(),
            self.hair.index(),
            self.body,
            self.singlet,
            self.thong,
            self.hair_colour,
            self.brow_colour,
            self.legs.index(),
            self.shorts.index(),
            self.shorts_colour,
            self.hat.index(),
            self.hat_colour,
            self.dirt,
            self.face_length.min(100),
        ]
    }

    /// From 14 bytes; anything out of range becomes something sensible.
    pub fn from_bytes(b: [u8; LOOK_BYTES]) -> Self {
        Appearance {
            mouth: Mouth::from_index(b[0]),
            brows: Brows::from_index(b[1]),
            hair: Hair::from_index(b[2]),
            body: b[3],
            singlet: b[4],
            thong: b[5],
            hair_colour: b[6],
            brow_colour: b[7],
            legs: Legs::from_index(b[8]),
            shorts: Shorts::from_index(b[9]),
            shorts_colour: b[10],
            hat: Hat::from_index(b[11]),
            hat_colour: b[12],
            dirt: b[13],
            face_length: b[14].min(100),
        }
        .tidy()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn odd() -> Appearance {
        Appearance {
            mouth: Mouth::Smirk,
            brows: Brows::Bushy,
            hair: Hair::Mullet,
            body: 7,
            singlet: 3,
            thong: 4,
            hair_colour: 2,
            brow_colour: 4,
            legs: Legs::Skinny,
            shorts: Shorts::Boardies,
            shorts_colour: 4,
            hat: Hat::Akubra,
            hat_colour: 3,
            dirt: 72,
            face_length: 85,
        }
    }

    #[test]
    fn face_length_is_bounded_saved_and_replicated() {
        assert_eq!(Appearance::default().face_scale(),1.0);
        for n in 0..=100 {
            let a=Appearance{face_length:n,..Default::default()};
            assert_eq!(Appearance::from_bytes(a.to_bytes()),a);
            let mut b=Appearance::default();for line in a.to_lines().lines(){let(k,v)=line.split_once('=').unwrap();b.read_line(k,v);}
            assert_eq!(a,b);assert!((0.75..=1.6).contains(&a.face_scale()));
        }
        let mut a=Appearance::default();a.read_line("face_length","255");assert_eq!(a.face_length,100);
        a.read_line("face_length","bad");assert_eq!(a.face_length,100);
    }

    #[test]
    fn continuous_leg_lengths_save_and_replicate_and_old_presets_migrate() {
        for n in 0..=100 {
            let a=Appearance{legs:Legs::from_percent(n),..Default::default()};
            assert_eq!(Appearance::from_bytes(a.to_bytes()),a);
            let mut saved=Appearance::default();
            for line in a.to_lines().lines() {let (k,v)=line.split_once('=').unwrap();saved.read_line(k,v);}
            assert_eq!(saved,a);assert!(a.legs.lift()<=Legs::MAX_LIFT);
        }
        let mut a=Appearance::default();a.read_line("legs","Stumpy");assert_eq!(a.legs.percent(),33);
        a.read_line("legs","Skinny");assert_eq!(a.legs.percent(),50);
        a.read_line("leg_length","255");assert_eq!(a.legs.percent(),100);
        a.read_line("leg_length","nan");assert_eq!(a.legs.percent(),100);
    }

    #[test]
    fn each_feature_has_none_and_three_kinds() {
        assert_eq!(Mouth::ALL.len(), 4);
        assert_eq!(Brows::ALL.len(), 4);
        assert_eq!(Hair::ALL.len(), 4);
        assert_eq!(Mouth::ALL[0], Mouth::None);
        assert_eq!(Brows::ALL[0], Brows::None);
        assert_eq!(Hair::ALL[0], Hair::None);
        // legs: none (the default, Marcus likes it best), stumpy or skinny
        assert_eq!(Legs::ALL, &[Legs::None, Legs::Stumpy, Legs::Skinny]);
        assert_eq!(Appearance::default().legs, Legs::None);
        // shorts: none (the default), Budgies or Boardies
        assert_eq!(Shorts::ALL, &[Shorts::None, Shorts::Budgies, Shorts::Boardies]);
        assert_eq!(Appearance::default().shorts, Shorts::None);
        // hats: none (the default), a cap, an Akubra or a beanie
        assert_eq!(Hat::ALL, &[Hat::None, Hat::Cap, Hat::Akubra, Hat::Beanie]);
        assert_eq!(Appearance::default().hat, Hat::None);
    }

    #[test]
    fn legs_lift_the_blob_and_skinny_ones_are_thinner_and_longer() {
        assert_eq!(Legs::None.lift(), 0.0);
        assert!(Legs::Skinny.lift() > Legs::Stumpy.lift() && Legs::Stumpy.lift() > 0.0);
        let (st, sb) = Legs::Stumpy.radii();
        let (kt, kb) = Legs::Skinny.radii();
        assert!(kt < st && kb < sb, "skinny legs are thinner");
        assert!(st >= sb && kt >= kb, "a leg is no thinner at the hip than at the ankle");
    }

    #[test]
    fn the_arrows_go_round_and_round() {
        assert_eq!(Mouth::Smirk.step(1), Mouth::None);
        assert_eq!(Mouth::None.step(-1), Mouth::Smirk);
        assert_eq!(Hair::Tuft.step(1), Hair::Mullet);
        let mut a = Appearance::default();
        a.step_colour(Palette::Body, -1);
        assert_eq!(a.body as usize, BODY_COLOURS.len() - 1);
        a.step_colour(Palette::Body, 1);
        assert_eq!(a.body, 0);
        a.step_colour(Palette::Brow, 1);
        assert_eq!(a.colour(Palette::Brow), HAIR_COLOURS[1]);
    }

    #[test]
    fn saving_and_loading_gives_the_same_look() {
        let a = odd();
        let mut b = Appearance::default();
        for line in a.to_lines().lines() {
            let (k, v) = line.split_once('=').unwrap();
            assert!(b.read_line(k, v), "{k}");
        }
        assert_eq!(a, b);
    }

    #[test]
    fn bad_or_old_settings_fall_back_quietly() {
        let mut a = Appearance::default();
        assert!(!a.read_line("fov", "85"), "not ours");
        a.read_line("mouth", "Moustache");
        a.read_line("hair", "");
        a.read_line("body_colour", "banana");
        a.read_line("thong_colour", "200");
        assert_eq!(a.mouth, Mouth::Smile, "unknown words keep the default");
        assert_eq!(a.hair, Hair::None);
        assert_eq!(a.body, 0);
        assert!((a.thong as usize) < THONG_COLOURS.len(), "out of range is pulled back in");
        // names are not fussy about case or spaces
        a.read_line("brows", " bushy ");
        assert_eq!(a.brows, Brows::Bushy);
    }

    #[test]
    fn outfits_preserve_identity_and_survive_online_encoding() {
        let original=Appearance{body:7,face_length:80,legs:Legs::Skinny,..Default::default()};
        for preset in 0..7 {let look=original.outfit(preset);
            assert_eq!(look.body,original.body);assert_eq!(look.face_length,original.face_length);
            assert_eq!(look.legs,original.legs);assert_eq!(Appearance::from_bytes(look.to_bytes()),look);
        }
    }

    #[test]
    fn servo_workwear_survives_settings_and_appearance_encoding() {
        let uniform = Appearance::default().outfit(3);
        let mut loaded = Appearance::default();
        for line in uniform.to_lines().lines() {
            let (key, value) = line.split_once('=').unwrap();
            loaded.read_line(key, value);
        }
        assert_eq!(loaded.tailored_outfit(), Some(0));
        assert_eq!(Appearance::from_bytes(loaded.to_bytes()), uniform);
        assert_eq!(loaded.outfit(0).tailored_outfit(), None);
    }

    #[test]
    fn the_look_fits_in_14_bytes_and_junk_is_made_safe() {
        let a = odd();
        assert_eq!(Appearance::from_bytes(a.to_bytes()), a);
        let junk = Appearance::from_bytes([255; LOOK_BYTES]);
        assert_eq!(junk.mouth, Mouth::None);
        assert_eq!(junk.legs, Legs::None);
        assert_eq!(junk.shorts, Shorts::None);
        assert_eq!(junk.hat, Hat::None);
        assert!(junk.dirt <= 100, "dirt is kept in range");
        assert_eq!(Appearance::default().dirt, DIRT_DEFAULT, "a little dirty to start with");
        for p in [Palette::Body, Palette::Singlet, Palette::Thong, Palette::Hair, Palette::Brow, Palette::Shorts, Palette::Hat] {
            assert!((junk.colour_index(p) as usize) < p.colours().len());
            let _ = junk.colour(p);
        }
    }

    #[test]
    fn random_looks_stay_inside_the_choices_and_vary() {
        let mut rng = Rng::new(7);
        let mut seen = std::collections::HashSet::new();
        let mut legs = [0; 3];
        let mut shorts = [0; 3];
        let mut hats = [0; 4];
        for _ in 0..300 {
            let a = Appearance::random(&mut rng);
            assert_eq!(a, a.tidy());
            seen.insert((a.mouth, a.hair, a.body));
            legs[a.legs.index() as usize] += 1;
            shorts[a.shorts.index() as usize] += 1;
            hats[a.hat.index() as usize] += 1;
        }
        assert!(seen.len() > 50, "lots of different blobs ({})", seen.len());
        // about half have no legs, and both kinds of legs turn up
        assert!((110..=190).contains(&legs[0]) && legs[1] > 30 && legs[2] > 30, "{legs:?}");
        assert!((110..=190).contains(&shorts[0]) && shorts[1] > 30 && shorts[2] > 30, "{shorts:?}");
        assert!((110..=190).contains(&hats[0]) && hats[1..].iter().all(|n| *n > 30), "{hats:?}");
    }
}
