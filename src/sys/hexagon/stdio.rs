// SPDX-License-Identifier: Apache-2.0 OR MIT

use super::sys_istty;
use crate::{fd::BorrowedFd, io};

// https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L148-L170
pub(crate) type StdioFd = BorrowedFd<'static>;

pub(crate) fn stdin() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(0) })
}
pub(crate) fn stdout() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(1) })
}
pub(crate) fn stderr() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(2) })
}

pub(crate) fn is_terminal(fd: BorrowedFd<'_>) -> bool {
    sys_istty(fd)
}
