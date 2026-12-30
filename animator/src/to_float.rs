use fraction::{GenericFraction, Ratio, Sign, ToPrimitive};

/// Convert exact coordinates and timing values for playback.
pub(crate) trait ToFloat {
    fn f32(&self) -> f32;
    fn f64(&self) -> f64;
}

impl<T: Clone + fraction::Integer> ToFloat for GenericFraction<T>
where
    Self: ToPrimitive,
    Ratio<T>: ToPrimitive,
{
    fn f32(&self) -> f32 {
        self.f64() as f32
    }

    fn f64(&self) -> f64 {
        // Round the ratio once. Rounding the numerator and denominator separately
        // can put a pair of traps outside its interaction radius.
        match self {
            Self::Rational(Sign::Plus, ratio) => ratio.to_f64(),
            Self::Rational(Sign::Minus, ratio) => ratio.to_f64().map(|v| -v),
            _ => self.to_f64(),
        }
        .unwrap_or(f64::NAN)
    }
}
