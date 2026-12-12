// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(missing_docs)] // TODO

#[cfg(feature = "stdio")]
#[macro_export]
macro_rules! print {
    ($($tt:tt)*) => {
        $crate::__private::write!($crate::__private::Writer($crate::io::stdout()), $($tt)*)
    };
}
#[cfg(feature = "stdio")]
#[macro_export]
macro_rules! println {
    ($($tt:tt)*) => {
        $crate::__private::writeln!($crate::__private::Writer($crate::io::stdout()), $($tt)*)
    };
}

#[cfg(feature = "stdio")]
#[macro_export]
macro_rules! eprint {
    ($($tt:tt)*) => {
        $crate::__private::write!($crate::__private::Writer($crate::io::stderr()), $($tt)*)
    };
}
#[cfg(feature = "stdio")]
#[macro_export]
macro_rules! eprintln {
    ($($tt:tt)*) => {
        $crate::__private::writeln!($crate::__private::Writer($crate::io::stderr()), $($tt)*)
    };
}

#[cfg(feature = "stdio")]
#[macro_export]
macro_rules! dbg {
    () => {
        $crate::eprintln!("[{}:{}]", $crate::__private::file!(), $crate::__private::line!())
    };
    ($val:expr $(,)?) => {
        $crate::__private::dbg(
            $val,
            $crate::__private::file!(),
            $crate::__private::line!(),
            $crate::__private::stringify!($val),
        ).0
    };
    ($($val:expr),+ $(,)?) => {
        ($($crate::dbg!($val)),+,)
    };
}

#[cfg(feature = "stdio")]
#[doc(hidden)]
#[derive(Debug)]
#[allow(clippy::exhaustive_structs)] // Not public API.
pub struct Writer<W>(pub crate::io::Result<W>);

#[cfg(feature = "stdio")]
impl<W: crate::io::Write> Writer<W> {
    #[inline]
    pub fn write_fmt(self, args: core::fmt::Arguments<'_>) {
        if let Ok(mut writer) = self.0 {
            let _ = crate::io::Write::write_fmt(&mut writer, args);
        }
    }
}

#[cfg(feature = "stdio")]
#[doc(hidden)]
#[inline]
pub fn dbg<T: core::fmt::Debug>(value: T, file: &str, line: u32, expr: &str) -> (T,) {
    eprintln!("[{file}:{line}] {expr} = {value:#?}");
    // Return a tuple to allow coercion.
    (value,)
}
