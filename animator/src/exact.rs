use fraction::DynaFraction;

/// A fraction that can grow beyond `u64` when adding times or squaring distances.
pub(crate) type Exact = DynaFraction<u64>;

/// Converts the shortest decimal representation of `value` to a fraction.
///
/// `Fraction::from` rounds small positive durations below [f64::EPSILON] to zero.
pub(crate) fn decimal(value: f64) -> Exact {
    value.to_string().parse().expect("finite playback value")
}
