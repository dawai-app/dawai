//! One number for each voice, and sound made of them.
use std::array::from_fn;
use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

/// How many samples a node handles at a time.
pub const BLOCK: usize = 32;

/// Nearer to 0 than this is nothing: -400 dB, far below anything that can be heard.
pub(crate) const TINY: f32 = 1e-20;

/// One number for each voice. The maths is written once, and works for one voice or eight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide<const V: usize>(pub [f32; V]);

/// Yes or no for each voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Which<const V: usize>(pub [bool; V]);

/// A plain number, which is then the same for every voice, or a [`Wide`].
pub trait ToWide<const V: usize>: Copy {
    fn wide(self) -> Wide<V>;
}

impl<const V: usize> ToWide<V> for f32 {
    fn wide(self) -> Wide<V> {
        Wide([self; V])
    }
}

impl<const V: usize> ToWide<V> for Wide<V> {
    fn wide(self) -> Wide<V> {
        self
    }
}

impl<const V: usize> Which<V> {
    pub const NONE: Self = Which([false; V]);
    pub const ALL: Self = Which([true; V]);

    /// `yes` for the voices that are, `no` for the rest.
    pub fn pick(self, yes: impl ToWide<V>, no: impl ToWide<V>) -> Wide<V> {
        let (yes, no) = (yes.wide(), no.wide());
        Wide(from_fn(|v| if self.0[v] { yes.0[v] } else { no.0[v] }))
    }

    pub fn or(self, other: Self) -> Self {
        Which(from_fn(|v| self.0[v] || other.0[v]))
    }

    pub fn and(self, other: Self) -> Self {
        Which(from_fn(|v| self.0[v] && other.0[v]))
    }

    pub fn any(self) -> bool {
        self.0.contains(&true)
    }
}

impl<const V: usize> Wide<V> {
    pub const ZERO: Self = Wide([0.0; V]);
    pub const ONE: Self = Wide([1.0; V]);

    pub fn all(x: f32) -> Self {
        Wide([x; V])
    }

    /// Does the same to each voice's number.
    pub fn map(self, f: impl FnMut(f32) -> f32) -> Self {
        Wide(self.0.map(f))
    }

    /// 0 for these voices, and as it was for the rest.
    pub fn clear(&mut self, which: Which<V>) {
        *self = which.pick(0.0, *self);
    }

    /// Exactly 0 for what's nearer to 0 than 1e-20, and the rest just as it was. A sound that dies away
    /// never gets to 0 by itself, and some processors take many times as long for numbers that are smaller still. So a node
    /// puts what it remembers of a sound through this, once at the end of every block. [`Line`](crate::Line) and
    /// [`Filter`](crate::Filter) have `settle` for it.
    pub fn unless_tiny(self) -> Self {
        self.map(|x| if x.abs() < TINY { 0.0 } else { x })
    }

    /// The part after the point: from 0 up to 1, never 1. For -0.25 it's 0.75, so a cycle goes on evenly below 0.
    pub fn fract(self) -> Self {
        self.map(|x| {
            let part = x - x.floor();
            if part < 1.0 { part } else { 0.0 } // a hair below 0 rounds to 1
        })
    }

    pub fn sin(self) -> Self {
        self.map(f32::sin)
    }

    /// The sine of this many whole turns, so 0.25 gives 1. Forwards or back, and quick for eight voices
    /// at once. Within 5 millionths up to a few turns, and less exact further on, where a number has fewer digits left for the
    /// part that counts: about 25 millionths at 100 turns. So keep a place in a cycle within one turn.
    pub fn sin_turn(self) -> Self {
        // It's the same on either side of its top, so how far it is from there says it all.
        let from_top = ((self + 0.25).fract() - 0.5).abs();
        ((0.25 - from_top) * std::f32::consts::TAU).sin_quarter()
    }

    /// The sine of a number up to a quarter turn from 0, either way, within 4 millionths. Quick for eight voices at once.
    pub(crate) fn sin_quarter(self) -> Self {
        let xx = self * self;
        let part = xx * (1.0 / 362_880.0) - 1.0 / 5040.0;
        let part = xx * part + 1.0 / 120.0;
        let part = xx * part - 1.0 / 6.0;
        self + self * (xx * part)
    }

    /// For a pan from -100 to 100: what to multiply the left side by, and with `-pan` the right. Only the far side is turned
    /// down, by a quarter of a cosine. Written as a sine from the other end, because that's exactly 1 in the middle and exactly
    /// 0 at the end.
    pub fn far_side(self) -> Self {
        let left_to_go = 1.0 - self.max(0.0).min(100.0) / 100.0;
        (left_to_go * (std::f32::consts::PI / 2.0)).sin()
    }

    pub fn abs(self) -> Self {
        self.map(f32::abs)
    }

    /// The larger of the two.
    pub fn max(self, other: impl ToWide<V>) -> Self {
        let other = other.wide();
        Wide(from_fn(|v| self.0[v].max(other.0[v])))
    }

    /// The smaller of the two.
    pub fn min(self, other: impl ToWide<V>) -> Self {
        let other = other.wide();
        Wide(from_fn(|v| self.0[v].min(other.0[v])))
    }

    pub fn below(self, other: impl ToWide<V>) -> Which<V> {
        let other = other.wide();
        Which(from_fn(|v| self.0[v] < other.0[v]))
    }

    pub fn above(self, other: impl ToWide<V>) -> Which<V> {
        let other = other.wide();
        Which(from_fn(|v| self.0[v] > other.0[v]))
    }

    /// How loud, in dB. Silence is -120.
    pub fn to_db(self) -> Self {
        self.map(|x| 20.0 * x.max(1e-6).log10())
    }

    /// What to multiply a sound by, for this many dB. Exactly 1 for 0 dB.
    pub fn from_db(self) -> Self {
        (self * (std::f32::consts::LOG2_10 / 20.0)).pow2()
    }

    /// A pitch in semitones as how many times a second it turns. 69 is 440 Hz.
    pub fn to_hz(self) -> Self {
        ((self - 69.0) / 12.0).pow2() * 440.0
    }

    /// 2 to this power. Within 0.01 cents as a pitch, and quick for eight voices at once.
    pub fn pow2(self) -> Self {
        self.map(|x| {
            let x = x.clamp(-120.0, 120.0);
            let whole = x.floor();
            let f = (x - whole) * std::f32::consts::LN_2;
            // The start of the series for e to the power f, which is all it takes when f is under 0.7.
            let part = 1.0
                + f * (1.0
                    + f * (1.0 / 2.0
                        + f * (1.0 / 6.0 + f * (1.0 / 24.0 + f * (1.0 / 120.0 + f / 720.0)))));
            part * f32::from_bits(((whole as i32 + 127) as u32) << 23)
        })
    }
}

macro_rules! maths {
    ($($op:ident $f:ident $sign:tt)*) => { $(
        impl<const V: usize> $op for Wide<V> {
            type Output = Self;
            fn $f(self, other: Self) -> Self { Wide(from_fn(|v| self.0[v] $sign other.0[v])) }
        }
        impl<const V: usize> $op<f32> for Wide<V> {
            type Output = Self;
            fn $f(self, other: f32) -> Self { self.map(|x| x $sign other) }
        }
        impl<const V: usize> $op<Wide<V>> for f32 {
            type Output = Wide<V>;
            fn $f(self, other: Wide<V>) -> Wide<V> { other.map(|x| self $sign x) }
        }
    )* };
}
maths!(Add add + Sub sub - Mul mul * Div div /);

macro_rules! maths_in_place {
    ($($op:ident $f:ident $sign:tt)*) => { $(
        impl<const V: usize, T: ToWide<V>> $op<T> for Wide<V> {
            fn $f(&mut self, other: T) { *self = *self $sign other.wide(); }
        }
    )* };
}
maths_in_place!(AddAssign add_assign + SubAssign sub_assign - MulAssign mul_assign *);

impl<const V: usize> Neg for Wide<V> {
    type Output = Self;
    fn neg(self) -> Self {
        self.map(|x| -x)
    }
}

/// One sample of sound, left and right, for each voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stereo<const V: usize> {
    pub left: Wide<V>,
    pub right: Wide<V>,
}

/// A block of sound.
pub type Sound<const V: usize> = [Stereo<V>; BLOCK];

impl<const V: usize> Stereo<V> {
    pub const SILENCE: Self = Stereo {
        left: Wide::ZERO,
        right: Wide::ZERO,
    };

    /// The same on both sides.
    pub fn both(x: Wide<V>) -> Self {
        Stereo { left: x, right: x }
    }

    /// How far from silence the louder side is.
    pub fn loudest(self) -> Wide<V> {
        self.left.abs().max(self.right.abs())
    }

    /// Exactly 0 for what's nearer to 0 than 1e-20, as [`Wide::unless_tiny`].
    pub fn unless_tiny(self) -> Self {
        self.each(|_, x| x.unless_tiny())
    }

    /// Does the same to each side. It's told which: 0 is left, 1 is right.
    pub fn each(self, mut f: impl FnMut(usize, Wide<V>) -> Wide<V>) -> Self {
        Stereo {
            left: f(0, self.left),
            right: f(1, self.right),
        }
    }
}

impl<const V: usize, T: ToWide<V>> Mul<T> for Stereo<V> {
    type Output = Self;
    fn mul(self, by: T) -> Self {
        let by = by.wide();
        Stereo {
            left: self.left * by,
            right: self.right * by,
        }
    }
}

impl<const V: usize> Add for Stereo<V> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Stereo {
            left: self.left + other.left,
            right: self.right + other.right,
        }
    }
}

/// Samples in a second.
#[derive(Clone, Copy, Debug)]
pub struct SampleRate(pub f32);

impl SampleRate {
    /// To move towards something smoothly, go this share of the way each sample. After this many ms it's about two
    /// thirds of the way there, and after three times as long it has all but arrived.
    pub fn glide<const V: usize>(self, ms: Wide<V>) -> Wide<V> {
        ms.map(|ms| 1.0 - (-1000.0 / (ms * self.0)).exp())
    }

    pub fn samples(self, ms: f32) -> usize {
        (ms * self.0 / 1000.0).round() as usize
    }
}
