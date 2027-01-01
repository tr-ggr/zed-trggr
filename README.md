> [!IMPORTANT]
> Remove this line to confirm you've reviewed this PR before submitting.

# Zed (tr-ggr fork)

An unofficial fork of [Zed](https://github.com/zed-industries/zed), the high-performance code editor, with the AI features and sign-in removed and a few changes inspired by VS Code.

## What's different

- **No AI.** The agent panel, edit predictions, Copilot, language model providers, MCP servers and web search are gone, along with their settings and shortcuts. Old AI settings in your settings file are ignored.
- **No account.** Signing in is removed. The Collaboration Panel needs an account, so it is no longer available.
- **Terminal list.** When the terminal panel holds more than one terminal, they appear in a vertical list on its right edge. You can rename, reorder, split and kill terminals from there, and split terminals stay together as a group. See [Terminal](./docs/src/terminal.md#working-with-multiple-terminals).
- **One project per window.** The projects sidebar was part of the agent UI, so each window now holds a single project.
- **Shortcuts that work everywhere (Linux and Windows).**
  - `Ctrl+P` opens the file finder, including from panels and while completions are showing.
  - `Ctrl+Shift+F` searches the project, including from the terminal.
  - `Ctrl+F` finds text within the terminal. Full-screen programs such as `vim` and `less` still receive it.

## Installation

There are no prebuilt downloads, so you need to build the editor yourself. These steps are for Linux. Allow at least 50 GB of free disk space and plenty of time for the first build.

1. Get the code:

   ```sh
   git clone https://github.com/tr-ggr/zed-trggr.git
   cd zed-trggr
   ```

2. Install the build dependencies. This asks for `sudo`, and installs Rust if you don't have it:

   ```sh
   ./script/linux
   source ~/.cargo/env
   ```

3. Build and install:

   ```sh
   ./script/install-linux
   ```

Then open **Zed Devel** from your app menu, or run `~/.local/bin/zed`.

If the build is killed partway, you probably ran out of memory. Try fewer parallel jobs with `CARGO_BUILD_JOBS=4 ./script/install-linux`.

To try the editor without installing it, run `cargo run` instead of step 3.

> [!NOTE]
> If you also use the official Zed, both share the settings in `~/.config/zed`. If it is installed in `~/.local`, both also use `~/.local/bin/zed`, so that command opens whichever you installed last.

### Updating

The fork does not update itself. To update, run these in the repository folder:

```sh
git pull
./script/install-linux
```

### macOS and Windows

The changes in this fork have only been built on Linux. To try another platform, follow the build guide for [macOS](./docs/src/development/macos.md) or [Windows](./docs/src/development/windows.md), using this repository.

## Uninstallation

Close the editor, then run this in the repository folder:

```sh
ZED_CHANNEL=dev ./script/uninstall.sh
```

Keep `ZED_CHANNEL=dev`: without it, the script removes the official Zed instead.

This removes the app, its menu entry, its saved data and the `~/.local/bin/zed` command. If no other Zed is installed in `~/.local`, it also asks whether to keep your settings.

> [!WARNING]
> The script only looks for other copies of Zed in `~/.local`. If you installed the official Zed with a package manager, back up `~/.local/share/zed` first, because the script deletes that folder and both copies use it. If the official Zed was installed in `~/.local`, reinstall it afterwards to get the `zed` command back.

To free the disk space used by the build, run `cargo clean` or delete the repository folder.

## Developing

- [Building for Linux](./docs/src/development/linux.md)
- [Building for macOS](./docs/src/development/macos.md)
- [Building for Windows](./docs/src/development/windows.md)

## Licensing

Zed source code is licensed primarily under GPL-3.0-or-later, with Apache-2.0 components where marked.

License information for third party dependencies must be correctly provided for CI to pass.

We use [`cargo-about`](https://github.com/EmbarkStudios/cargo-about) to automatically comply with open source licenses. If CI is failing, check the following:

- Is it showing a `no license specified` error for a crate you've created? If so, add `publish = false` under `[package]` in your crate's Cargo.toml.
- Is the error `failed to satisfy license requirements` for a dependency? If so, first determine what license the project has and whether this system is sufficient to comply with this license's requirements. If you're unsure, ask a lawyer. Once you've verified that this system is acceptable add the license's SPDX identifier to the `accepted` array in `script/licenses/zed-licenses.toml`.
- Is `cargo-about` unable to find the license for a dependency? If so, add a clarification field at the end of `script/licenses/zed-licenses.toml`, as specified in the [cargo-about book](https://embarkstudios.github.io/cargo-about/cli/generate/config.html#crate-configuration).
