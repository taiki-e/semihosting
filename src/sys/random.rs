// SPDX-License-Identifier: Apache-2.0 OR MIT

// Refs: https://github.com/rust-lang/rust/blob/1.92.0/library/std/src/sys/random/unix_legacy.rs

use core::mem::MaybeUninit;

use crate::{
    fd::{BorrowedFd, OwnedFd},
    fs, io, sys,
    utils::slice_assume_init_mut,
};

#[cfg_attr(any(target_has_atomic = "32", feature = "portable-atomic"), cold)]
fn init() -> io::Result<OwnedFd> {
    Ok(fs::File::open(c!("/dev/urandom"))?.into())
}

cfg_sel!({
    #[cfg(any(target_has_atomic = "32", feature = "portable-atomic"))]
    {
        use super::once::OnceOwnedFd;
        static DEVICE: OnceOwnedFd = OnceOwnedFd::none();
        pub(crate) fn fill_bytes(bytes: &mut [MaybeUninit<u8>]) -> io::Result<&mut [u8]> {
            let fd = DEVICE.get_or_try_init(init)?;
            read_exact_uninit(fd, bytes)
        }
    }
    #[cfg(else)]
    {
        use crate::fd::AsFd as _;
        pub(crate) fn fill_bytes(bytes: &mut [MaybeUninit<u8>]) -> io::Result<&mut [u8]> {
            let fd: OwnedFd = init()?;
            read_exact_uninit(fd.as_fd(), bytes)
        }
    }
});

fn read_exact_uninit<'a>(
    fd: BorrowedFd<'_>,
    buf: &'a mut [MaybeUninit<u8>],
) -> io::Result<&'a mut [u8]> {
    let mut filled = 0;
    while filled < buf.len() {
        match sys::read_uninit(fd, &mut buf[filled..]) {
            Ok((&mut [], _)) => break,
            Ok((init, _)) => filled += init.len(),
            Err(ref e) if e.is_interrupted() => {}
            Err(e) => return Err(e),
        }
    }
    if buf[filled..].is_empty() {
        // SAFETY: we've filled all bytes
        Ok(unsafe { slice_assume_init_mut(buf) })
    } else {
        Err(io::Error::READ_EXACT_EOF)
    }
}
