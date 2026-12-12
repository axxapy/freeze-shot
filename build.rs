use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=src/hyprlang.cpp");
    let is_portable = env::var_os("CARGO_FEATURE_PORTABLE").is_some();
    let mut cpp = cc::Build::new();
    cpp.cpp(true).std("c++23").file("src/hyprlang.cpp");
    if is_portable {
        portable(&mut cpp);
    } else {
        let lib = pkg_config::Config::new()
            .atleast_version("0.5.0")
            .probe("hyprlang")
            .expect("install libhyprlang development files and pkg-config to build freeze-shot");
        cpp.includes(lib.include_paths);
    }
    cpp.compile("freeze_shot_config");
    if is_portable {
        // Resolve Rust and C++ exception handling before rustc's default -lgcc_s.
        println!("cargo:rustc-link-lib=static:-bundle=gcc_eh");
        println!("cargo:rustc-link-lib=static:-bundle=gcc");
    }
}

fn portable(cpp: &mut cc::Build) {
    println!("cargo:rerun-if-env-changed=FREEZE_SHOT_DEPS_DIR");
    let root = env::var_os("FREEZE_SHOT_DEPS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/portable-deps"));
    for project in ["hyprlang", "hyprutils"] {
        let dir = root.join(project);
        assert!(
            dir.join("include").is_dir(),
            "missing {}; run bash packaging/portable/prepare.sh first",
            dir.display()
        );
        println!("cargo:rerun-if-changed={}", dir.display());
        cpp.include(dir.join("include"));
    }
    // Compile the upstream sources unchanged. No drawing or Pixman code is needed.
    cpp.define("HYPRLANG_INTERNAL", None)
        .flag("-Wno-missing-field-initializers")
        .flag("-Wno-unused-parameter")
        .file(root.join("hyprlang/src/common.cpp"))
        .file(root.join("hyprlang/src/config.cpp"))
        .file(root.join("hyprutils/src/string/ConstVarList.cpp"))
        .file(root.join("hyprutils/src/string/String.cpp"))
        .cpp_link_stdlib("stdc++")
        .cpp_link_stdlib_static(true);

    // The selected CXX may be a different GCC version from the system cc.
    let result = cpp
        .get_compiler()
        .to_command()
        .arg("-print-file-name=libstdc++.a")
        .output()
        .expect("query C++ static library directory");
    let path = PathBuf::from(String::from_utf8(result.stdout).unwrap().trim());
    assert!(
        result.status.success() && path.is_file(),
        "install the static GNU C++ runtime for CXX"
    );
    println!(
        "cargo:rustc-link-search=native={}",
        path.parent().unwrap().display()
    );
}
