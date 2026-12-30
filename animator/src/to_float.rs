use fraction::{GenericFraction, Integer, Ratio, ToPrimitive};

/// Convert exact coordinates and timing values for playback.
pub(crate) trait ToFloat {
    fn f32(&self) -> f32;
    fn f64(&self) -> f64;
}

impl<T: Clone + Integer + ToPrimitive> ToFloat for GenericFraction<T>
where
    Ratio<T>: ToPrimitive,
{
    fn f32(&self) -> f32 {
        self.to_f32().unwrap_or_else(|| self.f64() as f32)
    }

    fn f64(&self) -> f64 {
        // Convert the ratio directly. Rounding its numerator and denominator
        // separately can move a CZ pair outside its interaction radius.
        let Self::Rational(sign, ratio) = self else {
            return self.to_f64().unwrap_or(f64::NAN);
        };
        let exact = |integer: &T| integer.to_u64().filter(|n| *n <= 1 << 53);
        let value = match (exact(ratio.numer()), exact(ratio.denom())) {
            // Both convert without rounding, so the quotient is rounded only once.
            (Some(numer), Some(denom)) => numer as f64 / denom as f64,
            _ => ratio.to_f64().expect("a finite ratio fits in f64"),
        };
        if sign.is_negative() {
            -value
        } else {
            value
        }
    }
}
