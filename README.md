<p align="center"><img src="docs/logo.svg" width="96" alt="VibeNote"></p>
<h1 align="center">VibeNote</h1>
<p align="center">A native Windows notebook for text and ink. Your notes stay ordinary files.</p>
<p align="center"><a href="https://henny263462.github.io/vibenote/">Website</a></p>

![A free page with text, formulas and a drawn parabola](docs/shots/page-dark.webp)

VibeNote joins the free pages and the pen of OneNote with the plain Markdown files and links of Obsidian.
It is written entirely in Rust and draws its interface with [GPUI](https://www.gpui.rs) on the graphics card. There is no browser inside.

The interface is in German for now.

## What it does

**Pages**
- Free pages: click anywhere and write, place pictures, PDFs and files, draw on top of everything
- Plain Markdown pages: any `.md` file, shown as one calm column
- Sections, nested folders, subpages, colours and symbols, drag and drop
- Tabs, back and forward, bookmarks, daily note, templates, trash, page history

**Writing**
- Live Markdown: marks appear only on the line you are editing
- Headings, lists, tasks, quotes, callouts, code with colours, tables, formulas in LaTeX
- `[[Links]]` with completion, `![[embeds]]`, `#tags`, aliases; renaming a page updates every link to it
- `/` opens a menu for everything you can insert

**Ink**
- Pens with pressure, marker, two kinds of eraser, lasso, shapes
- Hold the pen still at the end of a stroke and it becomes a clean line, circle, rectangle or triangle
- Move, scale, turn and recolour what you have drawn

**Finding things**
- Find and replace in a page (`Ctrl F`, `Ctrl H`)
- Search with `#tag`, `ordner:name`, `ist:offen`, `"exact words"` and `-without`
- Outline, backlinks, mentions without a link, tags, all open tasks
- A graph of all pages
- Every command in one palette (`Ctrl P`), every shortcut can be changed

## Your files

A notebook is a folder. Text is Markdown, everything else is readable JSON. An Obsidian vault opens as it is.
See [docs/FORMAT.md](docs/FORMAT.md).

## Build

You need Windows 10 or 11, [Rust](https://rustup.rs) and the C++ build tools of Visual Studio.

```
git clone https://github.com/Henny263462/vibenote
cd vibenote
cargo build --release
```

The program is then `target/release/vibenote.exe`. It needs no installation. You can pass a folder to open it as a notebook.

Tests of the file format, Markdown, search and ink run with `cargo test -p vibenote-core`.

## Planned

- [Plugins](docs/PLUGINS.md)
- [Sync with your own server](docs/SYNC.md)

Neither exists yet. The documents describe the plan.

## Code

| Folder | Content |
| --- | --- |
| `crates/core` | Files, pages, Markdown, text editing, search, ink. No window, fully tested |
| `crates/app` | The program |
| `tools` | Scripts that build the logo and the symbols |

The feature `drive` lets a script operate the app and take pictures. It is only for tests.

## License

[AGPL-3.0](LICENSE). Fonts and symbols have their own licenses in [licenses](licenses).
