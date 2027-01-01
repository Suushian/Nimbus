//! Build script: embeds the application icon into the Windows executable.
//!
//! The icon is optional — if the resource compiler is unavailable the build
//! continues and only loses the taskbar/explorer icon.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/nimbus.rc");
    println!("cargo:rerun-if-changed=assets/nimbus.ico");

    #[cfg(target_os = "windows")]
    {
        let result = embed_resource::compile(
            "assets/nimbus.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        );
        if !matches!(
            result,
            embed_resource::CompilationResult::Ok
                | embed_resource::CompilationResult::NotWindows
        ) {
            println!("cargo:warning=application icon could not be embedded");
        }
    }
}
