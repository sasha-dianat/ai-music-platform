fn main() {
    println!("cargo:rerun-if-changed=../audio-engine/include/amp/audio_engine_v1.h");
    println!("cargo:rerun-if-changed=../audio-engine/src/audio_engine_v1.cpp");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .include("../audio-engine/include")
        .file("../audio-engine/src/audio_engine_v1.cpp")
        .warnings(true)
        .warnings_into_errors(true);

    if build.get_compiler().is_like_msvc() {
        build.flag_if_supported("/fp:strict");
    } else {
        build
            .flag_if_supported("-ffp-contract=off")
            .flag_if_supported("-fno-fast-math");
    }
    build.compile("amp_audio_engine_v1");
}
