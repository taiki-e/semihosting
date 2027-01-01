// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Access to the program's arguments.

use core::{fmt, str};

use crate::{io, sys::env as sys};

/// An iterator over the arguments of a program, returned by [`args`].
///
/// Each item borrows from the buffer passed to [`args`]. An argument that is
/// not valid UTF-8 yields an error. Iteration can continue with the next argument.
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct Args<'a> {
    remaining: Option<&'a [u8]>,
}

/// Reads the arguments supplied by the host into `buf` and returns an iterator over them.
///
/// Each call reads the arguments from the host. Some hosts only support reading
/// them once. The first argument, if present, need not be the program name.
///
/// # Platform-specific behavior
///
/// - On Arm-compatible targets, `SYS_GET_CMDLINE` supplies a single command line.
///   The call overwrites the entire buffer, including any unused space.
///   Each ASCII space separates two arguments. Leading, trailing and consecutive
///   spaces produce empty arguments. An empty command line yields no arguments.
///   Quotes, backslashes and tabs are ordinary characters. For example, `p "a b"`
///   yields `p`, `"a` and `b"`. If the host joins arguments with spaces, the
///   original argument boundaries cannot be recovered. To parse the command line
///   yourself, use `sys::arm_compat::sys_get_cmdline`.
/// - On MIPS, UHI supplies individual arguments. Empty arguments and spaces
///   within arguments are preserved.
///
/// # Errors
///
/// Returns an error if reading the arguments fails. Allow room in `buf` for
/// the terminating NUL of the command line or, on MIPS, of each argument.
/// Some hosts silently truncate the command line, even if the buffer is large
/// enough.
///
/// Returns [`io::ErrorKind::InvalidData`] if no terminating NUL is found or if
/// a MIPS argument contains a NUL before the end reported by UHI. Invalid
/// UTF-8 is reported by the iterator for each affected argument.
///
/// # Examples
///
/// ```no_run
/// let mut buf = [0; 64];
/// let mut args = semihosting::env::args(&mut buf)?;
/// let verbose = args.any(|arg| arg == Ok("-v"));
/// # let _ = verbose;
/// # Ok::<(), semihosting::io::Error>(())
/// ```
#[inline]
pub fn args(buf: &mut [u8]) -> io::Result<Args<'_>> {
    Ok(Args { remaining: sys::arg_data(sys::read_args(buf)?) })
}

impl<'a> Iterator for Args<'a> {
    type Item = Result<&'a str, str::Utf8Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.remaining.take()?;
        let arg = match rest.iter().position(|&b| b == sys::ARG_SEPARATOR) {
            Some(i) => {
                self.remaining = Some(&rest[i + 1..]);
                &rest[..i]
            }
            None => rest,
        };
        Some(str::from_utf8(arg))
    }
}

impl fmt::Debug for Args<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Args").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args() {
        fn check(buf: &[u8], expected: &[&str]) {
            let mut args = Args { remaining: sys::arg_data(buf) };
            for &arg in expected {
                assert_eq!(args.next(), Some(Ok(arg)));
            }
            assert_eq!(args.next(), None);
            assert_eq!(args.next(), None);
        }
        check(b"", &[]);
        if sys::ARG_SEPARATOR == b' ' {
            check(b"\0", &[]);
            check(b" ", &["", ""]);
            check(b"a  b  \0", &["a", "", "b", "", ""]);
            check(b"a  b  ", &["a", "", "b", "", ""]);
            check(br#"a 'b c' "d".txt e'f g\ h"#, &[
                "a",
                "'b",
                "c'",
                r#""d".txt"#,
                "e'f",
                "g\\",
                "h",
            ]);
        } else {
            check(b"\0", &[""]);
            check(b"a\0\0'b c'\0d\0\0", &["a", "", "'b c'", "d", ""]);
        }
    }

    #[test]
    fn utf8_error() {
        let buf = [0xFF, sys::ARG_SEPARATOR, 0xC3, 0xA9, b'\t', b'z', 0];
        let mut args = Args { remaining: sys::arg_data(&buf) };
        assert!(args.next().unwrap().is_err());
        assert_eq!(args.next(), Some(Ok("é\tz")));
        assert_eq!(args.next(), None);
    }
}
