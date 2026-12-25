//! While the song stands still, how fast what rings counts its beats can still be changed.
use crate::place::Place;
use kit::BLOCK;

/// As long as a hand's move of the tempo in a song that plays.
const GLIDE: f64 = 0.040;

/// The tempo that what rings goes to. It's only ever about [`Place::each`] while the song stands still: where the song is, its
/// course and its moments stay as they are.
#[derive(Default)]
pub(super) struct Rests {
    goes: Option<Goes>,
}

struct Goes {
    /// How many beats a sample lasts then.
    to: f64,
    /// How many blocks are left, and how much more a sample lasts in each. Nothing before it has begun.
    on: Option<(u32, f64)>,
}

impl Rests {
    /// The newest counts, and goes on from where it is by then.
    pub fn go(&mut self, to: f64) {
        self.goes = Some(Goes { to, on: None });
    }

    /// The song begins again, by a course that says everything.
    pub fn begins_again(&mut self) {
        self.goes = None;
    }

    /// For the next block, `places` as in [`Player`](super::Player). It waits until the song stands still for every node, also the
    /// latest, so all go on alike.
    pub fn next(&mut self, places: &mut [Box<[Place]>], rate: f64) {
        let Some(goes) = &mut self.goes else {
            return;
        };
        if !places.iter().all(|places| places[0].stands) {
            return;
        }
        let Some(is) = places.first().map(|places| places[0].each) else {
            return;
        };
        let (left, more) = goes.on.unwrap_or_else(|| {
            let blocks = (GLIDE * rate / BLOCK as f64).ceil();
            (blocks as u32, (goes.to - is) / blocks)
        });
        let left = left - 1;
        let each = if left == 0 { goes.to } else { is + more };
        for place in places.iter_mut().flat_map(|places| places.iter_mut()) {
            // Those after it can be in the song that begins again.
            if place.stands {
                place.each = each;
            }
        }
        goes.on = Some((left, more));
        if left == 0 {
            self.goes = None;
        }
    }
}
