// SPDX-License-Identifier: Apache-2.0 OR MIT

#[cfg(not(feature = "portable-atomic"))]
use core::sync::atomic::{AtomicI32, Ordering};

#[cfg(feature = "portable-atomic")]
use portable_atomic::{AtomicI32, Ordering};

use crate::{
    fd::{BorrowedFd, OwnedFd, RawFd},
    io,
};

const INIT: RawFd = -1;

#[repr(transparent)]
pub(super) struct OnceOwnedFd(AtomicI32);

impl OnceOwnedFd {
    pub(super) const fn none() -> Self {
        Self(AtomicI32::new(INIT))
    }

    #[inline]
    pub(super) fn get_or_try_init(
        &self,
        f: impl FnOnce() -> io::Result<OwnedFd>,
    ) -> io::Result<BorrowedFd<'_>> {
        let mut fd = self.0.load(Ordering::Acquire);
        if fd == INIT {
            fd = self.try_init(f)?;
        }
        // SAFETY: we set non -1 value only from OwnedFd and close it only from Drop.
        Ok(unsafe { BorrowedFd::borrow_raw(fd) })
    }

    #[cold]
    fn try_init(&self, f: impl FnOnce() -> io::Result<OwnedFd>) -> io::Result<RawFd> {
        let fd = f()?;
        match self.0.compare_exchange(INIT, fd.as_raw_fd(), Ordering::Release, Ordering::Acquire) {
            Ok(_) => Ok(fd.into_raw_fd()),
            Err(current) => {
                // Some implementations return a fixed fd for :tt.
                if fd.as_raw_fd() == current {
                    core::mem::forget(fd);
                }
                Ok(current)
            }
        }
    }
}

impl Drop for OnceOwnedFd {
    fn drop(&mut self) {
        let fd = *self.0.get_mut();
        if fd != INIT {
            // SAFETY: we set non -1 value only from OwnedFd and close it only from Drop.
            drop(unsafe { OwnedFd::from_raw_fd(fd) });
        }
    }
}
