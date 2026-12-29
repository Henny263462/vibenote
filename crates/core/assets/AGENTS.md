# Notes for AI agents

This folder is a VibeNote notebook. Every page is one Markdown file, folders are the structure. Read, change and create `.md` files directly, VibeNote shows changes at once.

## A page

```markdown
---
tags: [school]
created: 2026-12-29T10:00:00+01:00
paper: grid
---
# Heading

The main text is normal Markdown.

<div id="b1" style="left: 760px; top: 40px; width: 320px">

A text box beside the main text, also Markdown.

</div>
```

- The file name is the title. Do not repeat it as the first heading.
- `created`, `paper` (`plain`, `dots`, `grid`, `lines`) and `width` (of the main text, 720 by default) are optional.
- A box starts with a `<div>` with `left` and `top` at the start of a line and ends with `</div>` at the start of a line. Keep the blank lines inside. `id` may be missing in new boxes.
- The point 0, 0 is the top left corner of the main text. Lengths are pixels. The main text grows downwards, so put boxes to its right (`left` from 760).
- A box that only holds `![[picture.png]]`, `![[paper.pdf#page=2]]` or `![[report.docx]]` is a picture, a PDF page or a file.
- Most pages need no boxes. Write plain Markdown unless a position matters.

## Markdown

- Links: `[[Page]]`, `[[Folder/Page#Heading|label]]`, embed: `![[Page]]`
- Tasks: `- [ ]` and `- [x]`, tags: `#tag`, mark: `==text==`
- Formulas: `$x^2$` in a line, `$$` blocks for whole lines, both LaTeX
- Callouts: `> [!tip] Title`

## Other files

- Attachments are in `Attachments/` (or `Anhänge/`) beside the page.
- A box with `class="ink"` shows the drawing of the page, an SVG in the attachments. Every stroke is one `<polyline>`. You can move the drawing with `left` and `top`.
- `section.json`, `group.json` and `notebook.json` hold order, colour and icon. New pages appear without being listed.
- A folder with a `layout.json` is a page in the old format. Leave it as it is.
- Names starting with a dot belong to the app. Do not touch them.
