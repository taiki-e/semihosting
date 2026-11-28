// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::env;

fn main() {
    let ram = match &*env::var("TARGET").unwrap() {
        "armv7a-none-eabi" => "0x10000",
        "riscv32imac-unknown-none-elf" => "0x80000000",
        target => panic!("unsupported semihosting host test target: {target}"),
    };
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=link.x");
    println!("cargo:rustc-link-arg=--defsym=RAM_BASE={ram}");
    println!("cargo:rustc-link-arg=-T{}/link.x", env!("CARGO_MANIFEST_DIR"));
}
