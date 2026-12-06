fn main() {
    println!("cargo:rerun-if-env-changed=ANDROID_NDK_HOME");
    // On Windows clang may resolve a directory junction to a non-ASCII NDK
    // location. Keep the explicitly configured SDK alias for lld's sysroot.
    if cfg!(windows) && std::env::var("TARGET").is_ok_and(|target| target.contains("android")) {
        if let Ok(ndk) = std::env::var("ANDROID_NDK_HOME") {
            println!(
                "cargo:rustc-link-arg=--sysroot={ndk}/toolchains/llvm/prebuilt/windows-x86_64/sysroot"
            );
            let clang = std::path::Path::new(&ndk)
                .join("toolchains/llvm/prebuilt/windows-x86_64/lib/clang");
            if let Ok(versions) = std::fs::read_dir(clang) {
                for version in versions.flatten() {
                    if version.path().is_dir() {
                        println!(
                            "cargo:rustc-link-arg=-resource-dir={}",
                            version.path().display()
                        );
                        let target = std::env::var("TARGET").unwrap();
                        let arch = if target.starts_with("armv7") {
                            "arm"
                        } else {
                            target.split('-').next().unwrap()
                        };
                        println!(
                            "cargo:rustc-link-search=native={}",
                            version.path().join("lib/linux").join(arch).display()
                        );
                    }
                }
            }
        }
    }
}
