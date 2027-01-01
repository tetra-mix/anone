use serde::{Deserialize, Serialize};

/// How large the mascots are on this desktop, where 1 is what all lengths of this crate are for. All that is around them
/// grows along, so a logical pixel of the window is larger than one of the system then.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "f64", into = "f64")]
pub struct Size(f64);

impl Size {
    /// In anything smaller there is no room for what they say.
    const SMALLEST: f64 = 0.6;
    const LARGEST: f64 = 1.6;

    pub fn get(self) -> f64 {
        self.0
    }

    /// How much larger letters have to be in the window. They stay as they are on the screen, and only get a little smaller
    /// with a mascot that leaves little room for them.
    pub(crate) fn letters(self) -> f64 {
        const LEAST: f64 = 0.86;
        if self.0 < 1.0 { (LEAST / self.0).max(1.0) } else { 1.0 / self.0 }
    }
}

impl Default for Size {
    fn default() -> Self {
        Self(1.0)
    }
}

impl From<f64> for Size {
    fn from(size: f64) -> Self {
        if size.is_finite() { Self(size.clamp(Self::SMALLEST, Self::LARGEST)) } else { Self::default() }
    }
}

impl From<Size> for f64 {
    fn from(size: Size) -> Self {
        size.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_was_saved_is_a_size() {
        assert_eq!([0.0, 0.8, 9.0, f64::NAN].map(|size| Size::from(size).get()), [0.6, 0.8, 1.6, 1.0]);
    }
}
