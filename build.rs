fn main() {
    println!("cargo:rerun-if-changed=src/hyprlang.cpp");
    let lib = pkg_config::Config::new()
        .atleast_version("0.5.0")
        .probe("hyprlang")
        .expect("install libhyprlang development files and pkg-config to build freeze-shot");
    cc::Build::new()
        .cpp(true)
        .std("c++23")
        .includes(lib.include_paths)
        .file("src/hyprlang.cpp")
        .compile("freeze_shot_config");
}
