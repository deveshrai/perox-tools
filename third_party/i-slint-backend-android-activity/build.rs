// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0
//
// PeroxIDE's copy: upstream's build script compiles java/SlintAndroidJavaHelper.java with
// javac and d8, which aren't there when PeroxIDE builds an app on an Android device.
// The result never changes, so it ships prebuilt (java/classes.dex, made by upstream's
// script from the same source, Slint 1.19.0) and is only copied here.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(slint_nightly_test)");
    println!("cargo:rerun-if-changed=java/classes.dex");
    let out_dir: PathBuf = env::var_os("OUT_DIR").unwrap().into();
    if env::var("TARGET").unwrap().contains("android") {
        std::fs::copy("java/classes.dex", out_dir.join("classes.dex"))
            .expect("copying the prebuilt classes.dex");
    }
}
