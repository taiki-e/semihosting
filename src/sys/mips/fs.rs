// SPDX-License-Identifier: Apache-2.0 OR MIT

use core::ffi::CStr;

use super::{
    O_APPEND, O_CREAT, O_EXCL, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY, SeekWhence::SEEK_SET,
    mips_fstat, mips_lseek, mips_open,
};
pub(crate) use super::{mips_fstat as metadata, mips_unlink as unlink, uhi_stat as Metadata};
use crate::{
    fd::{BorrowedFd, OwnedFd},
    fs, io,
};

impl Metadata {
    #[inline]
    pub(crate) fn size(&self) -> u64 {
        self.st_size
    }
}

#[allow(clippy::cast_possible_wrap)]
pub(crate) fn open(path: &CStr, options: &fs::OpenOptions) -> io::Result<OwnedFd> {
    match (options.write, options.append) {
        (true, false) => {}
        (false, false) => {
            if options.truncate || options.create {
                return Err(io::Error::EINVAL);
            }
        }
        (_, true) => {
            if options.truncate {
                return Err(io::Error::EINVAL);
            }
        }
    }
    let access_mode = match (options.read, options.write, options.append) {
        (true, false, false) => O_RDONLY,
        (false, true, false) => O_WRONLY,
        (true, true, false) => O_RDWR,
        (false, _, true) => O_WRONLY | O_APPEND,
        (true, _, true) => O_RDWR | O_APPEND,
        (false, false, false) => return Err(io::Error::EINVAL),
    };
    let creation_mode = match (options.create, options.truncate, options.create_new) {
        (false, false, false) => 0,
        (true, false, false) => O_CREAT,
        (false, true, false) => O_TRUNC,
        (true, true, false) => O_CREAT | O_TRUNC,
        (_, _, true) => O_CREAT | O_EXCL,
    };
    mips_open(path, access_mode | creation_mode, options.mode as i32)
}

// TODO(mips): UHI doesn't provide Large-file support (LFS).
pub(crate) fn seek(fd: BorrowedFd<'_>, pos: io::SeekFrom) -> io::Result<u64> {
    let abs_pos = match pos {
        io::SeekFrom::Start(pos) => pos,
        io::SeekFrom::End(offset) => {
            // SEEK_END doesn't reject invalid offsets.
            let len = mips_fstat(fd)?.size();
            // u64::checked_add_signed requires Rust 1.66.
            if offset < 0 {
                len.checked_sub(offset.unsigned_abs())
            } else {
                len.checked_add(offset.unsigned_abs())
            }
            .ok_or(io::Error::EINVAL)?
        }
    };
    let offset = isize::try_from(abs_pos).map_err(|_| io::Error::EINVAL)?;
    Ok(unsafe { mips_lseek(fd, offset, SEEK_SET)? as u64 })
}

pub(crate) fn rename(_from: &CStr, _to: &CStr) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
