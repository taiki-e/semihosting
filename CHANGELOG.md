# Changelog

All notable changes to this project will be documented in this file.

This project adheres to [Semantic Versioning](https://semver.org).

Releases may yanked if there is a security bug, a soundness bug, or a regression.

<!--
Note: In this file, do not use the hard wrap in the middle of a sentence for compatibility with GitHub comment style markdown rendering.
-->

## [Unreleased]

- Stabilize `env::args` under the `args` feature and remove `experimental::env`.

  Replace `experimental::env::args::<N>()` and `experimental::env::args_in(&mut buf)` with `env::args(&mut buf)`, where `buf` is a caller-provided `[u8; N]`. On Arm-compatible targets, only ASCII spaces separate arguments. Quotes and tabs are literal. MIPS preserves each UHI argument.

- Move `experimental::time::{SystemTime,SystemTimeError}` `time` and stabilize them under the `time` feature. ([#55](https://github.com/taiki-e/semihosting/pull/55))

  - `SystemTime::now()` now returns `io::Result<SystemTime>` and treats a `SYS_TIME` result of `usize::MAX` as `InvalidData` because some host's semihosting implementations return it fails or is unsupported.
  - `SystemTime::elapsed` is removed in favor of `SystemTime::now()?.duration_since(start)`.

- Change `experimental::time::Instant::{now,elapsed}` to return `io::Result<{Instant,Duration}>` instead of `{Instant,Duration}`.

- Remove deprecated `sys::arm_compat::sys_read` and rename `sys::arm_compat::sys_read_orig` to `sys_read`.

- Remove deprecated `sys::arm_compat::sys_write` and rename `sys::arm_compat::sys_write_orig` to `sys_write`.

- Remove deprecated `sys::arm_compat::sys_get_cmdline` and rename `sys::arm_compat::sys_get_cmdline_uninit` to `sys_get_cmdline`. The new function takes `&mut [u8]` instead of `&mut [MaybeUninit<u8>]`.

- Remove `sys::arm_compat::CommandLine`.

- Change `sys::arm_compat::sys_time` to return `usize` instead of `io::Result<usize>`.

- Change `sys::mips::mips_exit` to return `!` instead of `()`.

- Make `sys::arm_compat::HeapInfo` and `sys::mips::uhi_stat` `#[non_exhaustive]`.

- `sys::*::syscall::*Reg*::usize` no longer expose provenance. Use `ptr` methods instead.

- Fix `sys::arm_compat::sys_get_cmdline` losing the final byte when the host underreports the length, as in [pyOCD](https://github.com/pyocd/pyOCD/blob/0ce0fbd201010d617d7a4e3582c39b8e8561e33d/pyocd/debug/semihost.py#L654-L657). The function now initializes the entire buffer and rejects nonempty command lines without a NUL terminator.

- Protect buffers shorter than eight bytes passed to `sys::arm_compat::sys_get_cmdline` from an eight-byte write by the [GNU AArch64 simulator](https://github.com/RTEMS/sourceware-mirror-binutils-gdb/blob/gdb-18.1-release/sim/aarch64/simulator.c#L13837-L13846).

## [0.1.27] - 2026-12-12

- Fix bug in check for seeking outside the current extent of the file object on Arm-compatible targets. ([374b53c](https://github.com/taiki-e/semihosting/commit/374b53c9e76dd819c96252e182f5be5efe15bfa8))

  Note: This may cause previously successful seeks to fail if the host's semihosting implementation returns an incorrect value for `SYS_FLEN`.

- Fix bug in 32-bit Arm semihosting calls when called from Supervisor mode (without `trap-hlt` feature) or Undefined mode (with `trap-hlt` feature) and when the exception is really taken instead of being intercepted by an emulator. ([0c610ca](https://github.com/taiki-e/semihosting/commit/0c610cabe20aa2edf1253fd78994412560d7a413), [1367e34](https://github.com/taiki-e/semihosting/commit/1367e34e2039372cdaa0757af4080022c924b7f2))

- Fix bug in `SYS_READC` with QEMU and `SYS_FLEN` (used in `File::metadata` and `File::seek`) with QEMU+GDB. ([75a1c35](https://github.com/taiki-e/semihosting/commit/75a1c3591e04c45888ca8604d871969409c09a2d))

- Fix `sys::arm_compat::sys_heapinfo` bug. ([3d7d576](https://github.com/taiki-e/semihosting/commit/3d7d5765e74c69e68f98abd58ca5fc1b02f86020))

- Fix `experimental::random` bug. ([eed028c](https://github.com/taiki-e/semihosting/commit/eed028c65592d93ece2a5f22e7b58c68553cd7d2))

- Reject invalid input in `sys::mips::mips_plog`. ([96bd64c](https://github.com/taiki-e/semihosting/commit/96bd64c189f31a913efa9702bda37af0e7712033))

- Remove some debug assertions that might trigger in environments other than QEMU. ([127a8ea](https://github.com/taiki-e/semihosting/commit/127a8eaa313179c520d829c2d915d7aa77db5062))

  These were based on the semihosting specification, but we found that the specification were being ignored some cases in OpenOCD and pyOCD.

## [0.1.26] - 2026-11-29

- Add `experimental::env::args_in`, which reads arguments directly into a caller-provided buffer. This can reduce stack usage compared to `args`, especially for large buffers. ([#36](https://github.com/taiki-e/semihosting/pull/36), thanks @CordlessCoder)

- Fix `experimental::env::{args, args_in}` bug with OpenOCD and Renode. ([#34](https://github.com/taiki-e/semihosting/pull/34), thanks @jakobjung10)

- Fix `experimental::env::{args, args_in}` bug with pyOCD which [has stronger assumptions about input of SYS_GET_CMDLINE than other semihosting implementations](https://github.com/pyocd/pyOCD/issues/2102). ([dd1ab04](https://github.com/taiki-e/semihosting/commit/dd1ab047b37f2fb2017c8c728fad7b20912840b5))

- Fix `experimental::env::{args, args_in}` bug where trailing empty argument is missed on Arm-compat semihosting. ([3e50880](https://github.com/taiki-e/semihosting/commit/3e508809012ed61c9bd8a0f27e80f8b026ffa1ea))

- Work around an old OpenOCD bug on SYS_GET_CMDLINE. ([250c87c](https://github.com/taiki-e/semihosting/commit/250c87cf2b71c543b0a896eecc8ac7b0449b7433))

- On MIPS, `experimental::env::{args, args_in}` now preserve UHI argv entries verbatim. Pass each argument separately instead of packing a command line into one entry. ([75b401c](https://github.com/taiki-e/semihosting/commit/75b401ce65c9ac6fa699335b50b3367a50ffa16c))

- Fix `sys::arm_compat::sys_elapsed` on 32-bit big-endian targets. ([3e20df8](https://github.com/taiki-e/semihosting/commit/3e20df8536f4e212859fbf940cf6688617f18920))

- Improve `-C target-feature` handling on stable and old nightly. ([25f2500](https://github.com/taiki-e/semihosting/commit/25f250003629986f8df5b81850bca45f5b7bc6ac), [aed3ccc](https://github.com/taiki-e/semihosting/commit/aed3ccc5017894fa044bfc2d513852f336e7fe9b))

- Improve compile-time detection of arm target features on stable. ([9cf5b86](https://github.com/taiki-e/semihosting/commit/9cf5b865fe1fdcc06fa6d9050aca478a882d4197), [e253028](https://github.com/taiki-e/semihosting/commit/e253028ce310bb372baf3009317a7960d1aed470))

## [0.1.25] - 2026-03-08

- Improve LoongArch32 support for old nightly. ([07f2579](https://github.com/taiki-e/semihosting/commit/07f2579f8a53f8b22b90491f44425b66025c963e))

## [0.1.24] - 2026-01-15

- Support LoongArch32 and LoongArch64. ([#24](https://github.com/taiki-e/semihosting/pull/24))

- Add `experimental::random::{fill_bytes, fill_uninit_bytes}` under experimental `random` feature. ([#23](https://github.com/taiki-e/semihosting/pull/23), [a5031c3](https://github.com/taiki-e/semihosting/commit/a5031c312e26e50c37858cdc60d4e5ae368e0158), [592c59a](https://github.com/taiki-e/semihosting/commit/592c59a9ef46825437c24499c429cf120265017e))

- Documentation improvements.

## [0.1.23] - 2026-01-12

- `experimental::time` improvements:
  - Add `Instant`. ([c412f9f](https://github.com/taiki-e/semihosting/commit/c412f9f48b0c9b08c8c88dade0b46c416ed838b6))
  - Re-export `Duration` `TryFromFloatSecsError` from `core::time`. ([c412f9f](https://github.com/taiki-e/semihosting/commit/c412f9f48b0c9b08c8c88dade0b46c416ed838b6))
  - Implement `core::error::Error` for `SystemTimeError`. ([c412f9f](https://github.com/taiki-e/semihosting/commit/c412f9f48b0c9b08c8c88dade0b46c416ed838b6))

- `sys` improvements:
  - Add `read`, `read_uninit`, `write`, `close`, `arm_compat::sys_read_orig`, and `arm_compat::sys_write_orig`, and deprecate `arm_compat::sys_read` and `arm_compat::sys_write`. See deprecation notes of [`arm_compat::sys_read`](https://docs.rs/semihosting/0.1/semihosting/sys/arm_compat/fn.sys_read.html) and [`arm_compat::sys_write`](https://docs.rs/semihosting/0.1/semihosting/sys/arm_compat/fn.sys_write.html) for details. ([741b9bd](https://github.com/taiki-e/semihosting/commit/741b9bdec178f4a27e1e76e0582a011697625293))
  - Add `arm_compat::sys_get_cmdline_uninit`, and deprecate `arm_compat::sys_get_cmdline` in favor of `sys_get_cmdline_uninit`. ([9f46540](https://github.com/taiki-e/semihosting/commit/9f4654092c498805c9ae238b541ceb92b870d57e), [af23159](https://github.com/taiki-e/semihosting/commit/af231592f4cf86b60fee151dc1cf52617a961015))
  - Add `arm_compat::syscall::ParamRegR::c_str_len`. ([a30da16](https://github.com/taiki-e/semihosting/commit/a30da167c61593bef8f765dec8b3628eb376782c))
  - Add `mips::syscall::ParamRegR::ref_`. ([1a3f6a9](https://github.com/taiki-e/semihosting/commit/1a3f6a9b7a4160c8e3ad5594ebde34a81406ba6f))

- Various optimizations:
  - Optimize `process::{exit,abort}`. ([7d32f79](https://github.com/taiki-e/semihosting/commit/7d32f7940f2a18532c30f890198099a4f466981b))
  - Optimize `experimental::env::args`. ([9f46540](https://github.com/taiki-e/semihosting/commit/9f4654092c498805c9ae238b541ceb92b870d57e))
  - Optimize various semihosting calls on AArch64, Arm, RISC-V, Xtensa. ([f65bb43](https://github.com/taiki-e/semihosting/commit/f65bb435c028d036d4c2e1914eed485205a6aecc))

- Documentation improvements.

## [0.1.22] - 2026-01-10

- Add `sys::mips::mips_plog` (almost equivalent to `sys::arm_compat::sys_write0`). ([7a3cde1](https://github.com/taiki-e/semihosting/commit/7a3cde189ec8760df93cb51afc0996f4edc664ad))

- Improve `io::ErrorKind` detection on MIPS. ([911e563](https://github.com/taiki-e/semihosting/commit/911e563abbb57b0ba6e4ad19260427f8f7a340c7))

- Enable [release immutability](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases).

- Documentation improvements.

## [0.1.21] - 2025-11-30

- Fix build error on pre-1.80 Rust when `alloc` feature is enabled. ([adad165](https://github.com/taiki-e/semihosting/commit/adad165ae45d048c24bc984be80e236717b22815))

## [0.1.20] - 2025-03-19

- Add `io::ErrorKind::InvalidFilename` variant to reflect [upstream stabilization in Rust 1.87](https://github.com/rust-lang/rust/pull/134076). ([b6f25e3](https://github.com/taiki-e/semihosting/commit/b6f25e33031c6aa9c4198cf78157170f4030c7a6))

## [0.1.19] - 2025-02-19

- Change to open stdio handles (`io::Std{in,out,err}`) in "text" mode due to some tools doesn't support opening them in "binary" mode. ([#16](https://github.com/taiki-e/semihosting/issues/16))

  This doesn't change the open behavior on files such as `fs::File`.

- Implement `From<alloc::ffi::NulError>` and `From<alloc::collections::TryReserveError>` for `io::Error` when `alloc` feature is enabled to align `std::io::Error`.

- Implement `io::{Read,Write,Seek}` for `&mut impl io::{Read,Write,Seek}` and `alloc::boxed::Box<impl {Read,Write,Seek}>` (when `alloc` feature is enabled) to align `std::io`.

- Implement `io::Read` for `&[u8]` and `alloc::collections::VecDeque<u8>` (when `alloc` feature is enabled) to align `std::io`.

- Implement `io::Write` for `&mut [u8]`, `alloc::vec::Vec<u8>` (when `alloc` feature is enabled), and `alloc::collections::VecDeque<u8>` (when `alloc` feature is enabled) to align `std::io`.

## [0.1.18] - 2025-01-06

- Add `io::ErrorKind::CrossesDevices` variant to reflect [upstream stabilization in Rust 1.85](https://github.com/rust-lang/rust/pull/130209). ([0a09ce5](https://github.com/taiki-e/semihosting/commit/0a09ce540784739f972e76fe719a573a744b98eb))

- Add `io::ErrorKind::QuotaExceeded` variant to reflect [upstream stabilization in Rust 1.85](https://github.com/rust-lang/rust/pull/130254). ([36b069a](https://github.com/taiki-e/semihosting/commit/36b069ab0e56b25bb64b5d7390ece5ce41534c94))

## [0.1.17] - 2024-12-04

- Respect [`RUSTC_BOOTSTRAP=-1` recently added in nightly](https://github.com/rust-lang/rust/pull/132993) in rustc version detection.

- Documentation improvements.

## [0.1.16] - 2024-10-13

- Add more `io::ErrorKind` variants to reflect [upstream stabilization in Rust 1.83](https://github.com/rust-lang/rust/pull/128316). ([9677c7b](https://github.com/taiki-e/semihosting/commit/9677c7be05fee821113e9d36b34e8815532e6f5c))

- Improve compile error messages. ([80f1153](https://github.com/taiki-e/semihosting/commit/80f115310a28e44c2d48b3cc714fc1048aa67386))

## [0.1.15] - 2024-09-15

- Add `process::{ExitCode,Termination}`.

## [0.1.14] - 2024-08-23

- Add `#[must_use]` to `OwnedFd::into_raw_fd`.

## [0.1.13] - 2024-07-22

- Open files in "binary" mode to match `std::fs::File`'s behavior. ([#12](https://github.com/taiki-e/semihosting/issues/12))

## [0.1.12] - 2024-07-09

- Fix [build issue with `esp` toolchain](https://github.com/taiki-e/semihosting/issues/11).

## [0.1.11] - 2024-06-16

**Note:** This release has been yanked due to an issue fixed in 0.1.12.

- Implement `core::error::Error` for `semihosting::io::Error` at Rust 1.81+. ([8701460](https://github.com/taiki-e/semihosting/commit/8701460101e5c9838bb09062435590f834837861))

## [0.1.10] - 2024-05-06

- Make `impl<Fd: AsFd>` impl take `?Sized`. ([2c7b911](https://github.com/taiki-e/semihosting/commit/2c7b9112a42b14f27def67f3b6fd35258c6f2f2b))

## [0.1.9] - 2024-04-21

- Add `trap-hlt` feature to use `HLT` instruction on Arm A+R profile. See the [documentation](https://github.com/taiki-e/semihosting#optional-features-trap-hlt) for details.

## [0.1.8] - 2024-04-21

- Respect `RUSTC_WRAPPER` in rustc version detection.

- Documentation improvements.

## [0.1.7] - 2024-03-21

- Support Xtensa (OpenOCD Semihosting) under the `openocd-semihosting` feature. ([#9](https://github.com/taiki-e/semihosting/pull/9))

## [0.1.6] - 2024-03-02

- Documentation improvements.

## [0.1.5] - 2023-12-27

- Expose raw syscall interface as public API. ([#7](https://github.com/taiki-e/semihosting/pull/7), thanks @t-moe)

## [0.1.4] - 2023-08-25

- Update `unwinding` to 0.2.

## [0.1.3] - 2023-07-27

- Fix build error on MIPS32r6 and MIPS64r6 since [nightly-2023-07-19's target_arch change](https://github.com/rust-lang/rust/pull/112374).

## [0.1.2] - 2023-05-06

- Enable `portable-atomic`'s `require-cas` feature to display helpful error messages to users on targets requiring additional action on the user side to provide atomic CAS.

## [0.1.1] - 2023-04-09

- Improve panic message on stable.

## [0.1.0] - 2023-03-22

Initial release

[Unreleased]: https://github.com/taiki-e/semihosting/compare/v0.1.27...HEAD
[0.1.27]: https://github.com/taiki-e/semihosting/compare/v0.1.26...v0.1.27
[0.1.26]: https://github.com/taiki-e/semihosting/compare/v0.1.25...v0.1.26
[0.1.25]: https://github.com/taiki-e/semihosting/compare/v0.1.24...v0.1.25
[0.1.24]: https://github.com/taiki-e/semihosting/compare/v0.1.23...v0.1.24
[0.1.23]: https://github.com/taiki-e/semihosting/compare/v0.1.22...v0.1.23
[0.1.22]: https://github.com/taiki-e/semihosting/compare/v0.1.21...v0.1.22
[0.1.21]: https://github.com/taiki-e/semihosting/compare/v0.1.20...v0.1.21
[0.1.20]: https://github.com/taiki-e/semihosting/compare/v0.1.19...v0.1.20
[0.1.19]: https://github.com/taiki-e/semihosting/compare/v0.1.18...v0.1.19
[0.1.18]: https://github.com/taiki-e/semihosting/compare/v0.1.17...v0.1.18
[0.1.17]: https://github.com/taiki-e/semihosting/compare/v0.1.16...v0.1.17
[0.1.16]: https://github.com/taiki-e/semihosting/compare/v0.1.15...v0.1.16
[0.1.15]: https://github.com/taiki-e/semihosting/compare/v0.1.14...v0.1.15
[0.1.14]: https://github.com/taiki-e/semihosting/compare/v0.1.13...v0.1.14
[0.1.13]: https://github.com/taiki-e/semihosting/compare/v0.1.12...v0.1.13
[0.1.12]: https://github.com/taiki-e/semihosting/compare/v0.1.11...v0.1.12
[0.1.11]: https://github.com/taiki-e/semihosting/compare/v0.1.10...v0.1.11
[0.1.10]: https://github.com/taiki-e/semihosting/compare/v0.1.9...v0.1.10
[0.1.9]: https://github.com/taiki-e/semihosting/compare/v0.1.8...v0.1.9
[0.1.8]: https://github.com/taiki-e/semihosting/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/taiki-e/semihosting/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/taiki-e/semihosting/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/taiki-e/semihosting/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/taiki-e/semihosting/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/taiki-e/semihosting/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/taiki-e/semihosting/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/taiki-e/semihosting/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/taiki-e/semihosting/releases/tag/v0.1.0
