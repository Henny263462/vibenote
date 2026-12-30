<p align="center"><img src="docs/logo.svg" width="96" alt="VibeNote"></p>
<h1 align="center">VibeNote</h1>
<p align="center">A native Windows notebook for text and ink. Your notes stay ordinary files.</p>
<p align="center"><a href="https://github.com/Henny263462/vibenote/releases/latest/download/VibeNote-Setup.exe">Download for Windows</a> · <a href="https://henny263462.github.io/vibenote/">Website</a></p>

![A free page with text, formulas and a drawn parabola](docs/shots/page-dark.webp)

VibeNote joins the free pages and the pen of OneNote with the plain Markdown files and links of Obsidian.
It is written entirely in Rust and draws its interface with [GPUI](https://www.gpui.rs) on the graphics card. There is no browser inside.

The interface speaks English and German. It follows Windows, or you choose under Settings.

## Download

For Windows 10 and 11, 64-bit:

- [VibeNote-Setup.exe](https://github.com/Henny263462/vibenote/releases/latest/download/VibeNote-Setup.exe) installs it for your account, without administrator rights. You get a start menu entry and can remove it in the Windows settings. Your notebooks stay when you do.
- [VibeNote.exe](https://github.com/Henny263462/vibenote/releases/latest/download/VibeNote.exe) is the portable version: one file that runs from anywhere.

Version 0.1.0 is older than this text. Most of what is described below is only in the [dev builds](https://github.com/Henny263462/vibenote/releases) until the next release.

The files are not signed, so Windows may warn you on the first start. Choose "More info" and then "Run anyway" if you trust them, or [build it yourself](#build).

### Updates

VibeNote updates itself, installed or portable. It looks for a new version at the start and every hour, loads it in the background, compares its SHA-256 with the one GitHub lists and uses it from the next start on. "Restart" at the top switches at once.
Under Settings, Updates you can turn this off or change the channel:

| Channel | What you get |
| --- | --- |
| Release | Finished versions |
| Dev | A new build after every push to `main`. It may have bugs. Also under [Releases](https://github.com/Henny263462/vibenote/releases) |

If you go back from Dev to Release, you keep your build until a newer release is out. Version 0.1.0 cannot update itself yet, so load the next one by hand.
The check asks GitHub for the list of versions and sends nothing about you or your notes. Spelling dictionaries also come from GitHub, but only when you choose one. A program you built yourself does not update.

## What it does

**Pages**
- Every page is one Markdown file you can also write, draw and place things on: click anywhere and type. Every text is a box you can move and resize. Add pictures, PDFs and files, draw on top of everything
- Sections, nested folders, subpages, colours and symbols, drag and drop
- Tabs, back and forward, bookmarks, templates, trash, page history
- Two pages side by side: press `F8`, or drag a tab to the left or right half. Read on one side, write on the other

**Writing**
- Live Markdown: marks appear only on the line you are editing
- Headings, lists, tasks, quotes, callouts, code with colours, tables
- Text colours, several marker colours, superscript, subscript, centred and right-aligned text
- Foldable sections, columns, a table of contents that keeps itself up to date, comments nobody sees when you present
- Type `1+2=` or `sqrt(2*pi+3)=` and a space, and the answer appears
- Formula editor with buttons for fractions, roots, integrals, Greek letters and more. You can also just type `sqrt`, `pi` or `/`. The page keeps plain LaTeX
- `[[Links]]` with completion, `![[embeds]]`, `#tags`, aliases; renaming a page updates every link to it
- `/` opens a menu for everything you can insert

**Spelling**
- Checks while you type, without the internet. Right-click a marked word for suggestions or to add it to your dictionary, or go from mistake to mistake with `F7`
- German and English on the same page: VibeNote finds the language of every paragraph. You can also set one for a page
- Uses the languages of Windows and loads 21 more dictionaries on request
- Marks repeated words, double spaces and small letters after a sentence, and turns straight quotes into the right ones for the language
- Leaves code, formulas and links alone. It does not check grammar

**Learning**
- Tasks can have a due date, a reminder, a priority and can repeat. All tasks of the notebook are in one list, sorted by date or by page. Windows shows the reminders, even if VibeNote is closed
- Write `question :: answer` anywhere and you have a flashcard. `:::` asks in both directions, a line with only `?` splits longer cards, and on pages tagged `#cards` highlighted words become gaps. It is the format of the Spaced Repetition plugin for Obsidian
- `F4` asks what is due, for the notebook, a section or a page. VibeNote plans the next time for each card with FSRS, the method newer versions of Anki use. Cards show formulas, pictures, tables and code

**Tables and charts**
- Right-click a table to turn it into an advanced one: formulas such as `=SUM(B2:B5)`, number formats, cell colours, sorting, totals. Click or drag cells to put them into a formula
- Cells copied from Excel arrive as a table
- Eight kinds of charts from any table: columns, bars, line, area, pie, donut, scatter and radar, with five palettes. Point at them for values, click the legend to hide a series
- Mermaid diagrams: flowcharts, mind maps, timelines, schedules, sequence and class diagrams. Start from a sample and change the text, the picture follows
- All of them stay readable text in the page

**Presenting**
- `F5` shows the page as slides in full screen, `Shift F5` starts where you are. Headings and `---` start a new slide, long parts scroll
- Laser pointer (`L`), black screen (`B`), and it works with keys, mouse, pen and touch
- `F11` is full screen while you write

**Printing and PDF**
- `Ctrl Shift P` shows how a page looks on paper and prints it or saves it as a PDF: A4, A5, A3 or Letter, with or without squares and lines, alone or with its subpages. A whole folder works too
- The PDF has real text, sharp drawings, charts and formulas, working links and an outline. Page breaks do not cut through lines, pictures or handwriting

**Files**
- Pictures, PDF, Word, PowerPoint, Excel and any other file: show the pages in the text and leaf through them, place all pages to write on them, or attach the file as a card
- Word and PowerPoint pages need Microsoft Office or LibreOffice on the computer. Without them you see the text of the file. Excel and CSV files show as a table without either

**Ink**
- Pens with pressure, marker, two kinds of eraser, lasso, shapes
- Right-click a pen to change it: any color, any width, pressure on or off, duplicate, delete. Drag the pens to sort them
- Record audio while you write. When it plays, the line or drawing from that moment lights up, and "Play from here" in the right-click menu goes the other way. Pause, speed and skipping work, other audio files get the same player
- Turn handwriting into text: circle it with the lasso and choose "Turn handwriting into text". Lists stay lists, drawings stay drawings. The search finds words in handwriting too, without changing anything. This uses the recognition of Windows and stays on the computer
- Hold the pen still at the end of a stroke and it becomes a clean line, circle, rectangle or triangle
- Ruler and set square with centimetres and degrees: drag to move, turn the mouse wheel or use two fingers to rotate. The pen follows the edge and shows the length
- Move, scale, turn and recolour what you have drawn

**Finding things**
- Find and replace in a page (`Ctrl F`, `Ctrl H`)
- Search in pages and in attached PDF, Word, PowerPoint and Excel files. It forgives typos and umlauts and jumps to the spot
- Filters such as `tag:`, `path:`, `title:`, `line:"two words"`, `has:image`, `is:open`, `changed:week`, `created:2026-12`, `"exact words"`, `-without`, `this OR that` and `/regex/`. The filter icon lists them
- A graph of all pages that stays readable with thousands of them
- Every command in one palette (`Ctrl P`), every shortcut can be changed

**Yours to arrange**
- Tabs for Start, Insert, Draw, Review and View with their tools below, and one more while you are in a table. Right-click the tools to choose what is shown, double-click a tab to fold them away
- Dark and light, ten accent colours, six background tones
- Every notebook can have its own font and text size
- Touch: move with one finger, zoom with two, hold for the menu

## Sync

Sync is optional. With an account your notebooks are the same on all your devices, and you can work in them with other people.

- Invite people by e-mail or with a link. They can edit or only read
- Write and draw in the same page at once. You see the cursors of the others and their strokes while they draw
- Keep working without a connection, the changes are merged later
- Everything is encrypted on your computer. The server cannot read your notes
- Use [sync.henny.dev](https://sync.henny.dev) or [run your own server](https://github.com/Henny263462/vibesync)

[docs/SYNC.md](docs/SYNC.md) explains how to start and what happens when two people change the same thing.

## Import

Open the command palette with `Ctrl P` and choose "Import from Obsidian or OneNote". The start screen has the same link.
Everything is copied into a new folder of the open notebook and becomes normal pages. The original is never changed.

**Obsidian:** choose the folder of your vault. Notes, folders, attachments and bookmarks come along, the text of a note becomes one text box. Canvases and Excalidraw drawings become pages with text boxes, pictures and ink you can edit.

**OneNote:** in OneNote for Windows choose File, Export, Notebook, OneNote Package. VibeNote reads that `.onepkg` file, single `.one` sections and whole notebook folders. If OneNote keeps backups on your computer, the dialog offers them as well.

| From OneNote | In VibeNote |
| --- | --- |
| Section groups, sections with colour, subpages | Folders and subpages |
| Text, headings, lists, tags, links between pages | Markdown, tags as `#tag` |
| Handwriting and drawings | Ink you can edit, without pen pressure |
| Pictures, printouts, attached files | The files themselves, at the same place |
| Tables and formulas | Markdown tables and LaTeX |

Font sizes, text colours and recordings linked to a line of text are not carried over. The dialog lists every element it could not read.

## Your files

A notebook is a folder with one Markdown file for each page. Text boxes are small blocks in that file, drawings are SVG. So other editors, version control and AI agents can work with it, and an Obsidian vault opens as it is.
See [docs/FORMAT.md](docs/FORMAT.md). Every notebook gets an `AGENTS.md` that explains the format to agents.

Pages from version 0.1 and from Blatt are folders. VibeNote turns them into Markdown files when it opens the notebook. The old folders stay in `.vibenote/replaced`.

## Build

You need Windows 10 or 11, [Rust](https://rustup.rs) and the C++ build tools of Visual Studio.

```
git clone https://github.com/Henny263462/vibenote
cd vibenote
cargo build --release
```

The program is then `target/release/vibenote.exe`. It needs no installation. You can pass a folder to open it as a notebook.

`cargo test --workspace` runs the tests.

To add a language, translate `crates/lang/words/de.json` into a new file beside it and list it in `crates/lang/src/lib.rs`. A test names every text that is missing.

### Publishing

GitHub builds, tests and publishes. Every push to `main` becomes a dev build such as `0.2.1-dev.14`, and the ten newest stay online.
For a release, open Actions, Build, "Run workflow" and enter the version, or run `gh workflow run build.yml -f version=0.2.0`. The version comes from there, not from `Cargo.toml`.

## Planned

[Plugins](docs/PLUGINS.md). They do not exist yet, the document describes the plan.

## Code

| Folder | Content |
| --- | --- |
| `crates/core` | Files, pages, Markdown, text editing, search, ink, calculating, formulas. No window, fully tested |
| `crates/dig` | Text and pages of PDF and Office files |
| `crates/lang` | The languages of the interface. One JSON file for each |
| `crates/spell` | Spelling: finds words and languages, asks Windows or a dictionary, own rules |
| `crates/import` | Import from Obsidian and OneNote. Reads OneNote files with [onenote_parser](https://github.com/msiemens/onenote.rs) |
| `crates/hand` | Reads handwriting with the recognition of Windows |
| `crates/tape` | Records and plays audio |
| `crates/bell` | Reminders through the notifications of Windows |
| `crates/update` | Finds, loads and installs new versions |
| `crates/app` | The program. Sync uses the library of [VibeSync](https://github.com/Henny263462/vibesync) |
| `tools` | Scripts for the logo, the symbols and the version number |

The feature `drive` lets a script operate the app and take pictures. It is only for tests.

## License

[AGPL-3.0](LICENSE). Fonts and symbols have their own licenses in [licenses](licenses).
