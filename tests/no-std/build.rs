// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::{env, fs, path::PathBuf, time::SystemTime};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(mips,arm_compat)");
    println!(r#"cargo:rustc-check-cfg=cfg(host_os,values("windows"))"#);

    let target_arch = &*env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH not set");

    if target_arch.starts_with("mips") {
        println!("cargo:rustc-cfg=mips");
    } else {
        println!("cargo:rustc-cfg=arm_compat");
    }

    let host = env::var("HOST").expect("HOST not set");
    if host.contains("-windows") {
        println!(r#"cargo:rustc-cfg=host_os="windows""#);
    }
    let out_dir: PathBuf = env::var_os("OUT_DIR").expect("OUT_DIR not set").into();
    let duration_since_unix_epoch =
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    fs::write(
        out_dir.join("expected"),
        format!(
            "\
            #[cfg(not(mips))]\n\
            const EXPECTED_DURATION_SINCE_UNIX_EPOCH: Duration = Duration::from_secs({duration_since_unix_epoch});\n\
            "
        ),
    )
    .unwrap();
}
