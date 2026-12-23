//! Reading a recording at any speed.
use super::between::smooth;
use crate::Audio;

impl Audio {
    /// Left and right at a place counted in its own samples, smooth between them. On a whole one it's just that sample.
    /// Before the start and after the end it's silent, so a slice never plays what comes after it.
    pub fn read(&self, at: f64) -> [f32; 2] {
        // All but the very ends, where nothing has to be left out. That's twice as quick.
        let whole = at as usize;
        if whole > 0
            && let Some(near) = self.sound.get(whole - 1..whole.saturating_add(3))
            && let Ok(near) = <&[[f32; 2]; 4]>::try_from(near)
        {
            let part = (at - whole as f64) as f32;
            return [0, 1].map(|side| smooth(near.map(|x| x[side]), part));
        }
        self.read_by(at, |i| i)
    }

    /// The same inside a loop, from its first sample to before its last: after the end comes the start again. So where it
    /// goes round is as smooth as the rest.
    pub fn read_round(&self, at: f64, (from, to): (usize, usize)) -> [f32; 2] {
        let long = to.saturating_sub(from).max(1) as isize;
        self.read_by(at, |i| from as isize + (i - from as isize).rem_euclid(long))
    }

    fn read_by(&self, at: f64, place: impl Fn(isize) -> isize) -> [f32; 2] {
        let whole = at.floor();
        let part = (at - whole) as f32;
        let near = [-1, 0, 1, 2].map(|k| {
            let i = usize::try_from(place((whole as isize).saturating_add(k)));
            i.ok()
                .and_then(|i| self.sound.get(i))
                .copied()
                .unwrap_or_default()
        });
        [0, 1].map(|side| smooth(near.map(|x| x[side]), part))
    }
}
