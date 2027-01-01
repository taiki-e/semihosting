// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Temporal quantification.
//!
//! See [`crate::time`] for the stable API.

// Based on https://github.com/rust-lang/rust/blob/1.92.0/library/std/src/time.rs.

use core::{
    fmt,
    ops::{Add, AddAssign, Sub, SubAssign},
};

use crate::{io, sys::time, time::Duration};

/// A measurement of a monotonically nondecreasing clock.
/// Opaque and useful only with [`Duration`].
///
/// See [`std::time::Instant` documentation][std] for details.
///
/// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html
///
/// # Platform-specific behavior
///
/// An `Instant` is a wrapper around system-specific types and it may behave
/// differently depending on the underlying system.
///
/// The following semihosting calls are currently being used by `now()` to find out
/// the current time:
///
/// | Platform                                                      | Semihosting call | Representable precision  |
/// | ------------------------------------------------------------- | ---------------- | ------------------------ |
/// | AArch64, Arm, RISC-V, LoongArch, Xtensa (openocd-semihosting) | [SYS_CLOCK]      | 10 millisecond intervals |
/// | MIPS32, MIPS64                                                | (Unsupported)    | -                        |
/// | Hexagon                                                       | SYS_CLOCK        | 10 millisecond intervals ([QEMU]) |
///
/// [SYS_CLOCK]: https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-clock-0x10
/// [QEMU]: https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L574-L576
///
/// **Disclaimer:** These semihosting calls might change over time.
///
/// > Note: mathematical operations like [`add`] may panic if the underlying
/// > structure cannot represent the new point in time.
///
/// [`add`]: Instant::add
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(time::Instant);

impl Instant {
    /// Returns an instant corresponding to "now".
    pub fn now() -> io::Result<Self> {
        time::Instant::now().map(Self)
    }

    /// Returns the amount of time elapsed from another instant to this one,
    /// or zero duration if that instant is later than this one.
    ///
    /// See [`std::time::Instant::duration_since` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html#method.duration_since
    #[must_use]
    pub fn duration_since(&self, earlier: Self) -> Duration {
        self.checked_duration_since(earlier).unwrap_or_default()
    }

    /// Returns the amount of time elapsed from another instant to this one,
    /// or None if that instant is later than this one.
    ///
    /// See [`std::time::Instant::checked_duration_since` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html#method.checked_duration_since
    #[must_use]
    pub fn checked_duration_since(&self, earlier: Self) -> Option<Duration> {
        self.0.checked_sub_instant(&earlier.0)
    }

    /// Returns the amount of time elapsed from another instant to this one,
    /// or zero duration if that instant is later than this one.
    ///
    /// See [`std::time::Instant::saturating_duration_since` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html#method.saturating_duration_since
    #[must_use]
    pub fn saturating_duration_since(&self, earlier: Self) -> Duration {
        self.checked_duration_since(earlier).unwrap_or_default()
    }

    /// Returns the amount of time elapsed since this instant.
    ///
    /// See [`std::time::Instant::elapsed` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html#method.elapsed
    pub fn elapsed(&self) -> io::Result<Duration> {
        Ok(Self::now()? - *self)
    }

    /// Returns `Some(t)` where `t` is the time `self + duration` if `t` can be represented as
    /// `Instant` (which means it's inside the bounds of the underlying data structure), `None`
    /// otherwise.
    pub fn checked_add(&self, duration: Duration) -> Option<Self> {
        self.0.checked_add_duration(&duration).map(Self)
    }

    /// Returns `Some(t)` where `t` is the time `self - duration` if `t` can be represented as
    /// `Instant` (which means it's inside the bounds of the underlying data structure), `None`
    /// otherwise.
    pub fn checked_sub(&self, duration: Duration) -> Option<Self> {
        self.0.checked_sub_duration(&duration).map(Self)
    }
}

impl Add<Duration> for Instant {
    type Output = Self;

    /// # Panics
    ///
    /// This function may panic if the resulting point in time cannot be represented by the
    /// underlying data structure. See [`Instant::checked_add`] for a version without panic.
    fn add(self, other: Duration) -> Self {
        self.checked_add(other).expect("overflow when adding duration to instant")
    }
}

impl AddAssign<Duration> for Instant {
    fn add_assign(&mut self, other: Duration) {
        *self = *self + other;
    }
}

impl Sub<Duration> for Instant {
    type Output = Self;

    /// # Panics
    ///
    /// This function may panic if the resulting point in time cannot be represented by the
    /// underlying data structure. See [`Instant::checked_add`] for a version without panic.
    fn sub(self, other: Duration) -> Self::Output {
        self.checked_sub(other).expect("overflow when subtracting duration from instant")
    }
}

impl SubAssign<Duration> for Instant {
    fn sub_assign(&mut self, other: Duration) {
        *self = *self - other;
    }
}

impl Sub<Instant> for Instant {
    type Output = Duration;

    /// Returns the amount of time elapsed from another instant to this one,
    /// or zero duration if that instant is later than this one.
    ///
    /// See [`std::time::Instant` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.Instant.html#impl-Sub-for-Instant
    fn sub(self, other: Self) -> Self::Output {
        self.duration_since(other)
    }
}

impl fmt::Debug for Instant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
