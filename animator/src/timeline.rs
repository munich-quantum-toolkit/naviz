//! A [Timeline] which contains multiple [Keyframe]s and allows interpolating between them.
//!
//! A [Keyframe]'s [value][Keyframe::value] will start at the [Keyframe]'s [time][Keyframe::time].
//! It will then interpolate for the [Keyframe]'s specified [duration][Keyframe::duration],
//! after which it will be held until the next [Keyframe].
//! If a new [Keyframe] starts while another one would be interpolating,
//! the new [Keyframe] will take precedence
//! (which leads to a jump to the previous [Keyframe]'s [value][Keyframe::value]
//! at the start of the new [Keyframe]).
//! If several keyframes start at the same time, the last one added takes precedence.

use ordered_float::OrderedFloat;

use crate::interpolator::InterpolationFunction;

pub type Time = OrderedFloat<f64>;

// Millionths of a time unit (picoseconds for MQT QMAP).
const TICKS_PER_UNIT: f64 = 1e6;

/// Returns whole ticks only if converting back preserves the original time.
fn ticks(time: f64) -> Option<f64> {
    // Reserve one bit so the sum or difference of two tick counts is exact.
    const LIMIT: f64 = (1u64 << (f64::MANTISSA_DIGITS - 1)) as f64;
    let ticks = (time * TICKS_PER_UNIT).round();
    (ticks.abs() < LIMIT && ticks / TICKS_PER_UNIT == time).then_some(ticks)
}

/// Keeps decimal offsets intact without rounding computed move durations.
pub(crate) fn add_time(a: f64, b: f64) -> f64 {
    match (ticks(a), ticks(b)) {
        (Some(x), Some(y)) => (x + y) / TICKS_PER_UNIT,
        _ => a + b,
    }
}

// Something which can represent a duration
pub trait Duration {
    /// Convert this duration to [f64]
    fn as_f64(&self) -> f64;
}

impl Duration for f64 {
    fn as_f64(&self) -> f64 {
        *self
    }
}

impl Duration for () {
    fn as_f64(&self) -> f64 {
        0.
    }
}

/// A single keyframe.
///
/// Keyframes are ordered only by their time.
pub struct Keyframe<A, T, Dur: Duration> {
    /// The start-time of this keyframe
    pub time: Time,
    /// The duration this keyframe will interpolate for
    pub duration: Dur,
    /// Additional data for the interpolator
    pub argument: A,
    /// The value this keyframe will interpolate to
    pub value: T,
}

impl<A, T, Dur: Duration> Keyframe<A, T, Dur> {
    /// The start-time of this keyframe
    pub fn time(&self) -> &Time {
        &self.time
    }

    /// The duration this keyframe will interpolate for
    pub fn duration(&self) -> f64 {
        self.duration.as_f64()
    }

    /// The value this keyframe will interpolate to
    pub fn value(&self) -> &T {
        &self.value
    }

    /// The argument of this keyframe (used for interpolation)
    pub fn argument(&self) -> &A {
        &self.argument
    }
}

impl<A, T, Dur: Duration> PartialEq for Keyframe<A, T, Dur> {
    fn eq(&self, other: &Self) -> bool {
        self.time.eq(&other.time)
    }
}

impl<A, T, Dur: Duration> Eq for Keyframe<A, T, Dur> {}

impl<A, T, Dur: Duration> PartialOrd for Keyframe<A, T, Dur> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<A, T, Dur: Duration> Ord for Keyframe<A, T, Dur> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.time.cmp(&other.time)
    }
}

impl<T> From<(Time, T)> for Keyframe<(), T, ()> {
    fn from((time, value): (Time, T)) -> Self {
        Self {
            time,
            duration: (),
            argument: (),
            value,
        }
    }
}

impl<T> From<(f64, T)> for Keyframe<(), T, ()> {
    fn from((time, value): (f64, T)) -> Self {
        Self::from((OrderedFloat::from(time), value))
    }
}

impl<T, Dur: Duration> From<(Time, Dur, T)> for Keyframe<(), T, Dur> {
    fn from((time, duration, value): (Time, Dur, T)) -> Self {
        Self {
            time,
            duration,
            value,
            argument: (),
        }
    }
}

impl<T, Dur: Duration> From<(f64, Dur, T)> for Keyframe<(), T, Dur> {
    fn from((time, duration, value): (f64, Dur, T)) -> Self {
        Self::from((OrderedFloat::from(time), duration, value))
    }
}

impl<A, T, Dur: Duration> From<(Time, Dur, A, T)> for Keyframe<A, T, Dur> {
    fn from((time, duration, argument, value): (Time, Dur, A, T)) -> Self {
        Self {
            time,
            duration,
            value,
            argument,
        }
    }
}

impl<A, T, Dur: Duration> From<(f64, Dur, A, T)> for Keyframe<A, T, Dur> {
    fn from((time, duration, argument, value): (f64, Dur, A, T)) -> Self {
        Self::from((OrderedFloat::from(time), duration, argument, value))
    }
}

/// A timeline which holds many keyframes and specifies the used interpolation function.
pub struct Timeline<A: Copy, T: Copy, Dur: Duration, I: InterpolationFunction<A, T>> {
    /// The keyframes of this functions.
    /// This vector is expected to be ordered at any time.
    keyframes: Vec<Keyframe<A, T, Dur>>,
    /// The default value, which is valid from `-Inf` until the first keyframe
    default: T,
    /// The used interpolation function
    interpolation_function: I,
}

impl<A: Copy, T: Copy + Default, Dur: Duration, I: InterpolationFunction<A, T> + Default> Default
    for Timeline<A, T, Dur, I>
{
    fn default() -> Self {
        Self {
            keyframes: Vec::new(),
            default: T::default(),
            interpolation_function: Default::default(),
        }
    }
}

impl<A: Copy, T: Copy, Dur: Duration, I: InterpolationFunction<A, T> + Default>
    Timeline<A, T, Dur, I>
{
    /// Creates a new [Timeline] with the passed `default`-value
    /// and the default interpolation parameters
    pub fn new(default: T) -> Self {
        Self {
            keyframes: Vec::new(),
            default,
            interpolation_function: Default::default(),
        }
    }
}

impl<A: Copy, T: Copy, Dur: Duration, I: InterpolationFunction<A, T>> Timeline<A, T, Dur, I> {
    /// Creates a new [Timeline] with the passed `default`-value
    /// and the specified interpolation parameters
    pub fn new_with_interpolation(default: T, interpolation_function: I) -> Self {
        Self {
            keyframes: Vec::new(),
            default,
            interpolation_function,
        }
    }

    /// Returns the index after all keyframes starting at or before `time`.
    fn insertion_index(&self, time: Time) -> usize {
        // The animator usually schedules instructions in chronological order.
        if self.keyframes.last().is_some_and(|last| last.time <= time) {
            return self.keyframes.len();
        }
        self.keyframes
            .partition_point(|keyframe| keyframe.time <= time)
    }

    /// Gets the interpolated value at the passed time.
    pub fn get(&self, time: Time) -> T {
        let i = self.insertion_index(time);
        let Some((keyframe, earlier)) = self.keyframes[..i].split_last() else {
            return self.default;
        };
        let from = earlier
            .last()
            .map(|k| I::ENDPOINT.get(self.default, k.value))
            .unwrap_or(self.default);
        let start = keyframe.time.0;
        let elapsed = time.0 - start;
        let duration = keyframe.duration.as_f64();
        if elapsed >= duration {
            return I::ENDPOINT.get(from, keyframe.value);
        }
        // Subtract in whole ticks where possible to preserve small offsets at large times.
        let progress = match (ticks(time.0), ticks(start), ticks(start + duration)) {
            (Some(t), Some(s), Some(e)) if e > s => (t - s) / (e - s),
            _ => elapsed / duration,
        };
        self.interpolation_function.interpolate(
            progress.into(),
            keyframe.argument,
            from,
            keyframe.value,
        )
    }

    /// Adds a keyframe into this [Timeline]
    pub fn add(&mut self, keyframe: impl Into<Keyframe<A, T, Dur>>) -> &mut Self {
        let keyframe = keyframe.into();
        let index = self.insertion_index(keyframe.time);
        self.keyframes.insert(index, keyframe);
        self
    }

    /// Adds multiple keyframes into this [Timeline]
    pub fn add_all(
        &mut self,
        keyframes: impl IntoIterator<Item = impl Into<Keyframe<A, T, Dur>>>,
    ) -> &mut Self {
        self.keyframes.extend(keyframes.into_iter().map(Into::into));
        self.keyframes.sort();
        self
    }
}
