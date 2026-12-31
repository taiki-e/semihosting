// SPDX-License-Identifier: Apache-2.0 OR MIT

cfg_sel!({
    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "loongarch32",
        target_arch = "loongarch64",
        all(target_arch = "xtensa", feature = "openocd-semihosting"),
    ))]
    {
        pub(crate) use crate::sys::arm_compat::sys_get_cmdline as read_args;

        pub(crate) const ARG_SEPARATOR: u8 = b' ';

        pub(crate) fn arg_data(buf: &[u8]) -> Option<&[u8]> {
            // SYS_GET_CMDLINE may include or exclude the trailing NUL in its count.
            let cmdline = buf.strip_suffix(b"\0").unwrap_or(buf);
            (!cmdline.is_empty()).then_some(cmdline)
        }
    }
    #[cfg(any(
        target_arch = "mips",
        target_arch = "mips32r6",
        target_arch = "mips64",
        target_arch = "mips64r6",
    ))]
    {
        use crate::{
            io,
            sys::mips::{mips_argc, mips_argn, mips_argnlen},
        };

        pub(crate) const ARG_SEPARATOR: u8 = b'\0';

        pub(crate) fn read_args(buf: &mut [u8]) -> io::Result<&[u8]> {
            let mut start = 0;
            for i in 0..mips_argc() {
                let len = mips_argnlen(i)?;
                start += read_arg(&mut buf[start..], len, |arg| {
                    // SAFETY: UHI_ARGNLEN excludes the NUL. We reserved len + 1 bytes
                    // for the same argument, which must remain unchanged between calls.
                    unsafe { mips_argn(i, arg.as_mut_ptr()) }
                })?;
            }
            Ok(&buf[..start])
        }

        fn read_arg(
            buf: &mut [u8],
            len: usize,
            read: impl FnOnce(&mut [u8]) -> io::Result<()>,
        ) -> io::Result<usize> {
            let arg = buf.get_mut(..=len).ok_or(io::ErrorKind::ArgumentListTooLong)?;
            // A stale NUL must not hide a missing terminator.
            arg[len] = u8::MAX;
            read(arg)?;
            if arg[len] != 0 || arg[..len].contains(&0) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(arg.len())
        }

        #[test]
        fn test_read_arg() {
            let mut buf = [0; 3];
            for len in [3, usize::MAX] {
                let err = read_arg(&mut buf, len, |_| unreachable!()).unwrap_err();
                assert_eq!(err.kind(), io::ErrorKind::ArgumentListTooLong);
            }
            for bytes in [&b"ab"[..], b"a\0\0"] {
                let err = read_arg(&mut buf, 2, |arg| {
                    arg[..bytes.len()].copy_from_slice(bytes);
                    Ok(())
                })
                .unwrap_err();
                assert_eq!(err.kind(), io::ErrorKind::InvalidData);
            }
        }

        pub(crate) fn arg_data(buf: &[u8]) -> Option<&[u8]> {
            // No arguments produce no bytes. One empty argument produces a single NUL.
            buf.strip_suffix(b"\0")
        }
    }
    #[cfg(else)]
    {
        use crate::io;

        pub(crate) const ARG_SEPARATOR: u8 = b'\0';

        pub(crate) fn read_args(_buf: &mut [u8]) -> io::Result<&[u8]> {
            Err(io::ErrorKind::Unsupported.into())
        }
        pub(crate) fn arg_data(_buf: &[u8]) -> Option<&[u8]> {
            unreachable!()
        }
    }
});
