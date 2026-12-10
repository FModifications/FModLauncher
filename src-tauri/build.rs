fn main() {
    println!("cargo:rerun-if-env-changed=FMOD_BACKEND_URL");
    println!("cargo:rerun-if-env-changed=FMOD_UPDATER_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=FMOD_UPDATER_FEED");
    println!("cargo:rerun-if-env-changed=FMOD_DISCORD_URL");
    println!("cargo:rerun-if-env-changed=FMOD_RELEASE_FLAG_CHECK");
    if let Some(check) = std::env::var_os("FMOD_RELEASE_FLAG_CHECK") {
        let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS").expect("Cargo compiler flags");
        let remaps = std::env::var("FMOD_RELEASE_REMAPS").expect("Release path mappings");
        let flags: Vec<_> = flags.split('\x1f').collect();
        let remaps: Vec<_> = remaps.split('\x1f').collect();
        if !remaps.iter().all(|remap| flags.contains(remap)) {
            let arch = std::env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo target architecture");
            let os = std::env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
            let abi = std::env::var("CARGO_CFG_TARGET_ENV").expect("Cargo target environment");
            let mut selected =
                format!("cfg(all(target_arch={arch:?},target_os={os:?},target_env={abi:?}))");
            // A matching target table replaces the global flags, so replay those only if Cargo selected them.
            let marker = "--cfg=fmod_release_build_flags";
            if flags.contains(&marker) {
                for flag in flags {
                    if flag != marker && !remaps.contains(&flag) {
                        selected.push('\x1f');
                        selected.push_str(flag);
                    }
                }
            }

            std::fs::write(check, selected)
                .expect("Record the target requiring release path mappings");
            panic!("Release compiler flags are missing path mappings.");
        }
    }

    tauri_build::build();
}
