# FMod Launcher

## Download and run

Download an installer from [Releases](https://github.com/FModifications/FModLauncher/releases):

- **Windows x64:** run the `.msi` or `.exe` installer.
- **macOS:** work in progress.

On Windows, select an installation folder in Download, then download the build or select your existing installation.
Launching the game requires Windows x64.

## Build from source

Install Git, Node.js 24, Rust through [rustup](https://rustup.rs/), and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).
Windows requires Visual Studio C++ Build Tools and WebView2; macOS requires Xcode Command Line Tools.
The repository selects its Rust version through `rust-toolchain.toml`.

```sh
git clone https://github.com/fmod-base/FModLauncher.git
cd FModLauncher
npm ci
```

Release builds, source builds, and development mode use the official FMod backend at [api.fmod.online](https://api.fmod.online).
No backend setup or configuration is needed.

Run `npm run dev` to start the launcher in development mode.
On Windows, first launch the game from the official launcher installed in its default Program Files folder to register Easy Anti-Cheat for source builds.
Run `npm run build` on Windows for Windows installers, or on macOS for macOS bundles.
Build output is in `src-tauri/target/release/bundle/`.

Before submitting changes, run `npm run lint`, `npm run typecheck`, and `npm test`.
Check Rust formatting with `cargo fmt --manifest-path src-tauri/Cargo.toml --check`.
Check Rust lint with `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`.
