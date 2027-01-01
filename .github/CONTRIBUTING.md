# Contributing

Cool that you're here. I build Lumeton on my own and in my spare time, so every bit of help counts. You don't have to be a
programmer for that. What helps me most is what I can't do myself.

## What helps most

1. **Try it on real gear.** Your lamps, your DMX interface, your MIDI controller. Then
   [open an issue](../../../issues) and tell me what you used and how it went. "Just works" is useful too, because then I know.
2. **Report what's broken.** `Help › Report a Problem` in Lumeton fills in most of it for you. What I need from you is what you
   were doing when it happened.
3. **Tell me about wrong lamps.** A color is missing, a channel does something else than Lumeton thinks? Open an issue with the
   name of the lamp, the DMX mode and a link to the manual.
4. **Share your effects.** Right-click an effect in the library, `Export to File…`, zip the file and attach it to an issue.
   Tell me if I may ship it with Lumeton.

## If you want to code

Please ask first: open an issue and tell me what you'd like to change. If it fits, I'll invite you, and then you can open a
pull request against `dev`. Without an invitation GitHub won't let you. I build Lumeton alone and in my spare time, and I
can't read through a pile of pull requests nobody talked to me about.

I build Lumeton for 96% of musicians, and I say no to a lot of things to keep it simple. It would be a shame if you spent
your weekend on something I then don't merge.

### Finding your way

The map of the code is in the code. `src/engine/src/lib.rs` shows the layers of the engine and the way of one edit and one
frame, and the root of each module says what it holds; `src/host/src/main.rs` shows the threads of the process and
what passes between them. `cargo doc --document-private-items --open` in `src` shows all of
it in the browser.

### Built-in lamps

The fixture types in `assets/library/fixtureTypes` are generated from the
[Open Fixture Library](https://open-fixture-library.org) (OFL) and the fixture files of [QLC+](https://www.qlcplus.org).
Please never edit one there by hand, the next run would overwrite it.

- **One lamp is wrong:** put the corrected type under the same path into `tools/fixture-types/cleaned`, mark its mode
  as `cleaned` in `tools/fixture-types/verdicts.json` and run `tools/fixture-types.sh --assemble`. Please report the mistake
  to the project the fixture comes from, too.
- **Many lamps are wrong in the same way:** fix the reader in `src/engine/src/ofl_import` or `src/engine/src/qlc_import`.
  `tools/fixture-types.sh` makes all types again and lists what changed; with `--newest` it takes the newest state of both
  projects. `tools/fixture-types.json` names the states in use. Types in `cleaned` stay as they are.

### Building

Everything that builds Lumeton is in `src`, so run all commands from there.

Lumeton builds on Linux natively or in a container. Both give the same result; pick one. On Windows `./build.sh --windows`
runs in Git Bash, with rustup, the C++ build tools of Visual Studio, CMake, LLVM and Node.js. The Mac packages only build
on a Mac, with rustup, the command line tools of Xcode, CMake and Node.js.

You need [rustup](https://rustup.rs) for Rust (`src/rust-toolchain.toml` picks the version) and Node.js for the UI
(`src/ui/.nvmrc` names the version GitHub builds with).

#### Natively

Install the development files once:

```sh
sudo apt install build-essential cmake libclang-dev pkg-config libasound2-dev libdbus-1-dev   # Debian, Ubuntu
sudo dnf install gcc-c++ cmake clang pkg-config alsa-lib-devel dbus-devel                     # Fedora
sudo pacman -S base-devel cmake clang pkgconf alsa-lib dbus                                   # Arch
```

For the Windows exe also install mingw-w64 (`g++-mingw-w64-x86-64`, `mingw64-gcc-c++`, `mingw-w64-gcc`).

```sh
cd src
./build.sh --linux        # Linux AppImage and src/build/desktop/linux-unpacked
./build.sh --windows      # Windows ZIP; on Windows also the installer
./build.sh                # both
./build.sh --flatpak      # Linux Flatpak; needs flatpak-builder and the remote flathub
./build.sh --mac          # two .dmg files, for Apple chips and for Intel; only on a Mac
cargo test --workspace
./run.sh                  # start the Linux build
```

#### In a container

For systems where you do not want to install packages (Fedora Silverblue, Bluefin, ...). Needs
[distrobox](https://distrobox.it) and podman or docker. `./box.sh` runs any command in the build box and creates the box
on first use from `tools/build-box/Containerfile` (a few minutes), and again whenever that file changes.

```sh
cd src
./box.sh ./build.sh --linux
./box.sh ./build.sh --windows
./box.sh cargo test --workspace
./box.sh                  # a shell in the box, e.g. for your editor
./run.sh                  # the app always starts natively
```

The box builds into `src/target/box`, so native and container builds never rebuild each other's work. Outside the box
your editor's rust-analyzer does not find the development files; start the editor inside the box (`./box.sh`, then
`code .`) instead.

### Checks

Before you open a pull request, run what [the CI](workflows/ci.yml) runs:

```sh
cd src
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd ui && npm ci && npm run format && npm run lint && npm run knip && npm run build && npm run build-storybook
```
