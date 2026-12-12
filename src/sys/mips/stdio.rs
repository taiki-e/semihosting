// SPDX-License-Identifier: Apache-2.0 OR MIT

use super::{STDERR_FILENO, STDIN_FILENO, STDOUT_FILENO, mips_fstat};
use crate::{fd::BorrowedFd, io};

pub(crate) type StdioFd = BorrowedFd<'static>;

pub(crate) fn stdin() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(STDIN_FILENO) })
}
pub(crate) fn stdout() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(STDOUT_FILENO) })
}
pub(crate) fn stderr() -> io::Result<StdioFd> {
    Ok(unsafe { BorrowedFd::borrow_raw(STDERR_FILENO) })
}

pub(crate) fn is_terminal(fd: BorrowedFd<'_>) -> bool {
    matches!(mips_fstat(fd), Ok(stat) if is_char_device(stat.st_mode))
}

fn is_char_device(mode: u32) -> bool {
    const S_IFMT: u32 = 0xF000;
    const S_IFCHR: u32 = 0x2000;
    mode & S_IFMT == S_IFCHR
}

#[test]
fn file_type() {
    assert!(is_char_device(0o020_666));
    assert!(!is_char_device(0o060_660)); // block device
    assert!(!is_char_device(0o100_644)); // regular file
    assert!(!is_char_device(0o120_777)); // symbolic link
}
