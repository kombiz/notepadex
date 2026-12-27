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
- Use `-settingsDir=<folder>` for a clean profile. The updater is switched off in this fork: it would install upstream's release.
- Run the same steps in Notepad++ as a control, and look at its picture too. A plugin can fail there as well.

## Plugins

- Test with a real click in the Plugins menu. The hook `NOTEPADEX_PLUGIN_RUN` redraws without a stop, and dialogs stay hidden.
- Good test plugins: AnalysePlugin, CSV Lint, MarkdownPanel, NppFTP, DSpellCheck (Settings), DoxyIt (Comment File), Python Script.
- Known gap: the column colours of CSV Lint. They need `NPPM_CREATELEXER`, which `npp/host.rs` answers with 0.
- Over RDP, look where Windows sees the pointer (`GetCursorPos`) before you call a click lost.

## Result of 2026-12-27

Windows 11 Pro (10.0.26200) without a Visual C++ runtime, a virtual machine without a graphics driver (Mesa beside the program), Notepad++ 8.9.9.1 as the control, a new settings folder for each start, real clicks. The build is the zip of [run 52065648236](https://github.com/kombiz/notepadex/actions/runs/52065648236), made of the same files as `main` at `8fd86082`.

"As it comes" is the place that NotepadEX chooses: AnalysePlugin and Python Script run inside, the others in a process of their own. "Run Separately" was chosen for each of them in the second round. "Works" is about what was done, not about everything that the plugin can do.

| Plugin | Version | What was done | As it comes | Run Separately | What is missing |
| --- | --- | --- | --- | --- | --- |
| AnalysePlugin | 1.13.49.0 | Add a pattern, search | Works | Works in part | Separately, the list of results stays empty |
| CSV Lint | 0.4.9.1 | Detect the columns, validate | Works | Works | The columns are found only after a click on "Detect columns"; no column colours |
| MarkdownPanel | 0.9.3 | Show the panel, type | Works | Works | The panel was empty before #46 |
| NppFTP | 0.29.15 | Show the window, About | Works | Works | Not tried with a server |
| DSpellCheck | 1.5.0 | Start, Settings | Works | Works | NotepadEX crashed at every start before #46. No dictionary was installed |
| DoxyIt | 0.4.4 | Comment File | Works | Works | |
| Python Script | 2.1.0.0 | Read and change the text from the console | Works | Works in part | Separately, the console shows no text; the commands run |

The two that work in part draw with a Scintilla window of their own, which only NotepadEX itself can paint (`npp/own.rs`). That is why they run inside unless the user chooses otherwise.

## Never tried

A build with Visual Studio, the MSI installer of this fork, a real graphics card, and more than one screen resolution.
