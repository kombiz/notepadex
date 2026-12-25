# egui_commonmark 0.27.0, changed

This and the folder beside it are
[egui_commonmark](https://github.com/lampsitter/egui_commonmark) and its
backend, 0.27.0 from crates.io. The workspace's `Cargo.toml` uses them in place
of the published ones. What is different is marked `NotepadEX:`, and does
nothing until the host sets one of two text styles:

- `markdown-line`: its size is the height of a line, in sizes of the font. All
  runs of text then have the same height, and blocks and list items have empty
  room between them instead of an empty line or none.
- `markdown-bold`: its family is the bold face for strong text and headings.

When a newer version can do both, remove the folders and their lines in
`[patch.crates-io]`.
