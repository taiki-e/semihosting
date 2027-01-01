// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Low-level access to semihosting interfaces for Arm (AArch32 and AArch64) and
//! other architectures which support Arm-compatible semihosting interfaces
//! (RISC-V, LoongArch, Xtensa).
//!
//! Refs:
//! - Semihosting for AArch32 and AArch64 <https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst>
//! - RISC-V Semihosting <https://github.com/riscv-non-isa/riscv-semihosting/blob/1.0/riscv-semihosting.adoc>
//! - <https://github.com/qemu/qemu/blob/v10.2.0/semihosting/arm-compat-semi.c>
//! - <https://lore.kernel.org/qemu-devel/20241222-semihosting-v1-1-8a770df60e9c@flygoat.com/>
//! - <https://github.com/espressif/openocd-esp32/blob/HEAD/src/target/espressif/esp_xtensa_semihosting.c>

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
    ptr,
};

use self::syscall::{
    OperationNumber, ParamRegR, ParamRegW, syscall, syscall_noreturn_readonly,
    syscall_param_unchanged, syscall_param_unchanged_readonly, syscall_readonly,
    syscall0_param_unchanged,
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
pub enum ExitReason {
    // Reason codes related to hardware exceptions:
    ADP_Stopped_BranchThroughZero = 0x20000,
    ADP_Stopped_UndefinedInstr = 0x20001,
    ADP_Stopped_SoftwareInterrupt = 0x20002,
    ADP_Stopped_PrefetchAbort = 0x20003,
    ADP_Stopped_DataAbort = 0x20004,
    ADP_Stopped_AddressException = 0x20005,
    ADP_Stopped_IRQ = 0x20006,
    ADP_Stopped_FIQ = 0x20007,

    // Reason codes related to software events:
    ADP_Stopped_BreakPoint = 0x20020,
    ADP_Stopped_WatchPoint = 0x20021,
    ADP_Stopped_StepComplete = 0x20022,
    ADP_Stopped_RunTimeErrorUnknown = 0x20023,
    ADP_Stopped_InternalError = 0x20024,
    ADP_Stopped_UserInterruption = 0x20025,
    ADP_Stopped_ApplicationExit = 0x20026,
    ADP_Stopped_StackOverflow = 0x20027,
    ADP_Stopped_DivisionByZero = 0x20028,
    ADP_Stopped_OSSpecific = 0x20029,
}

// For `O_*` flags mapping, see https://github.com/openocd-org/openocd/blob/HEAD/src/target/semihosting_common.c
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

#[cold]
fn from_errno() -> io::Error {
    io::Error::from_raw_os_error(sys_errno())
}

/// [SYS_CLOCK (0x10)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-clock-0x10)
pub fn sys_clock() -> io::Result<usize> {
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | other           | -1              |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    let ret = unsafe { syscall0_param_unchanged(OperationNumber::SYS_CLOCK) };
    if ret.signed() == -1 { Err(from_errno()) } else { Ok(ret.unsigned()) }
}

/// [SYS_CLOSE (0x02)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-close-0x02)
/// (Equivalent to [`sys::close`](crate::sys::close))
pub unsafe fn sys_close(fd: RawFd) -> io::Result<()> {
    let block = [ParamRegR::raw_fd(fd)];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | -1              |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block              | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_CLOSE, ParamRegR::block(&block))
    };
    if ret.unsigned() == 0 {
        Ok(())
    } else {
        debug_assert_eq!(ret.signed(), -1);
        Err(from_errno())
    }
}
pub(crate) use self::sys_close as close;

#[inline]
pub(crate) fn should_close(_fd: RawFd) -> bool {
    // In Arm semihosting, stdio streams are handled like normal fd.
    true
}

/// [SYS_ELAPSED (0x30)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-elapsed-0x30)
pub fn sys_elapsed() -> io::Result<u64> {
    let mut block = 0_u64;
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | -1              |                 |
    // | PARAMETER REGISTER | - (unchanged)   | -1              |                 |
    // | block              | updated         | - (unmentioned) |                 |
    let ret = unsafe { syscall(OperationNumber::SYS_ELAPSED, ParamRegW::ref_(&mut block)) };
    if ret.unsigned() == 0 {
        // On 32-bit, SYS_ELAPSED writes the low word first, even on big-endian targets.
        // On 64-bit, SYS_ELAPSED writes a single native-endian word.
        #[cfg(all(target_pointer_width = "32", target_endian = "big"))]
        let block = block.rotate_left(32);
        Ok(block)
    } else {
        debug_assert_eq!(ret.signed(), -1);
        Err(from_errno())
    }
}

/// [SYS_ERRNO (0x13)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-errno-0x13)
///
/// # Debugger-specific behavior
///
/// OpenOCD can [return the value invalid as host's errno](https://github.com/openocd-org/openocd/blob/v0.12.0/src/target/semihosting_common.c#L139)
/// when previous operations never sets the errno.
pub fn sys_errno() -> io::RawOsError {
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | updated         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    let ret = unsafe { syscall0_param_unchanged(OperationNumber::SYS_ERRNO) };
    ret.errno()
}

/// [SYS_EXIT (0x18)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-exit-0x18)
// TODO(semver): change return type to !?
pub fn sys_exit(reason: ExitReason) {
    #[cfg(target_pointer_width = "32")]
    let arg = ParamRegR::unsigned(reason as usize);
    #[cfg(target_pointer_width = "64")]
    let block = [ParamRegR::unsigned(reason as usize), ParamRegR::unsigned(0)];
    #[cfg(target_pointer_width = "64")]
    let arg = ParamRegR::block(&block);
    // > No return is expected from these calls. However, it is possible for the
    // > debugger to request that the application continues by performing an
    // > RDI_Execute request or equivalent. In this case, execution continues
    // > with the registers as they were on entry to the operation, or as
    // > subsequently modified by the debugger.
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | ?               |                 |
    // | PARAMETER REGISTER | ?               |                 |
    // | block              | - (unmentioned) | readonly        |
    unsafe {
        syscall_readonly(OperationNumber::SYS_EXIT, arg);
    }
}
pub(crate) fn exit(code: i32) -> ! {
    let reason = ExitReason::ADP_Stopped_ApplicationExit;
    #[allow(clippy::cast_sign_loss)]
    let subcode = code as isize as usize;
    // On 64-bit system, SYS_EXIT_EXTENDED call is identical to the behavior of the mandatory SYS_EXIT.
    #[cfg(target_pointer_width = "64")]
    unsafe {
        let block = [ParamRegR::unsigned(reason as usize), ParamRegR::unsigned(subcode)];
        syscall_noreturn_readonly(OperationNumber::SYS_EXIT, ParamRegR::block(&block))
    }
    #[cfg(target_pointer_width = "32")]
    {
        // TODO: check sh_ext_exit_extended first
        sys_exit_extended(reason, subcode);

        // If SYS_EXIT_EXTENDED is not supported, above call doesn't exit program, so call SYS_EXIT.
        let reason = match code {
            0 => ExitReason::ADP_Stopped_ApplicationExit,
            _ => ExitReason::ADP_Stopped_RunTimeErrorUnknown,
        };
        unsafe {
            syscall_noreturn_readonly(
                OperationNumber::SYS_EXIT,
                ParamRegR::unsigned(reason as usize),
            )
        }
    }
}

/// [SYS_EXIT_EXTENDED (0x20)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-exit-extended-0x20)
pub fn sys_exit_extended(reason: ExitReason, subcode: usize) {
    let block = [ParamRegR::unsigned(reason as usize), ParamRegR::unsigned(subcode)];
    #[cfg(target_pointer_width = "32")]
    let number = OperationNumber::SYS_EXIT_EXTENDED;
    // On 64-bit system, SYS_EXIT_EXTENDED call is identical to the behavior of the mandatory SYS_EXIT.
    #[cfg(target_pointer_width = "64")]
    let number = OperationNumber::SYS_EXIT;
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | ?               |                 |
    // | PARAMETER REGISTER | ?               |                 |
    // | block              | - (unmentioned) | readonly        |
    unsafe {
        syscall_readonly(number, ParamRegR::block(&block));
    }
}

/// [SYS_FLEN (0x0C)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-flen-0x0c)
pub fn sys_flen(fd: BorrowedFd<'_>) -> io::Result<usize> {
    let block = [ParamRegR::fd(fd)];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | other           | -1              |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block              | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_FLEN, ParamRegR::block(&block))
    };
    if ret.signed() == -1 { Err(from_errno()) } else { Ok(ret.unsigned()) }
}

/// [SYS_GET_CMDLINE (0x15)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-get-cmdline-0x15)
///
/// The returned slice includes the terminating NUL if the host reports a
/// length greater than the number of bytes preceding the NUL. This function
/// overwrites the entire buffer, including any unused space.
///
/// # Errors
///
/// Returns [`io::ErrorKind::ArgumentListTooLong`] for an empty buffer and
/// propagates errors from the host. Returns [`io::ErrorKind::InvalidData`]
/// if the host changes the buffer pointer, reports a length larger than the
/// buffer, or writes a nonempty command line without a terminating NUL.
#[inline]
pub fn sys_get_cmdline(buf: &mut [u8]) -> io::Result<&mut [u8]> {
    get_cmdline(buf, |buf, size| {
        let ptr = buf.as_mut_ptr();
        let mut cmdline = CommandLine { ptr, size };
        // |                    | on success      | on failure      |                 |
        // | ------------------ | --------------- | --------------- | --------------- |
        // | RETURN REGISTER    | 0               | -1              |                 |
        // | PARAMETER REGISTER | - (unchanged)   | - (unmentioned) |                 |
        // | cmdline / ptr      | updated         | - (unmentioned) |                 |
        // The parameter register is only guaranteed to be preserved on success.
        let ret =
            unsafe { syscall(OperationNumber::SYS_GET_CMDLINE, ParamRegW::ref_(&mut cmdline)) };
        if ret.unsigned() != 0 {
            return Err(from_errno());
        }
        if cmdline.ptr != ptr {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(cmdline.size)
    })
}

// Allow the caller's initial fill to be optimized away.
#[inline]
fn get_cmdline(
    buf: &mut [u8],
    read: impl FnOnce(&mut [u8], usize) -> io::Result<usize>,
) -> io::Result<&mut [u8]> {
    // pyOCD assumes that the length is at least 1: https://github.com/pyocd/pyOCD/issues/2102
    if buf.is_empty() {
        return Err(io::ErrorKind::ArgumentListTooLong.into());
    }
    // The GNU AArch64 simulator always writes eight zero bytes. Give it
    // enough space while still reporting the caller's actual buffer size.
    // https://github.com/RTEMS/sourceware-mirror-binutils-gdb/blob/gdb-18.1-release/sim/aarch64/simulator.c#L13837-L13846
    let size = buf.len();
    let mut scratch = [u8::MAX; 8];
    let small = cfg!(target_arch = "aarch64") && size < scratch.len();
    let dst = if small {
        &mut scratch[..]
    } else {
        // The host's count is unreliable. A NUL left over from an earlier call
        // could make an unterminated command line look valid.
        buf.fill(u8::MAX);
        &mut *buf
    };
    // CPUlator returns success without updating anything: https://cpulator.01xz.net/doc/
    dst[0] = 0;
    let reported = read(dst, size);
    if small {
        buf.copy_from_slice(&scratch[..size]);
    }
    let reported = reported?;
    if reported > buf.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // OpenOCD can include the NUL in the length or leave the length unchanged.
    // https://github.com/openocd-org/openocd/blob/v0.11.0/src/target/semihosting_common.c#L511-L515
    // https://github.com/openocd-org/openocd/blob/v0.10.0/src/target/arm_semihosting.c#L461-L478
    // pyOCD reports one byte less than it wrote, excluding the NUL.
    // https://github.com/pyocd/pyOCD/blob/0ce0fbd201010d617d7a4e3582c39b8e8561e33d/pyocd/debug/semihost.py#L654-L657
    let nul = buf.iter().position(|&byte| byte == 0).ok_or(io::ErrorKind::InvalidData)?;
    let len = if reported > nul { nul + 1 } else { nul };
    Ok(&mut buf[..len])
}

#[test]
fn test_get_cmdline() {
    fn check(bytes: &[u8], reported: usize, expected: &[u8]) {
        let mut buf = [0; 8];
        let cmd = get_cmdline(&mut buf, |buf, _| {
            buf[..bytes.len()].copy_from_slice(bytes);
            Ok(reported)
        })
        .unwrap();
        assert_eq!(cmd, expected);
    }
    check(b"", 8, b"\0"); // CPUlator
    check(b"\0", 0, b"");
    check(b"x\0", 0, b"x");
    check(b"p x\0", 2, b"p x"); // pyOCD
    check(b"p x\0", 3, b"p x"); // QEMU
    check(b"p x\0", 4, b"p x\0"); // OpenOCD
    check(b"p x\0", 8, b"p x\0"); // Old OpenOCD
    check(b"1234567\0", 7, b"1234567");

    let mut buf = *b"old\0data";
    for len in [3, 8] {
        let err = get_cmdline(&mut buf, |buf, _| {
            buf[..3].copy_from_slice(b"p x"); // No NUL.
            Ok(len)
        })
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
    let err = get_cmdline(&mut buf[..3], |dst, _| {
        dst[0] = b'x';
        Err(io::ErrorKind::Interrupted.into())
    })
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    assert_eq!(&buf[..3], &[b'x', u8::MAX, u8::MAX]);
    let err = get_cmdline(&mut buf, |_, _| Ok(usize::MAX)).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    let err = get_cmdline(&mut [], |_, _| unreachable!()).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::ArgumentListTooLong);
}

#[cfg(target_arch = "aarch64")]
#[test]
fn test_get_cmdline_small_buffer() {
    for len in 1..=8 {
        let mut buf = [0x55; 9];
        let cmd = get_cmdline(&mut buf[..len], |dst, size| {
            assert_eq!(size, len);
            dst[..8].fill(0); // GNU simulator
            Ok(size)
        })
        .unwrap();
        assert_eq!(cmd, b"\0");
        assert_eq!(buf[len], 0x55);
    }
    let mut buf = [0x55; 3];
    let cmd = get_cmdline(&mut buf, |dst, size| {
        dst[..size].copy_from_slice(b"ab\0");
        Ok(2)
    })
    .unwrap();
    assert_eq!(cmd, b"ab");
    assert_eq!(buf, *b"ab\0");
    let err = get_cmdline(&mut buf, |dst, _| {
        dst[..4].copy_from_slice(b"abc\0");
        Ok(3)
    })
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

/// [SYS_HEAPINFO (0x16)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-heapinfo-0x16)
pub fn sys_heapinfo() -> HeapInfo {
    let mut buf: HeapInfo = unsafe { mem::zeroed() };
    // The semihosting specification passes a pointer to a pointer. Some implementations write all
    // four words directly to the argument block.
    // https://github.com/blackmagic-debug/blackmagic/blob/v2.0.0/src/target/semihosting.c#L788-L797
    let ptr = ptr::addr_of_mut!(buf).cast::<c_void>();
    let mut block = HeapInfo { heap_base: ptr, ..buf };
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | ? (unmentioned) | ? (unmentioned) |                 |
    // | PARAMETER REGISTER | - (unchanged)   | - (unmentioned) | param_unchanged |
    // | buf                | updated         | - (unmentioned) |                 |
    unsafe {
        syscall_param_unchanged(OperationNumber::SYS_HEAPINFO, ParamRegW::ref_(&mut block));
    }
    if block.heap_base == ptr
        && block.heap_limit.is_null()
        && block.stack_base.is_null()
        && block.stack_limit.is_null()
    {
        buf
    } else {
        block
    }
}

/// [SYS_ISERROR (0x08)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-iserror-0x08)
pub fn sys_iserror(res: isize) -> bool {
    let block = [ParamRegR::signed(res)];
    // |                    | is not an error | is an error     |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | nonzero         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block              | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_ISERROR, ParamRegR::block(&block))
    };
    ret.unsigned() != 0
}

/// [SYS_ISTTY (0x09)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-istty-0x09)
pub fn sys_istty(fd: BorrowedFd<'_>) -> io::Result<bool> {
    let block = [ParamRegR::fd(fd)];
    // |                    | is a tty        | is a file       | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 1               | 0               | other           |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block              | - (unmentioned) | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_ISTTY, ParamRegR::block(&block))
    };
    match ret.unsigned() {
        1 => Ok(true),
        0 => Ok(false),
        _ => Err(from_errno()), // TODO: some host system doesn't set errno
    }
}

/// [SYS_OPEN (0x01)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-open-0x01)
///
/// # Debugger-specific behavior
///
/// The semihosting specification says that returned fd is nonzero, but [pyOCD](https://github.com/pyocd/pyOCD/blob/v0.47.0/pyocd/debug/semihost.py#L73-L78)
/// and [OpenOCD with GDB File-I/O](https://github.com/openocd-org/openocd/blob/v0.12.0/src/target/semihosting_common.c#L878)
/// return 0 for stdin.
pub fn sys_open(path: &CStr, mode: OpenMode) -> io::Result<OwnedFd> {
    let block =
        [ParamRegR::c_str(path), ParamRegR::unsigned(mode as usize), ParamRegR::c_str_len(path)];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | nonzero         | -1              |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block / path       | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_OPEN, ParamRegR::block(&block))
    };
    match ret.raw_fd() {
        Some(fd) => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
        None => Err(from_errno()),
    }
}

/// [SYS_READ (0x06)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-read-0x06)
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
    // |                    | fully filled    | on EOF          | partly filled   | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | == len          | < len           | > len || < 0    |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block / buf        | updated         | - (unmentioned) | updated         | ? (unmentioned) |                 |
    let ret =
        unsafe { syscall_param_unchanged(OperationNumber::SYS_READ, ParamRegW::block(&mut block)) };
    let not_read = ret.unsigned();
    if not_read <= len {
        let (filled, rest) = buf.split_at_mut(buf.len() - not_read);
        Ok((unsafe { slice_assume_init_mut(filled) }, rest))
    } else {
        debug_assert!(ret.signed().is_negative());
        Err(from_errno())
    }
}

/// [SYS_READC (0x07)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-readc-0x07)
///
/// # Debugger-specific behavior
///
/// The semihosting specification says that returned value is the byte read from the console, but
/// OpenOCD [may return a value that has not been entered](https://github.com/openocd-org/openocd/blob/v0.12.0/src/target/semihosting_common.c#L286)
/// if fails to read.
pub fn sys_readc() -> u8 {
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | updated         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    let ret = unsafe { syscall0_param_unchanged(OperationNumber::SYS_READC) };
    ret.u8()
}

/// [SYS_REMOVE (0x0E)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-remove-0x0e)
/// (Equivalent to [`fs::remove_file`](crate::fs::remove_file))
pub fn sys_remove(path: &CStr) -> io::Result<()> {
    let block = [ParamRegR::c_str(path), ParamRegR::c_str_len(path)];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | nonzero         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block / path       | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_REMOVE, ParamRegR::block(&block))
    };
    if ret.unsigned() == 0 { Ok(()) } else { Err(from_errno()) }
}

/// [SYS_RENAME (0x0F)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-rename-0x0f)
/// (Equivalent to [`fs::rename`](crate::fs::rename))
pub fn sys_rename(from: &CStr, to: &CStr) -> io::Result<()> {
    let block = [
        ParamRegR::c_str(from),
        ParamRegR::c_str_len(from),
        ParamRegR::c_str(to),
        ParamRegR::c_str_len(to),
    ];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | nonzero         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block / from / to  | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_RENAME, ParamRegR::block(&block))
    };
    if ret.unsigned() == 0 { Ok(()) } else { Err(from_errno()) }
}

/// [SYS_SEEK (0x0A)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-seek-0x0a)
///
/// # Safety
///
/// `abs_pos` must not exceed the length returned by [`sys_flen`] for this file
/// unless the host defines the behavior of such seeks.
pub unsafe fn sys_seek(fd: BorrowedFd<'_>, abs_pos: usize) -> io::Result<()> {
    let block = [ParamRegR::fd(fd), ParamRegR::unsigned(abs_pos)];
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | 0               | negative        |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    // | block              | - (unmentioned) | - (unmentioned) | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_SEEK, ParamRegR::block(&block))
    };
    if ret.unsigned() == 0 {
        Ok(())
    } else {
        debug_assert!(ret.signed().is_negative());
        Err(from_errno())
    }
}

/// [SYS_SYSTEM (0x12)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-system-0x12)
pub fn sys_system(cmd: &CStr) -> usize {
    // On exit, the RETURN REGISTER contains the return status.
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | updated         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    // | block / cmd        | - (unmentioned) | readonly        |
    let block = [ParamRegR::c_str(cmd), ParamRegR::c_str_len(cmd)];
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_SYSTEM, ParamRegR::block(&block))
    };
    ret.unsigned()
}

/// [SYS_TICKFREQ (0x31)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-tickfreq-0x31)
pub fn sys_tickfreq() -> io::Result<usize> {
    // |                    | on success      | on failure      |                 |
    // | ------------------ | --------------- | --------------- | --------------- |
    // | RETURN REGISTER    | other           | -1              |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned) | param_unchanged |
    let ret = unsafe { syscall0_param_unchanged(OperationNumber::SYS_TICKFREQ) };
    if ret.signed() == -1 { Err(from_errno()) } else { Ok(ret.unsigned()) }
}

/// [SYS_TIME (0x11)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-time-0x11)
///
/// # Debugger-specific behavior
///
/// The semihosting specification says that the return value always contains the number of seconds,
/// but some implementations return `usize::MAX` on failure.
pub fn sys_time() -> usize {
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | updated         |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    let ret = unsafe { syscall0_param_unchanged(OperationNumber::SYS_TIME) };
    ret.unsigned()
}

/// [SYS_WRITE (0x05)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-write-0x05)
///
/// If you want the behavior same as [`io::Write::write`] (return the number of bytes written),
/// use [`sys::write`](crate::sys::write) instead.
pub fn sys_write(fd: BorrowedFd<'_>, buf: &[u8]) -> io::Result<usize> {
    let len = buf.len();
    if len == 0 {
        return Ok(0);
    }
    let block = [ParamRegR::fd(fd), ParamRegR::buf(buf), ParamRegR::unsigned(len)];
    // |                    | fully filled    | partly filled / on failure |                 |
    // | ------------------ | --------------- | -------------------------- | --------------- |
    // | RETURN REGISTER    | 0               | nonzero                    |                 |
    // | PARAMETER REGISTER | - (unmentioned) | - (unmentioned)            | param_unchanged |
    // | block / buf        | - (unmentioned) | - (unmentioned)            | readonly        |
    let ret = unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_WRITE, ParamRegR::block(&block))
    };
    let not_written = ret.unsigned();
    if not_written < len {
        Ok(not_written)
    } else {
        // At least on qemu-system-arm 7.2, if fd is a read-only file,
        // the full length is returned instead of an error.
        Err(from_errno())
    }
}
pub(crate) fn write(fd: BorrowedFd<'_>, buf: &[u8]) -> io::Result<usize> {
    let not_written = sys_write(fd, buf)?;
    Ok(buf.len() - not_written)
}

/// [SYS_WRITEC (0x03)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-writec-0x03)
pub fn sys_writec(character: u8) {
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | corrupted       |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    // | character          | - (unmentioned) | readonly        |
    unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_WRITEC, ParamRegR::ref_(&character));
    }
}

/// [SYS_WRITE0 (0x04)](https://github.com/ARM-software/abi-aa/blob/2026Q3/semihosting/semihosting.rst#sys-write0-0x04)
pub fn sys_write0(string: &CStr) {
    // |                    | always          |                 |
    // | ------------------ | --------------- | --------------- |
    // | RETURN REGISTER    | corrupted       |                 |
    // | PARAMETER REGISTER | - (unmentioned) | param_unchanged |
    // | string             | - (unmentioned) | readonly        |
    unsafe {
        syscall_param_unchanged_readonly(OperationNumber::SYS_WRITE0, ParamRegR::c_str(string));
    }
}
