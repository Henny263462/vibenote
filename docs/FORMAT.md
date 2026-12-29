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

**Front matter.** VibeNote reads `created`, `paper` (`dots`, `grid`, `lines`) `left`, `top`, `width` and `locked` (place of the main text, see below), and `tags` and `aliases` as in Obsidian. `lang` is the language of the spelling check, such as `de-DE`, or `none` to turn it off. The rest is shown as it is.

**Main text.** Everything outside of boxes. It is a text box like any other: people move, resize and delete it. A page with only one text stays a plain Markdown file. `left` and `top` are 0 when missing. Without `width` a box is as wide as its text, up to 720 pixels for the main text and 480 for other boxes. Text that another program adds after the boxes joins the main text.

**Boxes.** A line that starts with `<div`, has `left` and `top` in its `style` and is closed by a `</div>` at the start of a line. Other `<div>` elements stay part of the text.

- The point 0, 0 is the top left corner below the title, lengths are pixels at 100 %.
- The order in the file is the order on the page, later boxes lie on top.
- `id` names the box inside of the page. It is added when it is missing.
- `class="locked"` keeps a box in place.
- The content decides what a box is. A single `![[…]]` or `![](…)` is a picture, a page of a PDF or Office file (`#page=2`) or a file card. Everything else is text.

Other Markdown programs show the boxes below each other.

**Recordings.** `![[Attachments/Recording.m4a]]` on its own line is a player. What was written during the recording is in a file beside it, `Recording.marks.json`. It lists the second and the line or the ids of the strokes, so playing can show the place. Without this file the recording still plays.

```json
{ "format": "vibenote/marks@1", "marks": [{ "at": 12.4, "text": "Cells are small" }, { "at": 31, "strokes": ["01M…"] }] }
```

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

`font` (such as `"Georgia"`) and `size` (1 is normal) are optional and set how the pages look.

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

### More formatting

Everything Markdown has no sign for is HTML or a notation other programs already use. VibeNote hides the tags while you write.

| Look | In the file |
| --- | --- |
| Underlined | `<u>text</u>` |
| Text colour | `<span style="color: #e03131">text</span>` |
| Marker in another colour | `<mark style="background: #b2f2bb">text</mark>`, `==text==` is yellow |
| Superscript, subscript | `x<sup>2</sup>`, `H<sub>2</sub>O` |
| Comment | `%%text%%`, or `%%` lines around several lines. Hidden when presenting and in exports |
| Table of contents | `[TOC]` on its own line |
| Foldable callout | `> [!tip]- Title` is closed, `> [!tip]+ Title` is open |
| Foldable section | `> [!section]+ Title`, a callout without a box |

Colours that would be hard to read on the current background are shown lighter or darker, the file keeps the original.

Alignment and columns are `<div>` elements with blank lines inside, so other programs still read the Markdown in them. `align` is `left`, `center` or `right`, `flex` is the share of the width.

```markdown
<div align="center">

A line in the middle

</div>

<div class="columns" style="display: flex; gap: 24px">

<div style="flex: 1">

Left

</div>

<div style="flex: 2">

Right, twice as wide

</div>

</div>
```

A `<div>` VibeNote does not know stays visible as text.

### Tables that calculate

A Markdown table becomes an advanced table when the line directly below it is a `sheet` comment. Other programs show the plain table and hide the comment.

```markdown
| Month | Income | Costs | Profit |
| --- | ---: | ---: | ---: |
| January | 1250 | 830 | =B2-C2 |
| Total | =SUM(B2:B2) | =SUM(C2:C2) | =SUM(D2:D2) |
<!-- sheet {"name":"Sales","styles":{"B":{"format":"#,##0.00 €","width":120},"A3":{"fill":"yellow"}}} -->
```

- Columns are A, B, C, the header is row 1. A cell starting with `=` is a formula. The file holds the formula, the result is worked out when the page is shown.
- `name` lets charts refer to the table.
- `styles` holds columns (`"B"`) and cells (`"B2"`). A cell overrides its column. `format` is a number format as in Excel, `fill` is `yellow`, `orange`, `red`, `pink`, `violet`, `blue`, `green`, `gray` or a colour like `#ffd14a`, `width` is in pixels.
- `--` and `|` inside the JSON are written as `-\u002d` and `\u007c`, so neither the comment nor the table breaks.

### Charts

````markdown
```chart
type: columns
title: Income and costs
table: Sales
x: Month
y: Income, Costs
style: stacked, labels
palette: ocean
height: 300
```
````

| Line | Meaning | When missing |
| --- | --- | --- |
| `type` | `columns`, `bars`, `line`, `area`, `pie`, `donut`, `scatter`, `radar` | `columns` |
| `table` | Name of an advanced table on the page | The nearest table above |
| `x`, `y` | Headers of the columns, `y` may list several | First column, all columns with numbers |
| `style` | `stacked`, `smooth`, `labels`, `points`, `sharp`, `no legend`, `no grid` | none |
| `palette` | `ocean`, `sunset`, `forest`, `berry` | Standard colours |
| `data` | Last line, followed by CSV instead of a table | |

Lines VibeNote does not know stay in the file. The German names of types and styles work too.

### Diagrams

A code block with the language `mermaid` is drawn as a [Mermaid](https://mermaid.js.org) diagram, as on GitHub and in Obsidian: flowcharts, sequence, class and state diagrams, mind maps, timelines, schedules and more. If a line is wrong, VibeNote names it below the block.

### Flashcards

```markdown
der Hund :: the dog
le chien ::: the dog

What is the derivative of $x^2$?
?
$2x$
```

`::` asks for the right side, `:::` for both sides. A line with only `?` splits the paragraph above from the paragraph below, `??` asks both ways. An empty line ends the card. On pages with the tag `#cards`, `#flashcards` or `#karten`, every `==highlighted==` word of a line is a gap to fill. The Spaced Repetition plugin for Obsidian reads the same cards.

What you know is not in your pages but in `.vibenote/cards.json`: for each card the next date and the values of [FSRS](https://github.com/open-spaced-repetition). The key of a card comes from its text. If you change only the question or only the answer, the card keeps its history.

### Dates and reminders of tasks

```markdown
- [ ] Hand in the essay ⏫ 📅 2027-01-08 ⏰ 2027-01-07 18:00
- [ ] Take out the bins 🔁 every week 📅 2027-01-05
```

The signs are those of the Tasks plugin for Obsidian and stand at the end of the line:

| Sign | Meaning |
| --- | --- |
| `📅 2027-01-08` | due on this day |
| `⏰ 2027-01-07 18:00` | reminder at this time. `⏰ 18:00` alone counts for the due day. This sign is only known to VibeNote |
| `🔁 every week` | `every day`, `every 2 weeks`, `every month`, `every year`, `every weekday` |
| `🔺 ⏫ 🔼 🔽 ⏬` | priority, from highest to lowest |
| `✅ 2027-01-08` | done on this day. VibeNote reads it but does not write it |

If you tick a task that repeats, the next one appears above it. Signs VibeNote does not know, and dates it cannot read, stay as they are.

### Results in the text

`1+2=` and a space writes the answer into the text. The file then holds `1+2= 3`, nothing is hidden.

### Slides

A presentation needs nothing extra in the file. Every heading of level 1 or 2 and every `---` starts a new slide. If a page only has deeper headings, the highest level counts.

## The old format

Before version 0.2 a free page was a folder with a `layout.json`, one Markdown file for each text box and an `.ink.json` for the drawing. VibeNote turns such pages into Markdown files when it opens the notebook, with their place in the list, their links and their history. The old folders are kept in `.vibenote/replaced`.

A page stays as it is when a file in it cannot be read or has no place in a Markdown file, or when `format` is not one of the two below. VibeNote still opens and saves these pages. "Turn into a Markdown file" in the page menu converts one by hand.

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
