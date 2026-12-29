# File format

A notebook is a folder. You can read it, copy it, search it and put it under version control without VibeNote.

```
Schule/
  notebook.json
  Mathe/
    section.json
    Kurvendiskussion/        a free page
      layout.json
      hallo-welt.md
      zeichnung.ink.json
      assets/Bild.png
    Ableitungen.md           a Markdown page
    Anhänge/                 pictures of Markdown pages
  Vorlagen/                  templates
  Tagebuch/2026-12-29.md     daily notes
  .vibenote/                 private: trash, history, removed attachments
```

## Rules

1. Text is Markdown in UTF-8. All other files are JSON.
2. The folder tells what exists, the JSON files only tell the order and the look. A page missing in `section.json` still appears. A file missing in `layout.json` is placed below the others.
3. Unknown fields are kept when a file is written again.
4. Files are written to a temporary name first and then swapped in, so a crash cannot leave half a file.
5. If another program changed a text while VibeNote had unsaved changes, both versions are kept. The other one is named `… (Konflikt).md`.
6. Names starting with a dot are ignored.

## notebook.json

```json
{ "format": "vibenote/notebook@1", "id": "01M…", "name": "Schule", "order": ["Mathe", "Physik"], "pages": [] }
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
    { "dir": "Kurvendiskussion", "level": 0 },
    { "dir": "Ableitungen.md", "level": 1 }
  ]
}
```

`level` from 0 to 4 makes subpages. A folder that only holds other folders has a `group.json` with `order` instead.

## layout.json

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

## Ink

```json
{
  "format": "vibenote/ink@1",
  "strokes": [
    { "id": "01M…", "tool": "pen", "color": "auto", "width": 2.5, "points": [[12.5, 40, 0.5], [13.1, 41.2, 0.55]] }
  ]
}
```

A point is x, y and pressure from 0 to 1. `tool` is `pen` or `marker`. The colour `auto` is dark on light paper and light on dark paper. `shape` is set when the stroke is a `line`, `arrow`, `rect`, `ellipse` or `triangle`. Every stroke is one line in the file, so version control shows single strokes.

## Markdown

CommonMark with tables, tasks, `~~strike~~`, `==marked==`, `$formula$`, `$$` blocks, `#tags`, `[[Page#Heading|label]]`, `![[embed]]` and callouts like `> [!tip] Title`. Aliases come from `aliases:` in the front matter.

## Blatt

Notebooks made with Blatt use the same structure with `blatt/…@1` as the format. They open directly and keep that value.
