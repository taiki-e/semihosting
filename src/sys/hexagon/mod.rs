// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Low-level access to semihosting interfaces for Hexagon.
//!
//! Refs:
//! - <https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html>
//! - <https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c>

#![allow(clippy::missing_safety_doc, clippy::undocumented_unsafe_blocks)] // TODO

pub(crate) mod errno;
#[cfg(feature = "fs")]
pub(crate) mod fs;
#[cfg(feature = "stdio")]
pub(crate) mod stdio;
pub mod syscall;

use core::{
    ffi::{CStr, c_void},
    mem::{self, MaybeUninit},
};

use self::syscall::{
    OperationNumber, ParamRegR, ParamRegW, RetReg, syscall0, syscall1, syscall1_readonly,
    syscall2_noreturn_readonly,
};
use crate::{
    fd::{BorrowedFd, OwnedFd, RawFd},
    io,
    utils::slice_assume_init_mut,
};

#[allow(missing_docs)]
#[derive(Debug, Clone, Copy)]
#[repr(usize)]
#[non_exhaustive]
pub enum OpenMode {
    /// `fopen` mode: `r`<br>
    /// `O_*` flags: `O_RDONLY`
    #[doc(alias = "r")]
    #[doc(alias = "O_RDONLY")]
    RDONLY = 0,
    /// `fopen` mode: `rb`<br>
    /// `O_*` flags: `O_RDONLY | O_BINARY`
    #[doc(alias = "rb")]
    #[doc(alias = "O_RDONLY", alias = "O_BINARY")]
    RDONLY_BINARY = 1,
    /// `fopen` mode: `r+`<br>
    /// `O_*` flags: `O_RDWR`
    #[doc(alias = "r+")]
    #[doc(alias = "O_RDWR")]
    RDWR = 2,
    /// `fopen` mode: `r+b`<br>
    /// `O_*` flags: `O_RDWR | O_BINARY`
    #[doc(alias = "r+b")]
    #[doc(alias = "O_RDWR", alias = "O_BINARY")]
    RDWR_BINARY = 3,
    /// `fopen` mode: `w`<br>
    /// `O_*` flags: `O_WRONLY | O_CREAT | O_TRUNC`
    #[doc(alias = "w")]
    #[doc(alias = "O_WRONLY", alias = "O_CREAT", alias = "O_TRUNC")]
    WRONLY_TRUNC = 4,
    /// `fopen` mode: `wb`<br>
    /// `O_*` flags: `O_WRONLY | O_CREAT | O_TRUNC | O_BINARY`
    #[doc(alias = "wb")]
    #[doc(alias = "O_WRONLY", alias = "O_CREAT", alias = "O_TRUNC", alias = "O_BINARY")]
    WRONLY_TRUNC_BINARY = 5,
    /// `fopen` mode: `w+`<br>
    /// `O_*` flags: `O_RDWR | O_CREAT | O_TRUNC`
    #[doc(alias = "w+")]
    #[doc(alias = "O_RDWR", alias = "O_CREAT", alias = "O_TRUNC")]
    RDWR_TRUNC = 6,
    /// `fopen` mode: `w+b`<br>
    /// `O_*` flags: `O_RDWR | O_CREAT | O_TRUNC | O_BINARY`
    #[doc(alias = "w+b")]
    #[doc(alias = "O_RDWR", alias = "O_CREAT", alias = "O_TRUNC", alias = "O_BINARY")]
    RDWR_TRUNC_BINARY = 7,
    /// `fopen` mode: `a`<br>
    /// `O_*` flags: `O_WRONLY | O_CREAT | O_APPEND`
    #[doc(alias = "a")]
    #[doc(alias = "O_WRONLY", alias = "O_CREAT", alias = "O_APPEND")]
    WRONLY_APPEND = 8,
    /// `fopen` mode: `ab`<br>
    /// `O_*` flags: `O_WRONLY | O_CREAT | O_APPEND | O_BINARY`
    #[doc(alias = "ab")]
    #[doc(alias = "O_WRONLY", alias = "O_CREAT", alias = "O_APPEND", alias = "O_BINARY")]
    WRONLY_APPEND_BINARY = 9,
    /// `fopen` mode: `a+`<br>
    /// `O_*` flags: `O_RDWR | O_CREAT | O_APPEND`
    #[doc(alias = "a+")]
    #[doc(alias = "O_RDWR", alias = "O_CREAT", alias = "O_APPEND")]
    RDWR_APPEND = 10,
    /// `fopen` mode: `a+b`<br>
    /// `O_*` flags: `O_RDWR | O_CREAT | O_APPEND | O_BINARY`
    #[doc(alias = "a+b")]
    #[doc(alias = "O_RDWR", alias = "O_CREAT", alias = "O_APPEND", alias = "O_BINARY")]
    RDWR_APPEND_BINARY = 11,
    // TODO
    // /// `O_*` flags: `O_RDWR | O_CREAT`
    // _ = 12,
    // /// `O_*` flags: `O_RDWR | O_CREAT | O_EXCL`
    // _ = 13,
}

#[allow(missing_docs)]
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
#[repr(C)]
pub struct HeapInfo {
    pub heap_base: *mut c_void,
    pub heap_limit: *mut c_void,
    pub stack_base: *mut c_void,
    pub stack_limit: *mut c_void,
}

#[repr(C)]
struct CommandLine {
    ptr: *mut u8,
    size: usize,
}

fn check(ret: (RetReg, RetReg)) -> io::Result<RetReg> {
    let (value, errno) = ret;
    if value.signed() == -1 { Err(io::Error::from_raw_os_error(errno.errno())) } else { Ok(value) }
}

/// [SYS_CLOCK (0x10)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_clock-0x10)
pub fn sys_clock() -> io::Result<usize> {
    Ok(check(unsafe { syscall0(OperationNumber::SYS_CLOCK) })?.unsigned())
}

/// [SYS_CLOSE (0x2)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_close-0x2)
/// (Equivalent to [`sys::close`](crate::sys::close))
pub unsafe fn sys_close(fd: RawFd) -> io::Result<()> {
    let block = [ParamRegR::raw_fd(fd)];
    check(unsafe { syscall1_readonly(OperationNumber::SYS_CLOSE, ParamRegR::block(&block)) })?;
    Ok(())
}
pub(crate) use self::sys_close as close;

/// [SYS_ERRNO (0x13)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_errno-0x13)
pub fn sys_errno() -> io::RawOsError {
    unsafe { syscall0(OperationNumber::SYS_ERRNO) }.0.errno()
}

/// [SYS_EXCEPTION or SYS_EXIT (0x18)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_exception-or-sys_exit-0x18)
pub fn sys_exception(code: i32) -> ! {
    unsafe {
        syscall2_noreturn_readonly(
            OperationNumber::SYS_EXCEPTION,
            ParamRegR::unsigned(0),
            ParamRegR::signed(code as isize),
        )
    }
}
pub(crate) use self::sys_exception as exit;

/// [SYS_FLEN (0xc)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_flen-0xc)
pub fn sys_flen(fd: BorrowedFd<'_>) -> io::Result<usize> {
    let block = [ParamRegR::fd(fd)];
    Ok(check(unsafe { syscall1_readonly(OperationNumber::SYS_FLEN, ParamRegR::block(&block)) })?
        .unsigned())
}

/// [SYS_GET_CMDLINE 0x15](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_get_cmdline-0x15)
pub fn sys_get_cmdline(buf: &mut [MaybeUninit<u8>]) -> io::Result<&mut [u8]> {
    let len = buf.len();
    if len == 0 {
        return Err(io::ErrorKind::ArgumentListTooLong.into());
    }
    buf[0].write(0);
    let ptr = buf.as_mut_ptr().cast::<u8>();
    let mut cmdline = CommandLine { ptr, size: len };
    let ret = check(unsafe {
        syscall1(OperationNumber::SYS_GET_CMDLINE, ParamRegW::ref_(&mut cmdline))
    })?;
    if ret.unsigned() != 0 {
        return Err(io::ErrorKind::ArgumentListTooLong.into());
    }
    let size = cmdline.size;
    if cmdline.ptr != ptr || size > len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let size = if size == len {
        buf.iter()
            .position(|b| unsafe { b.assume_init() } == 0)
            .ok_or(io::ErrorKind::InvalidData)?
    } else {
        size
    };
    Ok(unsafe { slice_assume_init_mut(&mut buf[..size]) })
}

/// [SYS_HEAPINFO (0x16)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_heapinfo-0x16)
pub fn sys_heapinfo() -> io::Result<HeapInfo> {
    let mut buf: HeapInfo = unsafe { mem::zeroed() };
    let mut block = [ParamRegW::ref_(&mut buf)];
    check(unsafe { syscall1(OperationNumber::SYS_HEAPINFO, ParamRegW::block(&mut block)) })?;
    Ok(buf)
}

/// [SYS_ISERROR (0x8)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_iserror-0x8)
pub fn sys_iserror(res: isize) -> bool {
    let block = [ParamRegR::signed(res)];
    let (ret, _) =
        unsafe { syscall1_readonly(OperationNumber::SYS_ISERROR, ParamRegR::block(&block)) };
    ret.unsigned() != 0
}

/// [SYS_ISTTY (0x9)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_istty-0x9)
pub fn sys_istty(fd: BorrowedFd<'_>) -> bool {
    let block = [ParamRegR::fd(fd)];
    let (ret, _) =
        unsafe { syscall1_readonly(OperationNumber::SYS_ISTTY, ParamRegR::block(&block)) };
    ret.unsigned() == 1
}

/// [SYS_OPEN (0x1)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_open-0x1)
pub fn sys_open(path: &CStr, mode: OpenMode) -> io::Result<OwnedFd> {
    let block =
        [ParamRegR::c_str(path), ParamRegR::unsigned(mode as usize), ParamRegR::c_str_len(path)];
    let ret =
        check(unsafe { syscall1_readonly(OperationNumber::SYS_OPEN, ParamRegR::block(&block)) })?;
    Ok(unsafe { OwnedFd::from_raw_fd(ret.int()) })
}

#[inline]
pub(crate) fn should_close(_fd: RawFd) -> bool {
    // Standard streams are borrowed; only an explicitly owned descriptor is dropped.
    true
}

/// [SYS_READ (0x6)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_read-0x6)
///
/// If you want the behavior same as [`io::Read::read`] (return the number of bytes read),
/// use [`sys::read`](crate::sys::read) instead.
///
/// If you want to use uninitialized buffer, use [`sys::read_uninit`](crate::sys::read_uninit) instead.
pub fn sys_read(fd: BorrowedFd<'_>, buf: &mut [u8]) -> io::Result<usize> {
    let num_read = read(fd, buf)?;
    Ok(buf.len() - num_read)
}
pub(crate) fn read(fd: BorrowedFd<'_>, buf: &mut [u8]) -> io::Result<usize> {
    let len = buf.len();
    // SAFETY: transmuting initialized `&mut [u8]` to `&mut [MaybeUninit<u8>]` is safe unless uninitialized byte will be written to resulting slice.
    let buf =
        unsafe { core::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<MaybeUninit<u8>>(), len) };
    Ok(read_uninit(fd, buf)?.0.len())
}
pub(crate) fn read_uninit<'a>(
    fd: BorrowedFd<'_>,
    buf: &'a mut [MaybeUninit<u8>],
) -> io::Result<(&'a mut [u8], &'a mut [MaybeUninit<u8>])> {
    let len = buf.len();
    if len == 0 {
        return Ok((&mut [], buf));
    }
    let mut block = [ParamRegW::fd(fd), ParamRegW::buf(buf), ParamRegW::unsigned(len)];
    let ret = check(unsafe { syscall1(OperationNumber::SYS_READ, ParamRegW::block(&mut block)) })?;
    // QEMU returns the number of bytes left unread, including the full length at EOF.
    // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L488-L493
    // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L255-L272
    let read = len.checked_sub(ret.unsigned()).ok_or(io::ErrorKind::InvalidData)?;
    let (filled, rest) = buf.split_at_mut(read);
    Ok((unsafe { slice_assume_init_mut(filled) }, rest))
}

/// [SYS_READC (0x7)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_readc-0x7)
///
/// Returns `None` at end of input.
pub fn sys_readc() -> io::Result<Option<u8>> {
    // QEMU 11.2 preloads a SYS_READ argument block even for SYS_READC.
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L432-L445
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L172-L184
    // Supply one mapped byte because QEMU calculates the last address as start + len - 1.
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/cpu_helper.c#L76-L87
    let mut byte = 0_u8;
    let mut block = [ParamRegW::unsigned(0), ParamRegW::ref_(&mut byte), ParamRegW::unsigned(1)];
    let arg = ParamRegW::block(&mut block);
    let input = arg.0;
    let (ret, errno) = unsafe { syscall1(OperationNumber::SYS_READC, arg) };
    if ret.signed() == -1 {
        if errno.ptr().is_null() || errno.ptr() == input {
            Ok(None)
        } else {
            Err(io::Error::from_raw_os_error(errno.errno()))
        }
    } else {
        // QEMU zero-extends the byte, while hexagon-sim can sign-extend it.
        // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L326-L340
        Ok(Some(ret.u8()))
    }
}

/// [SYS_REMOVE (0xe)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_remove-0xe)
/// (Equivalent to [`fs::remove_file`](crate::fs::remove_file))
pub fn sys_remove(path: &CStr) -> io::Result<()> {
    let block = [ParamRegR::c_str(path), ParamRegR::c_str_len(path)];
    check(unsafe { syscall1_readonly(OperationNumber::SYS_REMOVE, ParamRegR::block(&block)) })?;
    Ok(())
}

/// [SYS_RENAME (0xf)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_rename-0xf)
/// (Equivalent to [`fs::rename`](crate::fs::rename))
pub fn sys_rename(from: &CStr, to: &CStr) -> io::Result<()> {
    let block = [
        ParamRegR::c_str(from),
        ParamRegR::c_str_len(from),
        ParamRegR::c_str(to),
        ParamRegR::c_str_len(to),
    ];
    check(unsafe { syscall1_readonly(OperationNumber::SYS_RENAME, ParamRegR::block(&block)) })?;
    Ok(())
}

/// [SYS_SEEK 0xa](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_seek-0xa)
///
/// Returns the new offset from the start of the file.
/// Offsets above `isize::MAX` return `EINVAL`.
pub fn sys_seek(fd: BorrowedFd<'_>, abs_pos: usize) -> io::Result<usize> {
    // Hexagon-sim interprets the offset as signed. In QEMU, seeking to
    // usize::MAX would also make a successful return look like the -1 sentinel.
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L552-L563
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L268-L274
    // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/common-semi-target.c#L20-L24
    if abs_pos > isize::MAX as usize {
        return Err(io::Error::from_raw_os_error(errno::EINVAL));
    }
    let block = [ParamRegR::fd(fd), ParamRegR::unsigned(abs_pos)];
    Ok(check(unsafe { syscall1_readonly(OperationNumber::SYS_SEEK, ParamRegR::block(&block)) })?
        .unsigned())
}

/// [SYS_SYSTEM (0x12)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_system-0x12)
pub fn sys_system(cmd: &CStr) -> io::Result<usize> {
    let block = [ParamRegR::c_str(cmd), ParamRegR::c_str_len(cmd)];
    Ok(check(unsafe { syscall1_readonly(OperationNumber::SYS_SYSTEM, ParamRegR::block(&block)) })?
        .unsigned())
}

/// [SYS_TIME (0x11)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_time-0x11)
pub fn sys_time() -> io::Result<usize> {
    Ok(check(unsafe { syscall0(OperationNumber::SYS_TIME) })?.unsigned())
}

/// [SYS_WRITE (0x5)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_write-0x5)
///
/// If you want the behavior same as [`io::Write::write`] (return the number of bytes written),
/// use [`sys::write`](crate::sys::write) instead.
pub fn sys_write(fd: BorrowedFd<'_>, buf: &[u8]) -> io::Result<usize> {
    let len = buf.len();
    if len == 0 {
        return Ok(0);
    }
    let block = [ParamRegR::fd(fd), ParamRegR::buf(buf), ParamRegR::unsigned(len)];
    let ret =
        check(unsafe { syscall1_readonly(OperationNumber::SYS_WRITE, ParamRegR::block(&block)) })?;
    let not_written = ret.unsigned();
    if not_written > len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // QEMU also returns the full length on error, without setting errno.
    // A caller such as write_all can report zero progress.
    // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L481-L486
    // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L255-L272
    Ok(not_written)
}
pub(crate) fn write(fd: BorrowedFd<'_>, buf: &[u8]) -> io::Result<usize> {
    let not_written = sys_write(fd, buf)?;
    Ok(buf.len() - not_written)
}

/// [SYS_WRITEC (0x3)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_writec-0x3)
pub fn sys_writec(character: u8) {
    let block = [ParamRegR::unsigned(character as usize)];
    unsafe {
        syscall1_readonly(OperationNumber::SYS_WRITEC, ParamRegR::block(&block));
    }
}

/// [SYS_WRITECREG (0x43)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_writecreg-0x43)
pub fn sys_writecreg(character: u8) {
    unsafe {
        syscall1_readonly(OperationNumber::SYS_WRITECREG, ParamRegR::unsigned(character.into()));
    }
}

/// [SYS_WRITE0 (0x4)](https://docs.qualcomm.com/doc/80-N2040-101/topic/semihosting-specification.html#sys_write0-0x4)
pub fn sys_write0(string: &CStr) {
    // QEMU reads the string itself at r1, despite the specification listing an argument array.
    // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L469-L479
    unsafe {
        syscall1_readonly(OperationNumber::SYS_WRITE0, ParamRegR::c_str(string));
    }
}
