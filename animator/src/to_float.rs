use fraction::{GenericFraction, Ratio, ToPrimitive};

/// Convert exact coordinates and timing values for playback.
pub(crate) trait ToFloat {
    fn f32(&self) -> f32;
    fn f64(&self) -> f64;
}

impl<T: Clone + fraction::Integer + ToPrimitive> ToFloat for GenericFraction<T>
where
    Ratio<T>: ToPrimitive,
{
    fn f32(&self) -> f32 {
        self.f64() as f32
    }

    fn f64(&self) -> f64 {
        // Round the ratio once. Rounding the numerator and denominator separately
        // can put a pair of traps outside its interaction radius.
        match self {
            Self::Rational(sign, ratio) if !fits(ratio.numer()) || !fits(ratio.denom()) => ratio
                .to_f64()
                .map(|v| if sign.is_negative() { -v } else { v }),
            _ => self.to_f64(),
        }
        .unwrap_or(f64::NAN)
    }
}

/// Checks whether `integer` lies in the range where [f64] represents every integer exactly.
fn fits(integer: &impl ToPrimitive) -> bool {
    integer
        .to_u64()
        .is_some_and(|n| n <= 1 << f64::MANTISSA_DIGITS)
}
