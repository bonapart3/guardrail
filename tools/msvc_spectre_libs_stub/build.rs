fn main() {
    // Stub: do nothing, avoid failing when Spectre-mitigated MSVC libs are absent.
    println!("cargo:warning=Using stub msvc_spectre_libs (no Spectre mitigations linked)");
}
