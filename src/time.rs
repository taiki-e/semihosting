// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Read the host's system clock.
//!
//! This module provides a subset of [`std::time`]. Unlike its standard library
//! counterpart, [`SystemTime::now`] returns an [`io::Result`].
//!
//! [`std::time`]: https://doc.rust-lang.org/std/time/index.html

// Based on https://github.com/rust-lang/rust/blob/1.92.0/library/std/src/time.rs.

#[doc(no_inline)]
pub use core::time::Duration;
#[cfg(not(semihosting_no_duration_checked_float))]
#[doc(no_inline)]
pub use core::time::TryFromFloatSecsError;
use core::{
    fmt,
    ops::{Add, AddAssign, Sub, SubAssign},
};

use crate::{io, sys::time};

/// A measurement of the host's system clock, useful for timestamps in logs.
///
/// Use a timer on the target for benchmarking or timeouts because this has one-second precision,
/// can go backwards, and each call to [`SystemTime::now`] requires a round trip to the host, so
/// the timestamp may differ from the time of the event on the target.
///
/// See [`std::time::SystemTime` documentation][std] for details.
///
/// [std]: https://doc.rust-lang.org/std/time/struct.SystemTime.html
///
/// # Platform-specific behavior
///
/// The precision of `SystemTime` can depend on the underlying system.
///
/// The following semihosting calls are currently being used by `now()` to find out
/// the current time:
///
/// | Platform                                                      | Semihosting call | Representable precision  |
/// | ------------------------------------------------------------- | ---------------- | ------------------------ |
/// | AArch64, Arm, RISC-V, LoongArch, Xtensa (openocd-semihosting) | [SYS_TIME]       | second intervals         |
/// | MIPS32, MIPS64                                                | (Unsupported)    | -                        |
/// | Hexagon                                                       | SYS_TIME         | second intervals         |
///
/// [SYS_TIME]: https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-time-0x11
///
/// **Disclaimer:** These semihosting calls might change over time.
///
/// > Note: mathematical operations like [`add`] may panic if the underlying
/// > structure cannot represent the new point in time.
///
/// [`add`]: SystemTime::add
/// [SYS_TIME]: https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-time-0x11
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SystemTime(time::SystemTime);

/// An error returned by [`SystemTime::duration_since`] when the second time is
/// later than the first.
///
/// See [`std::time::SystemTimeError` documentation][std] for details.
///
/// [std]: https://doc.rust-lang.org/std/time/struct.SystemTimeError.html
#[derive(Debug, Clone)]
pub struct SystemTimeError(Duration);

impl SystemTime {
    /// An anchor in time which can be used to create new `SystemTime` instances or
    /// learn about where in time a `SystemTime` lies.
    ///
    /// See [`std::time::SystemTime::UNIX_EPOCH` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.SystemTime.html#associatedconstant.UNIX_EPOCH
    pub const UNIX_EPOCH: Self = Self(time::UNIX_EPOCH);

    /// Reads the current system time from the host.
    ///
    /// # Errors
    ///
    /// On MIPS, returns [`io::ErrorKind::Unsupported`].
    ///
    /// On Hexagon, propagates the host error if `SYS_TIME` fails.
    ///
    /// Returns [`io::ErrorKind::InvalidData`] if the time is out of range or if an Arm-compatible
    /// host returns [`usize::MAX`] to indicate failure or lack of support for `SYS_TIME`.
    pub fn now() -> io::Result<Self> {
        time::SystemTime::now().map(Self)
    }

    /// Returns the amount of time elapsed from an earlier point in time.
    ///
    /// See [`std::time::SystemTime::duration_since` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.SystemTime.html#method.duration_since
    pub fn duration_since(&self, earlier: Self) -> Result<Duration, SystemTimeError> {
        self.0.sub_time(&earlier.0).map_err(SystemTimeError)
    }

    /// Returns `Some(t)` where `t` is the time `self + duration` if `t` can be represented as
    /// `SystemTime` (which means it's inside the bounds of the underlying data structure), `None`
    /// otherwise.
    pub fn checked_add(&self, duration: Duration) -> Option<Self> {
        self.0.checked_add_duration(&duration).map(Self)
    }

    /// Returns `Some(t)` where `t` is the time `self - duration` if `t` can be represented as
    /// `SystemTime` (which means it's inside the bounds of the underlying data structure), `None`
    /// otherwise.
    pub fn checked_sub(&self, duration: Duration) -> Option<Self> {
        self.0.checked_sub_duration(&duration).map(Self)
    }
}

impl Add<Duration> for SystemTime {
    type Output = Self;

    /// # Panics
    ///
    /// This function may panic if the resulting point in time cannot be represented by the
    /// underlying data structure. See [`SystemTime::checked_add`] for a version without panic.
    #[track_caller]
    fn add(self, dur: Duration) -> Self::Output {
        self.checked_add(dur).expect("overflow when adding duration to system time")
    }
}

impl AddAssign<Duration> for SystemTime {
    fn add_assign(&mut self, other: Duration) {
        *self = *self + other;
    }
}

impl Sub<Duration> for SystemTime {
    type Output = Self;

    /// # Panics
    ///
    /// This function may panic if the resulting point in time cannot be represented by the
    /// underlying data structure. See [`SystemTime::checked_sub`] for a version without panic.
    #[track_caller]
    fn sub(self, dur: Duration) -> Self::Output {
        self.checked_sub(dur).expect("overflow when subtracting duration from system time")
    }
}

impl SubAssign<Duration> for SystemTime {
    fn sub_assign(&mut self, other: Duration) {
        *self = *self - other;
    }
}

impl fmt::Debug for SystemTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl SystemTimeError {
    /// Returns the positive duration which represents how far forward the
    /// second system time was from the first.
    ///
    /// See [`std::time::SystemTimeError::duration` documentation][std] for details.
    ///
    /// [std]: https://doc.rust-lang.org/std/time/struct.SystemTimeError.html#method.duration
    #[must_use]
    pub fn duration(&self) -> Duration {
        self.0
    }
}

#[cfg(not(semihosting_no_error_in_core))]
impl core::error::Error for SystemTimeError {}

impl fmt::Display for SystemTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("second time provided was later than self")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_time_arithmetic() {
        let epoch = SystemTime::UNIX_EPOCH;
        let ns = Duration::from_nanos(1);
        let mut t = epoch - ns;
        assert_eq!(t.duration_since(epoch).unwrap_err().duration(), ns);
        assert_eq!(epoch.duration_since(t).unwrap(), ns);
        t += ns;
        assert_eq!(t, epoch);
        t -= ns;
        assert_eq!(t + ns, epoch);
        assert!(epoch.checked_add(Duration::MAX).is_none());
        assert!(epoch.checked_sub(Duration::MAX).is_none());

        let min = epoch - Duration::from_secs(1 << 63);
        let max = epoch + Duration::new(i64::MAX as u64, 999_999_999);
        assert_eq!(max.duration_since(min).unwrap(), Duration::MAX);
        assert_eq!(min.duration_since(max).unwrap_err().duration(), Duration::MAX);
        assert_eq!(min.checked_add(Duration::MAX), Some(max));
        assert_eq!(max.checked_sub(Duration::MAX), Some(min));
        assert_eq!(min.checked_sub(ns), None);
        assert_eq!(max.checked_add(ns), None);
    }
}
