// SPDX-License-Identifier: Apache-2.0 OR MIT

#![no_main]
#![no_std]

use core::{arch::global_asm, mem::MaybeUninit};

use semihosting::{
    c,
    experimental::env,
    process,
    sys::arm_compat::{sys_get_cmdline_uninit, sys_write0},
};

#[cfg(target_arch = "arm")]
global_asm!(
    ".section .text._start,\"ax\"",
    ".arm",
    ".global _start",
    "_start:",
    "ldr sp, =_stack",
    "b run",
);
#[cfg(target_arch = "riscv32")]
global_asm!(
    ".section .text._start,\"ax\"",
    ".global _start",
    "_start:",
    "la sp, _stack",
    "tail run",
);

#[no_mangle]
extern "C" fn run() -> ! {
    // Both hosts count the NUL in the returned length, unlike QEMU.
    const CMD: &[u8; 8] = b"p 'a b'\0";
    let mut buf = [MaybeUninit::new(0xFF); CMD.len()];
    assert!(sys_get_cmdline_uninit(&mut buf[..CMD.len() - 1]).is_err());
    assert_eq!(sys_get_cmdline_uninit(&mut buf).unwrap(), CMD);

    let expected = [Ok("p"), Ok("a b")];
    let owned = env::args::<{ CMD.len() }>().unwrap();
    assert!((&owned).eq(expected));
    assert!(env::args_in(&mut buf).unwrap().eq(expected));

    sys_write0(c!("SEMIHOSTING_HOSTS_OK\n"));
    process::exit(0)
}
