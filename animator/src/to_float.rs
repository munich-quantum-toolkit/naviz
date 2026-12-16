use fraction::{Fraction, ToPrimitive};

/// Something that can be converted into a float ([f32] or [f64]).
pub(crate) trait ToFloat {
    /// Converts this value to a [f32]
    fn f32(self) -> f32;
    /// Converts this value to a [f64]
    fn f64(self) -> f64;
}

/// Converts a `Fraction` to a float.
///
/// For [`f32`], falls back to parsing the string representation if [`TryInto`]
/// fails. For [`f64`], converts finite values directly from the ratio.
impl ToFloat for Fraction {
    fn f32(self) -> f32 {
        self.try_into().unwrap_or_else(|_| {
            self.to_string()
                .parse()
                .expect("Fraction produced an invalid number representation")
        })
    }

    fn f64(self) -> f64 {
        // Convert the ratio directly. Rounding its numerator and denominator
        // separately can move a CZ pair outside its interaction radius.
        let Self::Rational(sign, ratio) = self else {
            return self.to_f64().unwrap_or(f64::NAN);
        };
        let value = ratio.to_f64().expect("a finite ratio fits in f64");
        if sign.is_negative() {
            -value
        } else {
            value
        }
    }
}
