use super::{Interpolate, Percent};

/// A color as its hue, one turn from 0 to 1, and its saturation. The brightness comes from the
/// dimmer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Color {
    hue: Percent,
    saturation: Percent,
}

/// A hue that glides the shorter way around the color circle: from blue to red it passes magenta,
/// not green.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hue(pub Percent);

impl Interpolate for Hue {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        Self(mix_hue(self.0, toward.0, weight))
    }
}

/// The light of a warm white LED as red, green and blue: a pale orange.
pub(crate) const WARM_WHITE: [f32; 3] = [0.7, 0.5, 0.3];

/// The light of a cold white LED: a pale blue. Warm and cold white add up to white.
pub(crate) const COLD_WHITE: [f32; 3] = [0.3, 0.5, 0.7];

/// The cold white lies opposite on the color circle.
pub(crate) const WARM_WHITE_HUE: f32 = 1.0 / 12.0;

pub(crate) const WHITE_SATURATION: f32 = 4.0 / 7.0;

impl Color {
    /// The start value of a Color below every track.
    pub(crate) const WHITE: Self = Self {
        hue: Percent::ZERO,
        saturation: Percent::ZERO,
    };

    pub(crate) fn new(hue: Percent, saturation: Percent) -> Self {
        Self { hue, saturation }
    }

    pub(crate) fn hue(self) -> Percent {
        self.hue
    }

    pub(crate) fn saturation(self) -> Percent {
        self.saturation
    }

    /// Drops the brightness. The reverse of [`Color::rgb`].
    pub(crate) fn from_rgb(r: f32, g: f32, b: f32) -> Self {
        let max = r.max(g).max(b);
        let delta = max - r.min(g).min(b);
        if delta <= 0.0 {
            return Self::WHITE;
        }
        let sector = if max == r {
            ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        Self::new(
            Percent::from_fraction(sector / 6.0),
            Percent::from_fraction(delta / max),
        )
    }

    /// The color at full brightness, each from 0 to 1.
    pub(crate) fn rgb(self) -> (f32, f32, f32) {
        let saturation = self.saturation.fraction();
        if saturation <= 0.0 {
            return (1.0, 1.0, 1.0);
        }
        let hue = self.hue.fraction();
        let sector = (hue - hue.floor()) * 6.0;
        let index = sector.floor() as i32 % 6;
        let fraction = sector - sector.floor();
        let p = 1.0 - saturation;
        let q = 1.0 - saturation * fraction;
        let t = 1.0 - saturation * (1.0 - fraction);
        match index {
            0 => (1.0, t, p),
            1 => (q, 1.0, p),
            2 => (p, 1.0, t),
            3 => (p, q, 1.0),
            4 => (t, p, 1.0),
            _ => (1.0, p, q),
        }
    }

    /// Mixes as light does: one color goes out while the other comes up. Colors far apart grow pale
    /// on the way instead of passing foreign hues.
    pub(crate) fn mix_toward(self, toward: Self, amount: Percent) -> Self {
        // The ends stay exactly the two colors, also the hue of one without saturation.
        if amount <= Percent::ZERO {
            return self;
        }
        if amount >= Percent::ONE {
            return toward;
        }
        let share = amount.fraction();
        let (from_red, from_green, from_blue) = self.rgb();
        let (red, green, blue) = toward.rgb();
        let mix = |from: f32, to: f32| from + share * (to - from);
        Self::from_rgb(
            mix(from_red, red),
            mix(from_green, green),
            mix(from_blue, blue),
        )
    }
}

fn mix_hue(from: Percent, toward: Percent, amount: Percent) -> Percent {
    Percent::from_fraction(interpolate_hue(
        from.fraction(),
        toward.fraction(),
        amount.fraction(),
    ))
}

/// Hue is a circle, so it takes the shorter way around.
fn interpolate_hue(a: f32, b: f32, t: f32) -> f32 {
    let mut delta = b - a;
    if delta > 0.5 {
        delta -= 1.0;
    } else if delta < -0.5 {
        delta += 1.0;
    }
    (a + t * delta).rem_euclid(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_colors_mix_as_their_light_does() {
        let color =
            |degrees: f32| Color::new(Percent::from_fraction(degrees / 360.0), Percent::ONE);
        let white = Color::new(Percent::ZERO, Percent::ZERO);
        let half_way = |from: Color, toward: Color| {
            let mixed = from.mix_toward(toward, Percent::HALF);
            let degrees = mixed.hue().fraction() * 360.0;
            (
                degrees.round(),
                (mixed.saturation().fraction() * 100.0).round(),
            )
        };
        assert_eq!(half_way(color(0.0), color(120.0)), (60.0, 100.0));
        assert_eq!(half_way(color(240.0), color(0.0)), (300.0, 100.0));
        assert_eq!(half_way(color(170.0), color(0.0)), (60.0, 17.0));
        assert_eq!(half_way(color(220.0), white), (220.0, 50.0));
        let (blue, amber) = (color(220.0), color(35.0));
        assert_eq!(blue.mix_toward(amber, Percent::ZERO), blue);
        assert_eq!(blue.mix_toward(amber, Percent::ONE), amber);
    }

    #[test]
    fn a_hue_glides_to_another_the_shorter_way_around_the_circle() {
        let degrees = |degrees: f32| Hue(Percent::from_fraction(degrees / 360.0));
        let half_way = |from: f32, toward: f32| {
            let mixed = degrees(from).interpolate_toward(degrees(toward), Percent::HALF);
            mixed.0.fraction() * 360.0
        };
        assert!((half_way(225.0, 0.0) - 292.5).abs() < 1e-3);
        assert!((half_way(0.0, 225.0) - 292.5).abs() < 1e-3);
        assert!((half_way(225.0, 359.0) - 292.0).abs() < 1e-3);
        assert!((half_way(0.0, 120.0) - 60.0).abs() < 1e-3);
    }
}
