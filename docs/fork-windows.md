# Checking a fix on Windows (fork only)

The sandbox runs on Linux. This is how Windows changes were checked by hand on 2026-12-23 (pull requests 22 to 25).

## Build on Linux

Run it with a clean copy of the source in `$SRC`, and empty folders in `$CARGO` and `$TARGET`:

```sh
docker run --rm --cpus=8 --memory=16g \
  -v "$SRC":/src -v "$CARGO":/c -v "$TARGET":/target -w /src \
  -e CARGO_HOME=/c -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS=8 \
  -e XWIN_ACCEPT_LICENSE=1 -e XWIN_CACHE_DIR=/c/xwin \
  messense/cargo-xwin:latest bash -c '
    rustup toolchain install stable --profile minimal -t x86_64-pc-windows-msvc
    cargo +stable xwin build --release --locked -p notepadex --target x86_64-pc-windows-msvc'
```

The files that the container makes in these folders can belong to root afterwards.

## Try it

- Use a Windows 11 machine with nothing extra installed. A missing C runtime shows only there.
- A virtual machine without a graphics driver has no OpenGL 2.0. Put Mesa's `opengl32.dll` and `libgallium_wgl.dll` beside `notepadex.exe`, and set `GALLIUM_DRIVER=llvmpipe`.
- Use `-settingsDir=<folder>` for a clean profile. The auto-updater is off by default in this fork. Leave it off: it installs upstream's release.
- Run the same steps in Notepad++ as a control, and look at its picture too. A plugin can fail there as well.

## Plugins

- Test with a real click in the Plugins menu. The hook `NOTEPADEX_PLUGIN_RUN` redraws without a stop, and dialogs stay hidden.
- Good test plugins: AnalysePlugin, CSV Lint, MarkdownPanel, NppFTP, DSpellCheck (Settings), DoxyIt (Comment File), Python Script.
- Known gap: the column colours of CSV Lint. They need `NPPM_CREATELEXER`, which `npp/host.rs` answers with 0.

## Never tried

A build with Visual Studio, the MSI installer of this fork, a real graphics card, and more than one screen resolution.
