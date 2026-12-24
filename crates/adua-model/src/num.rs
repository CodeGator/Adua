//! Narrowing numbers, saying which way.
//!
//! `as` keeps the low bits of an integer too large for its new type, so 256 becomes 0 and a
//! file's nonsense turns into something that looks right. These stop at the type's limit
//! instead. Where the low bits are what is wanted, say so (`to_le_bytes`, a mask).

/// The integer types a number can be narrowed to.
pub trait Int: Sized {
    /// The value of this type nearest `x`.
    fn from_wide(x: i128) -> Self;
    /// The whole part of `x`, stopping at the type's limits (0 for not-a-number).
    fn from_float(x: f64) -> Self;
}

macro_rules! int {
    ($($t:ty),+) => {$(
        impl Int for $t {
            #[inline]
            // `allow`, not `expect`: not every one of these types is warned about.
            #[allow(clippy::cast_possible_truncation, reason = "clamped to the type first")]
            fn from_wide(x: i128) -> $t {
                x.clamp(<$t>::MIN as i128, <$t>::MAX as i128) as $t
            }
            #[inline]
            #[allow(clippy::cast_possible_truncation, reason = "`as` stops a float at the limits")]
            fn from_float(x: f64) -> $t {
                x as $t
            }
        }
    )+};
}
int!(u8, u16, u32, u64, usize, i8, i16, i32, i64);

/// An integer as another integer type: itself where it fits, otherwise that type's nearest.
#[inline]
pub fn fit<T: Int>(x: impl TryInto<i128>) -> T {
    // Only an unsigned 128-bit number can fail to widen, and it is a large one.
    T::from_wide(x.try_into().unwrap_or(i128::MAX))
}

/// The whole part of a float, as `as` gives it. Round first where the nearest is wanted.
#[inline]
pub fn whole<T: Int>(x: impl Into<f64>) -> T {
    T::from_float(x.into())
}

/// A double as a single-precision float, losing digits.
#[inline]
#[expect(
    clippy::cast_possible_truncation,
    reason = "losing digits is what is asked for"
)]
pub fn single(x: f64) -> f32 {
    x as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_large_stops_at_the_limit() {
        assert_eq!(fit::<u8>(256usize), 255);
        assert_eq!(fit::<u8>(-1i32), 0);
        assert_eq!(fit::<i8>(-200i32), -128);
        assert_eq!(fit::<u32>(u64::MAX), u32::MAX);
        assert_eq!(fit::<u64>(u128::MAX), u64::MAX);
        assert_eq!(fit::<usize>(7u64), 7);
    }

    #[test]
    fn floats_lose_their_fraction() {
        assert_eq!(whole::<u8>(2.9f32), 2);
        assert_eq!(whole::<i32>(-2.9), -2);
        assert_eq!(whole::<u8>(-3.0f32), 0);
        assert_eq!(whole::<u16>(1e9), u16::MAX);
        assert_eq!(whole::<usize>(f32::NAN), 0);
    }
}
