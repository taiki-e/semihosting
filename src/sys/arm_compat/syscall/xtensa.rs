// SPDX-License-Identifier: Apache-2.0 OR MIT

use core::arch::asm;

// Espressif OpenOCD returns errno in a3 even on success, so always clobber a3.
// https://github.com/espressif/openocd-esp32/blob/213f34c1676111fd44c6b0dbdf9c67f1344b4ed3/src/target/espressif/esp_xtensa_semihosting.c#L20-L39
pub(crate) use self::{
    syscall as syscall_param_unchanged, syscall_readonly as syscall_param_unchanged_readonly,
};
use super::{OperationNumber, ParamRegR, ParamRegW, RetReg};

macro_rules! trap {
    () => {
        "break 1, 14"
    };
}

/// Raw semihosting call with a parameter that will be read + modified by the host.
#[inline]
pub unsafe fn syscall(number: OperationNumber, parameter: ParamRegW<'_>) -> RetReg {
    let ret;
    unsafe {
        asm!(
            trap!(),
            inout("a2") number.0 => ret, // OPERATION NUMBER REGISTER => RETURN REGISTER
            inout("a3") parameter.0 => _, // PARAMETER REGISTER => errno
            options(nostack, preserves_flags),
        );
    }
    RetReg(ret)
}

/// Raw semihosting call with a parameter that will be read (but not modified) by the host.
#[inline]
pub unsafe fn syscall_readonly(number: OperationNumber, parameter: ParamRegR<'_>) -> RetReg {
    let ret;
    unsafe {
        asm!(
            trap!(),
            inout("a2") number.0 => ret, // OPERATION NUMBER REGISTER => RETURN REGISTER
            inout("a3") parameter.0 => _, // PARAMETER REGISTER => errno
            options(nostack, preserves_flags, readonly),
        );
    }
    RetReg(ret)
}

#[inline]
pub(crate) unsafe fn syscall_noreturn_readonly(
    number: OperationNumber,
    parameter: ParamRegR<'_>,
) -> ! {
    unsafe {
        asm!(
            trap!(),
            // An infinite loop to prevent the noreturn contract from being violated when a
            // semihosting call doesn't work for some reason.
            "2:",
                "j 2b",
            in("a2") number.0, // OPERATION NUMBER REGISTER
            in("a3") parameter.0, // PARAMETER REGISTER
            options(nostack, noreturn, preserves_flags, readonly),
        )
    }
}
