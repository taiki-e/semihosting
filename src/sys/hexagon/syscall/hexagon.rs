// SPDX-License-Identifier: Apache-2.0 OR MIT

// The operation number goes in `r0`. The function suffix counts argument
// registers. For example, `SYS_SEEK` takes a pointer to a two-word block in
// `r1` ([`syscall1_readonly`]), while `SYS_READDIR` takes its arguments
// directly in `r1` and `r2` ([`syscall2`]).
//
// Returning calls yield the registers `(r0, r1)`. Check the operation's
// failure value in `r0` before interpreting `r1` as an error number.
// Counter operations return the low word in `r0` and the high word in `r1`.
// https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/common-semi-target.c#L14-L30
// https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L232-L244
// https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L714-L724

use core::{arch::asm, ffi::c_void};

use super::{OperationNumber, ParamRegR, ParamRegW, RetReg};

// The argument type describes access through the supplied pointers. The trap
// can also use guest memory implicitly (e.g., QEMU stages SYS_READC below
// the stack pointer). The Hexagon semihosting ABI makes no flag guarantee.
// https://github.com/qemu/qemu/blob/v11.2.0/semihosting/arm-compat-semi.c#L495-L498
// https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/common-semi-target.c#L42-L46
macro_rules! trap {
    () => {
        "trap0(#0)"
    };
}

/// Raw semihosting call without arguments.
///
/// # Safety
///
/// The operation must accept no arguments, and the caller must satisfy its
/// requirements.
#[inline]
pub unsafe fn syscall0(number: OperationNumber) -> (RetReg, RetReg) {
    unsafe { syscall1(number, ParamRegW::unsigned(0)) }
}

/// Raw semihosting call with one argument register.
///
/// # Safety
///
/// `arg1` must satisfy the operation's requirements, including the layout and
/// validity of any memory the host will access.
#[inline]
pub unsafe fn syscall1(number: OperationNumber, arg1: ParamRegW<'_>) -> (RetReg, RetReg) {
    unsafe { trap1(number, arg1.0) }
}

/// Raw semihosting call with one register argument pointing to read-only data or holding a value.
///
/// # Safety
///
/// The requirements of [`syscall1`] apply. The host must not write through `arg1`.
#[inline]
pub unsafe fn syscall1_readonly(number: OperationNumber, arg1: ParamRegR<'_>) -> (RetReg, RetReg) {
    unsafe { trap1(number, arg1.0) }
}

#[inline]
unsafe fn trap1(number: OperationNumber, arg1: *const c_void) -> (RetReg, RetReg) {
    let r0;
    let r1;
    unsafe {
        asm!(
            trap!(),
            inout("r0") number.0 => r0,
            inout("r1") arg1 => r1,
        );
    }
    (RetReg(r0), RetReg(r1))
}

/// Raw semihosting call with two argument registers.
///
/// # Safety
///
/// Both arguments must satisfy the operation's requirements, including the
/// layout and validity of any memory the host will access.
#[inline]
pub unsafe fn syscall2(
    number: OperationNumber,
    arg1: ParamRegW<'_>,
    arg2: ParamRegW<'_>,
) -> (RetReg, RetReg) {
    unsafe { trap2(number, arg1.0, arg2.0) }
}

/// Raw semihosting call with two register arguments pointing to read-only data or holding values.
///
/// # Safety
///
/// The requirements of [`syscall2`] apply. The host must not write through either argument.
#[inline]
pub unsafe fn syscall2_readonly(
    number: OperationNumber,
    arg1: ParamRegR<'_>,
    arg2: ParamRegR<'_>,
) -> (RetReg, RetReg) {
    unsafe { trap2(number, arg1.0, arg2.0) }
}

#[inline]
unsafe fn trap2(
    number: OperationNumber,
    arg1: *const c_void,
    arg2: *const c_void,
) -> (RetReg, RetReg) {
    let r0;
    let r1;
    unsafe {
        asm!(
            trap!(),
            inout("r0") number.0 => r0,
            inout("r1") arg1 => r1,
            inout("r2") arg2 => _,
        );
    }
    (RetReg(r0), RetReg(r1))
}

#[inline]
pub(crate) unsafe fn syscall2_noreturn_readonly(
    number: OperationNumber,
    arg1: ParamRegR<'_>,
    arg2: ParamRegR<'_>,
) -> ! {
    unsafe {
        asm!(
            trap!(),
            // An infinite loop to prevent the noreturn contract from being violated when a
            // semihosting call doesn't work for some reason.
            "2:",
                "jump 2b",
            in("r0") number.0,
            in("r1") arg1.0,
            in("r2") arg2.0,
            options(noreturn),
        )
    }
}
