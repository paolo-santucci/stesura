//! The repeatable random numbers of a cover: the generator of NEO (Mulberry32),
//! so that a seed means the same cover in both applications.

/// A sequence of numbers that its seed decides.
#[derive(Clone, Debug)]
pub(super) struct Random(u32);

impl Random {
    /// Starts from the FNV-1a hash of the UTF-16 units of `text`, as NEO does.
    pub(super) fn from_text(text: &str) -> Self {
        Self(text.encode_utf16().fold(0x811c_9dc5, |hash: u32, unit| {
            (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
        }))
    }

    /// The next number, from 0 up to but not including 1.
    pub(super) fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub(super) fn between(&mut self, low: f64, high: f64) -> f64 {
        low + self.next() * (high - low)
    }

    /// A whole number from 0 up to but not including `count`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn below(&mut self, count: u32) -> u32 {
        (self.next() * f64::from(count)) as u32
    }

    /// One of `choices`, which holds at least one.
    pub(super) fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        let count = u32::try_from(choices.len()).unwrap_or(u32::MAX);
        choices[self.below(count) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers were read from `covers.js` run by Node.
    #[test]
    fn the_numbers_are_those_of_neo() {
        let mut random = Random::from_text("Salt Roads83");
        let seen: Vec<f64> = (0..3).map(|_| random.next()).collect();
        assert_eq!(seen, NEO_NUMBERS);
    }
    const NEO_NUMBERS: [f64; 3] = [0.6427899689879268, 0.10506796324625611, 0.5859658196568489];
}
