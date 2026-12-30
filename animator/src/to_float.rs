use fraction::{GenericFraction, ToPrimitive};

/// Convert exact coordinates and timing values for playback.
pub(crate) trait ToFloat {
    fn f32(&self) -> f32;
    fn f64(&self) -> f64;
}

impl<T: Clone + fraction::Integer> ToFloat for GenericFraction<T>
where
    Self: ToPrimitive,
{
    fn f32(&self) -> f32 {
        self.f64() as f32
    }

    fn f64(&self) -> f64 {
        self.to_f64().unwrap_or(f64::NAN)
    }
}
