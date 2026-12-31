// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Access to the program's arguments.

use core::{fmt, str};

use crate::{io, sys::env as sys};

/// An iterator over the arguments of a process, reading into a buffer provided
/// by the caller, yielding a `Result<&str>` value for each argument.
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct Args<'a> {
    remaining: Option<&'a [u8]>,
}

/// Returns the arguments that this program was started with, reading them into
/// `buf`.
///
/// Unlike [`args`], the returned iterator borrows the argument bytes from `buf`
/// instead of returning the buffer by value. This can reduce stack usage,
/// especially for large buffers. Using static storage for `buf` keeps the
/// buffer itself off the stack.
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
