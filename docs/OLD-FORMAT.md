# The old format

Before version 0.2 a free page was a folder with a `layout.json`, one Markdown file for each text box and an `.ink.json` for the drawing. VibeNote turns such pages into Markdown files when it opens the notebook, with their place in the list, their links and their history. The old folders are kept in `.vibenote/replaced`.

A page stays as it is when a file in it cannot be read or has no place in a Markdown file, or when `format` is not one of the two below. VibeNote still opens and saves these pages. "Turn into a Markdown file" in the page menu converts one by hand.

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

Notebooks made with Blatt use this structure with `blatt/…@1` as the format.
