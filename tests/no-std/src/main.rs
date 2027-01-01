// SPDX-License-Identifier: Apache-2.0 OR MIT

#![no_main]
#![no_std]
#![warn(unsafe_op_in_unsafe_fn)]

#[cfg(arm_compat)]
use core::ptr;
use core::str;

#[cfg(not(mips))]
use semihosting::experimental::time::Instant;
#[cfg(arm_compat)]
use semihosting::sys::arm_compat::*;
#[cfg(hexagon)]
use semihosting::sys::hexagon::*;
#[cfg(mips)]
use semihosting::sys::mips::*;
#[cfg(not(mips))]
use semihosting::time::Duration;
use semihosting::{
    c, dbg,
    experimental::{env, random},
    fd::AsFd as _,
    fs,
    io::{self, IsTerminal as _, Read as _, Seek as _, Write as _},
    print, println,
    time::SystemTime,
};
#[cfg(feature = "panic-unwind")]
use semihosting::{experimental::panic, process};

include!(concat!(env!("OUT_DIR"), "/expected"));

semihosting_no_std_test_rt::entry!(run_main);
#[cfg(feature = "panic-unwind")]
fn run_main() -> process::ExitCode {
    unsafe { allocator::init_global_allocator() }
    match panic::catch_unwind(run) {
        Ok(()) => process::ExitCode::SUCCESS,
        Err(_) => process::ExitCode::from(101_u8),
    }
}
#[cfg(not(feature = "panic-unwind"))]
use run as run_main;

fn run() {
    const BUF_SIZE: usize = 256;
    #[cfg(hexagon)]
    if (&env::args::<BUF_SIZE>().unwrap()).nth(1) == Some(Ok("--exit-42")) {
        semihosting::process::exit(42);
    }

    #[cfg(feature = "panic-unwind")]
    {
        print!("test panic ... ");
        #[inline(never)]
        fn a() {
            panic!("a");
        }
        #[inline(never)]
        fn b() {
            a()
        }
        panic::catch_unwind(|| a()).unwrap_err();
        panic::catch_unwind(|| b()).unwrap_err();
        println!("ok");
    }

    // TODO(time): return result?
    #[cfg(not(mips))]
    let instant_now = Instant::now().unwrap();
    #[cfg(not(mips))]
    let system_time_now = SystemTime::now().unwrap();
    #[cfg(mips)]
    assert_eq!(SystemTime::now().unwrap_err().kind(), io::ErrorKind::Unsupported);
    #[cfg(not(mips))]
    {
        let d = system_time_now.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        assert!(d >= EXPECTED_DURATION_SINCE_UNIX_EPOCH, "{d:?}");
        assert_eq!(d.subsec_nanos(), 0);
    }
    {
        print!("test io ... ");
        // TODO(io)
        // assert_eq!(core::mem::size_of::<io::Error>(), core::mem::size_of::<u64>());
        // assert_eq!(core::mem::size_of::<io::Result<()>(), core::mem::size_of::<u64>());
        println!("ok");
    }
    {
        print!("test io::stdio ... ");
        let mut stdout1 = io::stdout().unwrap();
        let mut stdout2 = io::stdout().unwrap();
        let mut stderr1 = io::stderr().unwrap();
        let mut stderr2 = io::stderr().unwrap();
        if cfg!(any(mips, hexagon)) {
            assert_eq!(stdout1.as_fd().as_raw_fd(), 1);
            assert_eq!(stdout2.as_fd().as_raw_fd(), 1);
            assert_eq!(stderr1.as_fd().as_raw_fd(), 2);
            assert_eq!(stderr2.as_fd().as_raw_fd(), 2);
        } else {
            println!("stdout1: {}", stdout1.as_fd().as_raw_fd());
            println!("stdout2: {}", stdout2.as_fd().as_raw_fd());
            println!("stderr1: {}", stderr1.as_fd().as_raw_fd());
            println!("stderr2: {}", stderr2.as_fd().as_raw_fd());
            assert_ne!(stdout1.as_fd().as_raw_fd(), stdout2.as_fd().as_raw_fd());
            assert_ne!(stderr1.as_fd().as_raw_fd(), stderr2.as_fd().as_raw_fd());
        }
        #[cfg(mips)]
        {
            assert_eq!(
                mips_open(c!("/dev/stdout"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
                1
            );
            assert_eq!(
                mips_open(c!("/dev/stderr"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
                2
            );
            assert_eq!(
                mips_open(c!("/dev/stdout"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
                mips_open(c!("/dev/stdout"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
            );
            assert_eq!(
                mips_open(c!("/dev/stderr"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
                mips_open(c!("/dev/stderr"), O_WRONLY, 0o666).unwrap().as_fd().as_raw_fd(),
            );
        }
        if cfg!(hexagon) {
            assert_eq!(stdout1.is_terminal(), option_env!("SEMIHOSTING_TEST_STDOUT_TTY").is_some());
            assert_eq!(stderr1.is_terminal(), option_env!("SEMIHOSTING_TEST_STDERR_TTY").is_some());
        } else {
            let stdio_is_terminal = option_env!("CI").is_none() || cfg!(mips);
            assert_eq!(stdout1.is_terminal(), stdio_is_terminal);
            assert_eq!(stderr1.is_terminal(), stdio_is_terminal);
        }
        assert_eq!(stdout1.write(&[]).unwrap(), 0);
        assert_eq!(stderr1.write(&[]).unwrap(), 0);
        stdout1.write_all(b"hello\n").unwrap();
        stdout2.write_all(b"hello\n").unwrap();
        stderr1.write_all(b"world\n").unwrap();
        stderr2.write_all(b"world\n").unwrap();
        drop(stdout1);
        drop(stdout2);
        drop(stderr1);
        drop(stderr2);
        let f1 = io::stdout().unwrap().as_fd().as_raw_fd();
        assert_eq!(io::stdout().unwrap().as_fd().as_raw_fd(), f1);

        let mut stdin = io::stdin().unwrap();
        assert_eq!(stdin.read(&mut []).unwrap(), 0);
        if cfg!(any(mips, hexagon)) {
            assert_eq!(stdin.as_fd().as_raw_fd(), 0);
        }
        // We redirect stdin with <<<. Only MIPS always reports a terminal.
        // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/guestfd.c#L28-L37
        // https://github.com/qemu/qemu/blob/v11.2.0/semihosting/syscalls.c#L648-L659
        assert_eq!(stdin.is_terminal(), cfg!(mips));
        if cfg!(not(mips)) {
            // TODO(mips): Hang
            let mut buf = [0; 3];
            let n = stdin.read(&mut buf[..]).unwrap();
            assert_eq!(n, 3);
            let s = str::from_utf8(&buf[..n]).unwrap();
            assert_eq!(s, "std");
            let n = stdin.read(&mut buf[..]).unwrap();
            assert_eq!(n, 3);
            let s = str::from_utf8(&buf[..n]).unwrap();
            assert_eq!(s, "in\n");
        }
        dbg!(());
        let _: &dyn core::fmt::Display = dbg!(&1);
        let x = core::cell::RefCell::new(0);
        let _ = (println!("{}", x.borrow()), x.borrow_mut());
        println!("ok");
    }
    {
        print!("test fs ... ");
        let path_a = c!("a.txt");
        let path_b = c!("b.txt");
        // create/write/seek
        let mut file = fs::File::create(path_a).unwrap();
        assert_eq!(file.is_terminal(), false);
        assert_eq!(file.metadata().unwrap().len(), 0);
        #[cfg(any(arm_compat, hexagon))]
        {
            assert_eq!(file.seek(io::SeekFrom::Start(0)).unwrap(), 0);
            assert_eq!(file.seek(io::SeekFrom::End(0)).unwrap(), 0);
        }
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        file.write_all(b"abb").unwrap();
        assert_eq!(file.metadata().unwrap().len(), 3);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        assert_eq!(file.seek(io::SeekFrom::Start(2)).unwrap(), 2);
        file.write_all(b"c").unwrap();
        assert_eq!(file.metadata().unwrap().len(), 3);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        assert_eq!(file.seek(io::SeekFrom::Start(2)).unwrap(), 2);
        assert_eq!(file.metadata().unwrap().len(), 3);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        #[cfg(any(mips, hexagon))]
        {
            assert_eq!(file.seek(io::SeekFrom::Start(100)).unwrap(), 100);
            assert_eq!(file.seek(io::SeekFrom::End(1)).unwrap(), 4);
        }
        #[cfg(arm_compat)]
        {
            assert_eq!(file.seek(io::SeekFrom::Start(3)).unwrap(), 3);
            for pos in [io::SeekFrom::Start(4), io::SeekFrom::End(1)] {
                assert_eq!((&file).seek(pos).unwrap_err().kind(), io::ErrorKind::InvalidInput);
            }
        }
        assert_eq!(file.seek(io::SeekFrom::End(0)).unwrap(), 3);
        assert_eq!(file.seek(io::SeekFrom::End(-3)).unwrap(), 0);
        for pos in [
            #[cfg(hexagon)]
            io::SeekFrom::Start(isize::MAX as u64 + 1),
            io::SeekFrom::Start(u64::MAX - 1),
            io::SeekFrom::Start(u64::MAX),
            io::SeekFrom::End(i64::MAX),
            io::SeekFrom::End(i64::MIN),
        ] {
            assert_eq!((&file).seek(pos).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
        assert_eq!(file.metadata().unwrap().len(), 3);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        assert_eq!(file.seek(io::SeekFrom::Start(2)).unwrap(), 2);
        assert_eq!(file.metadata().unwrap().len(), 3);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        file.write_all(b"cde").unwrap();
        assert_eq!(file.metadata().unwrap().len(), 5);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        let mut buf = [0; 4];
        if cfg!(mips) {
            let errno = file.read(&mut buf[..]).unwrap_err().raw_os_error().unwrap();
            assert!(errno == 22 || errno == 9, "{}", errno);
        } else {
            // TODO(arm_compat,hexagon): if no read permission, Arm semihosting handles it like eof.
            assert_eq!(file.read(&mut buf[..]).unwrap(), 0);
        }
        assert_eq!(
            file.seek(io::SeekFrom::End(-200)).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            file.seek(io::SeekFrom::Start(usize::MAX as u64)).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        drop(file);

        // open/read/seek
        let mut buf = [0; 4];
        let mut file = fs::File::open(path_a).unwrap();
        file.write_all(b"a").unwrap_err(); // no write permission
        assert_eq!(file.metadata().unwrap().len(), 5);
        #[cfg(mips)]
        println!("mips_fstat: {:?}", mips_fstat(file.as_fd()).unwrap());
        let n = file.read(&mut buf[..]).unwrap();
        assert_eq!(n, 4);
        let s = str::from_utf8(&buf[..n]).unwrap();
        assert_eq!(s, "abcd");
        let n = file.read(&mut buf[..]).unwrap();
        assert_eq!(n, 1);
        assert_eq!(str::from_utf8(&buf[..n]).unwrap(), "e");
        assert_eq!(file.seek(io::SeekFrom::Start(3)).unwrap(), 3);
        let n = file.read(&mut buf[..]).unwrap();
        assert_eq!(n, 2);
        assert_eq!(str::from_utf8(&buf[..n]).unwrap(), "de");
        assert_eq!(file.seek(io::SeekFrom::Start(0)).unwrap(), 0);
        let n = file.read(&mut buf[..]).unwrap();
        assert_eq!(n, 4);
        let s = str::from_utf8(&buf[..n]).unwrap();
        assert_eq!(s, "abcd");
        assert_eq!(file.read_exact(&mut buf[..]).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(buf[0], b'e');
        assert_eq!(&buf[1..], b"bcd");
        assert_eq!(file.seek(io::SeekFrom::Start(0)).unwrap(), 0);
        file.read_exact(&mut buf[..]).unwrap();
        let s = str::from_utf8(&buf).unwrap();
        assert_eq!(s, "abcd");
        drop(file);

        // rename
        if cfg!(mips) {
            assert_eq!(fs::rename(path_a, path_b).unwrap_err().kind(), io::ErrorKind::Unsupported);
        } else {
            fs::rename(path_a, path_b).unwrap();
            assert_eq!(fs::File::open(path_a).unwrap_err().kind(), io::ErrorKind::NotFound);
            let mut file = fs::File::open(path_b).unwrap();
            let mut buf = [0; 8];
            let n = file.read(&mut buf[..]).unwrap();
            assert_eq!(n, 5);
            assert_eq!(str::from_utf8(&buf[..n]).unwrap(), "abcde");
            drop(file);
            fs::rename(path_b, path_a).unwrap();
            fs::File::open(path_a).unwrap();
            assert_eq!(fs::File::open(path_b).unwrap_err().kind(), io::ErrorKind::NotFound);
        }

        fs::remove_file(path_a).unwrap();
        assert_eq!(fs::File::open(path_a).unwrap_err().kind(), io::ErrorKind::NotFound);
        println!("ok");
    }
    {
        println!("test random ... ");
        // Windows has no /dev/urandom
        let fail_expected = cfg!(host_os = "windows");
        let mut buf = [0; 64];
        if let Err(e) = random::fill_bytes(&mut buf) {
            assert!(fail_expected);
            if cfg!(host_os = "windows") {
                assert_eq!(e.kind(), io::ErrorKind::NotFound);
            }
        } else {
            assert!(!fail_expected);
            assert_ne!(buf, [0; 64]);
            print!("\nrandom: ");
            for b in buf {
                print!("{b:x}");
            }
            println!();
            let mut buf = [0];
            for x in 0..=u8::MAX {
                loop {
                    random::fill_bytes(&mut buf).unwrap();
                    if buf[0] == x {
                        break;
                    }
                }
            }
        }
        println!("ok");
    }
    {
        println!("test env::args ... ");
        #[cfg(any(arm_compat, hexagon))]
        {
            use core::mem::MaybeUninit;

            let mut buf = [MaybeUninit::new(u8::MAX); BUF_SIZE];
            #[cfg(hexagon)]
            for size in [0, 1] {
                let err = sys_get_cmdline(&mut buf[..size]).unwrap_err();
                assert_eq!(err.kind(), io::ErrorKind::ArgumentListTooLong);
            }
            let cmd = sys_get_cmdline(&mut buf).unwrap();
            let cmd_len = cmd.len();
            println!("sys_get_cmdline.size: '{cmd_len}'");
            assert!(!cmd.is_empty());
            assert!(cmd_len <= BUF_SIZE);
            println!("sys_get_cmdline: '{}'", str::from_utf8(cmd).unwrap());
            let terminator_is_included = cmd.last() == Some(&0);
            if !terminator_is_included {
                assert!(cmd_len < BUF_SIZE);
                assert_eq!(unsafe { buf[cmd_len].assume_init() }, 0);
            }

            // let now = Instant::now();
            // for _ in 0..100000 {
            //     let mut buf = [0; BUF_SIZE];
            //     let mut cmdline_block = CommandLine { ptr: buf.as_mut_ptr(), size: BUF_SIZE };
            //     unsafe { sys_get_cmdline(&mut cmdline_block).unwrap() }
            //     assert!(cmdline_block.size < BUF_SIZE);
            //     assert_eq!(buf[cmdline_block.size], 0);
            //     core::hint::black_box(&mut buf);
            // }
            // println!("sys_get_cmdline time: {:?}", now.elapsed());
            //
            // let now = Instant::now();
            // for _ in 0..100000 {
            //     let mut buf = [MaybeUninit::uninit(); BUF_SIZE];
            //     let size = sys_get_cmdline(&mut buf).unwrap();
            //     assert!(size < BUF_SIZE);
            //     assert_eq!(unsafe { buf[size].assume_init() }, 0);
            //     core::hint::black_box(&mut buf);
            // }
            // println!("sys_get_cmdline time: {:?}", now.elapsed());
        }
        #[allow(single_use_lifetimes)]
        fn check_args<'a>(mut args: impl Iterator<Item = Result<&'a str, str::Utf8Error>>) {
            let program = args.next().unwrap().unwrap();
            #[cfg(mips)]
            if mips_argc() == 1 {
                assert_eq!(program, "one, 'argument'");
                assert_eq!(args.next(), None);
                return;
            }
            assert!(program.ends_with(EXPECTED_BIN_PATH));
            assert_eq!(args.next().unwrap().unwrap(), "a");
            assert_eq!(args.next().unwrap().unwrap(), "");
            assert_eq!(args.next().unwrap().unwrap(), "c d");
            assert_eq!(args.next(), None);
        }
        check_args(&env::args::<BUF_SIZE>().unwrap());
        let mut buf = [core::mem::MaybeUninit::uninit(); BUF_SIZE];
        check_args(env::args_in(&mut buf).unwrap());
        println!("ok");
    }
    #[cfg(any(arm_compat, hexagon))]
    {
        #[cfg(arm_compat)]
        println!("test sys::arm_compat ... ");
        #[cfg(hexagon)]
        println!("test sys::hexagon ... ");
        println!("sys_clock: {}", sys_clock().unwrap());
        #[cfg(arm_compat)]
        {
            println!("sys_elapsed: {}", sys_elapsed().unwrap());
            let HeapInfo { heap_base, heap_limit, stack_base, stack_limit, .. } = sys_heapinfo();
            assert_ne!(heap_base, ptr::null_mut());
            assert_ne!(heap_limit, ptr::null_mut());
            assert_ne!(stack_base, ptr::null_mut());
            #[cfg(feature = "qemu-user")]
            assert_eq!(stack_limit, ptr::null_mut());
            #[cfg(feature = "qemu-system")]
            assert_eq!(stack_limit, heap_base);
        }
        // QEMU 11.2 returns ENOSYS for Hexagon SYS_HEAPINFO.
        // https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L731-L737
        #[cfg(hexagon)]
        assert_eq!(sys_heapinfo().unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert_eq!(sys_iserror(isize::MAX), false);
        assert_eq!(sys_iserror(1), false);
        assert_eq!(sys_iserror(0), false);
        assert_eq!(sys_iserror(-1), true);
        assert_eq!(sys_iserror(-4095), true);
        assert_eq!(sys_iserror(-4096), true);
        assert_eq!(sys_iserror(isize::MIN), true);
        // println!("{}", sys_readc() as char); // TODO(arm_compat,hexagon): only works on qemu-user https://gitlab.com/qemu-project/qemu/-/issues/1963
        print!("sys_system: ");
        #[cfg(arm_compat)]
        assert_eq!(sys_system(c!("pwd")), 0);
        #[cfg(hexagon)]
        assert_eq!(sys_system(c!("pwd")).unwrap(), 0);
        #[cfg(arm_compat)]
        println!("sys_tickfreq: {}", sys_tickfreq().unwrap());
        #[cfg(arm_compat)]
        println!("sys_time: {}", sys_time());
        #[cfg(hexagon)]
        println!("sys_time: {}", sys_time().unwrap());
        print!("sys_writec: ");
        sys_writec(b'a');
        sys_writec(b'\n');
        #[cfg(hexagon)]
        {
            print!("sys_writecreg: ");
            sys_writecreg(b'1');
            sys_writecreg(b'\n');
        }
        print!("sys_write0: ");
        sys_write0(c!("bc\n"));
        // TODO(hexagon): READ_CYCLES/PROF_ON/PROF_OFF/READ_TCYCLES/READ_ICOUNT/PROF_STATSRESET/DUMP_PMU_STATS/READ_PCYCLES/COREDUMP/FTELL/FSTAT/STAT/GETCWD/ACCESS/OPENDIR/CLOSEDIR/READDIR/EXEC/FTRUNC
        println!("ok");
    }
    #[cfg(mips)]
    {
        println!("test sys::mips ... ");
        print!("mips_plog: ");
        assert_eq!(mips_plog(c!("100%\n")).unwrap(), 5);
        assert_eq!(mips_plog(c!("arg=%d\n")).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        // TODO(mips): mips_assert
        println!("ok");
    }

    #[cfg(not(mips))]
    {
        println!("instant_elapsed: {:?}", instant_now.elapsed().unwrap());
        println!(
            "system_time_elapsed: {:?}",
            SystemTime::now().unwrap().duration_since(system_time_now)
        );
    }
}

#[cfg(feature = "panic-unwind")]
mod allocator {
    use core::{cell::UnsafeCell, mem::MaybeUninit};
    // linked_list_allocator's LockedHeap uses spinning_top, but it doesn't compatible
    // with targets without atomic CAS. Implement our own LockedHeap by using spin,
    // which supports portable-atomic.
    #[global_allocator]
    static ALLOCATOR: LockedHeap =
        LockedHeap(spin::Mutex::new(linked_list_allocator::Heap::empty()));
    #[inline(always)]
    pub unsafe fn init_global_allocator() {
        const HEAP_SIZE: usize = 1024;
        static HEAP_MEM: SyncUnsafeCell<[MaybeUninit<u8>; HEAP_SIZE]> =
            SyncUnsafeCell::new([MaybeUninit::uninit(); HEAP_SIZE]);
        unsafe { ALLOCATOR.0.lock().init(HEAP_MEM.get().cast::<u8>(), HEAP_SIZE) }
    }
    struct LockedHeap(spin::Mutex<linked_list_allocator::Heap>);
    unsafe impl core::alloc::GlobalAlloc for LockedHeap {
        unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
            self.0
                .lock()
                .allocate_first_fit(layout)
                .ok()
                .map_or(core::ptr::null_mut(), |allocation| allocation.as_ptr())
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: core::alloc::Layout) {
            unsafe { self.0.lock().deallocate(core::ptr::NonNull::new_unchecked(ptr), layout) }
        }
    }
    // See https://github.com/rust-lang/rust/issues/53639
    #[repr(transparent)]
    struct SyncUnsafeCell<T: ?Sized> {
        value: UnsafeCell<T>,
    }
    unsafe impl<T: ?Sized> Sync for SyncUnsafeCell<T> {}
    impl<T> SyncUnsafeCell<T> {
        #[inline]
        const fn new(value: T) -> Self {
            Self { value: UnsafeCell::new(value) }
        }
        #[inline]
        const fn get(&self) -> *mut T {
            self.value.get()
        }
    }
}
