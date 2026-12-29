# File format

A notebook is a folder with Markdown files. You can read it, copy it, search it, put it under version control or let an agent work in it without VibeNote.

```
School/
  notebook.json
  Maths/
    section.json
    Curves.md               a page
    Derivatives.md
    Attachments/
      Curves.svg            the drawing on the page
      Picture.png
  Templates/
  .vibenote/                private: trash, history, replaced pages
```

## Rules

1. A page is one Markdown file in UTF-8. Drawings are SVG, order and colours are JSON.
2. The folder tells what exists, the JSON files only tell the order and the look. A page missing in `section.json` still appears.
3. What VibeNote does not know is kept when a file is written again: front matter, styles, attributes, JSON fields, SVG elements.
4. A page is only written when you change it. Then only the changed parts differ.
5. Files are written to a temporary name first and then swapped in, so a crash cannot leave half a file.
6. If another program changed a page while VibeNote had unsaved changes, both versions are kept. The other one is named `… (conflict).md`.
7. Names starting with a dot are ignored.

## Pages

```markdown
---
tags: [school]
created: 2026-12-29T10:00:00+01:00
paper: grid
---
The main text is normal Markdown.

<div id="b1" style="left: 760px; top: 40px; width: 320px">

A text box beside it.

</div>

<div id="b2" class="locked" style="left: 760px; top: 200px; width: 300px; height: 200px">

![[Attachments/Picture.png]]

</div>

<div id="ink" class="ink" style="left: 12px; top: 80px; width: 240px; height: 66px">

![[Attachments/Curves.svg]]

</div>
```

**Front matter.** VibeNote reads `created`, `paper` (`dots`, `grid`, `lines`) and `width` (of the main text, 720 when missing), and `tags` and `aliases` as in Obsidian. The rest is shown as it is.

**Main text.** Everything outside of boxes. A page without boxes is a plain Markdown file. Text that another program adds after the boxes joins the main text.

**Boxes.** A line that starts with `<div`, has `left` and `top` in its `style` and is closed by a `</div>` at the start of a line. Other `<div>` elements stay part of the text.

- The point 0, 0 is the top left corner of the main text, lengths are pixels at 100 %.
- The order in the file is the order on the page, later boxes lie on top.
- `id` names the box inside of the page. It is added when it is missing.
- `class="locked"` keeps a box in place.
- The content decides what a box is. A single `![[…]]` or `![](…)` is a picture, a page of a PDF or Office file (`#page=2`) or a file card. Everything else is text.

Other Markdown programs show the boxes below each other.

**Files in the text.** `![[Attachments/Report.docx]]` on its own line shows the pages of the file, `[[Attachments/Report.docx]]` shows it as an attachment. This works for PDF, Word, PowerPoint, Excel and CSV files, all others are attachments. `![[Picture.png|300]]` sets the width.

**Links to files** are relative to the folder of the page or to the notebook. If neither exists, the nearest file with that name is used.

## Drawings

The drawing of a page is an SVG in the attachments folder. Any browser shows it.

```xml
<svg xmlns="http://www.w3.org/2000/svg" data-format="vibenote/ink@1" viewBox="12 80 240 66" …>
<polyline id="01M…" class="pen" stroke="#d9501c" stroke-width="2.5" points="12.5,81 13.1,82.2" data-pressure="0.5 0.55"/>
<polyline id="01M…" class="marker" stroke="#ffd14a" stroke-width="18" stroke-opacity="0.4" points="…" data-shape="line"/>
</svg>
```

- Every stroke is one line in the file, so version control shows single strokes.
- The `viewBox` uses the coordinates of the page. If `left` and `top` of the box differ from it, the drawing moves.
- `currentColor` is dark on light paper and light on dark paper.
- `data-pressure` holds a value from 0 to 1 for each point, it is left out when all are 0.5.
- `data-shape` is `line`, `arrow`, `rect`, `ellipse` or `triangle`.

## notebook.json

```json
{ "format": "vibenote/notebook@1", "id": "01M…", "name": "School", "order": ["Maths", "Physics"], "pages": [] }
```

`order` lists folders, `pages` lists pages that lie directly in the notebook.

## section.json and group.json

```json
{
  "format": "vibenote/section@1",
  "id": "01M…",
  "color": "#2f7de1",
  "icon": "calc",
  "pages": [
    { "dir": "Curves.md", "level": 0 },
    { "dir": "Derivatives.md", "level": 1 }
  ]
}
```

`level` from 0 to 4 makes subpages. A folder that only holds other folders has a `group.json` with `order` instead.

## Markdown

CommonMark with tables, tasks, `~~strike~~`, `==marked==`, `$formula$`, `$$` blocks, `#tags`, `[[Page#Heading|label]]`, `![[embed]]` and callouts like `> [!tip] Title`. Aliases come from `aliases:` in the front matter.

## The old format

Before version 0.2 a free page was a folder with a `layout.json`, one Markdown file for each text box and an `.ink.json` for the drawing. VibeNote still opens and saves such pages. "Turn into a Markdown file" in the page menu converts one, "Turn all old pages into Markdown files" in the command palette converts all of them. The old folders are kept in `.vibenote/replaced`.

### layout.json

```json
{
  "format": "vibenote/page@1",
  "id": "01M…",
  "title": "Kurvendiskussion",
  "created": "2026-12-02T20:15:00Z",
  "modified": "2026-12-02T21:03:12Z",
  "background": "dots",
  "items": [
    { "id": "01M…", "kind": "text", "src": "hallo-welt.md", "x": 0, "y": 0, "w": 480, "z": 1 },
    { "id": "01M…", "kind": "pdf", "src": "assets/Skript.pdf", "x": 0, "y": 300, "w": 760, "h": 1075, "z": 2, "page": 1 }
  ]
}
```

- `kind` is `text`, `image`, `pdf`, `ink` or `file`
- `background` is `plain`, `dots`, `grid` or `lines`
- `page` counts from 1, `locked` keeps an item in place
- Lengths are pixels at 100 %. The point 0, 0 is below the title

### Ink

```json
{
  "format": "vibenote/ink@1",
  "strokes": [
    { "id": "01M…", "tool": "pen", "color": "auto", "width": 2.5, "points": [[12.5, 40, 0.5], [13.1, 41.2, 0.55]] }
  ]
}
```

A point is x, y and pressure from 0 to 1. `tool` is `pen` or `marker`. The colour `auto` is dark on light paper and light on dark paper. `shape` is set when the stroke is a `line`, `arrow`, `rect`, `ellipse` or `triangle`. Every stroke is one line in the file, so version control shows single strokes.

Notebooks made with Blatt use this structure with `blatt/…@1` as the format.
