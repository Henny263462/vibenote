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
- `created` and `paper` (`plain`, `dots`, `grid`, `lines`) are optional. So are `left`, `top`, `width` and `locked`, the place of the main text. Leave them as they are.
- `lang` sets the language of the spelling check for the whole page, such as `de-DE` or `en-US`. `none` turns it off. Without it, VibeNote finds the language of every paragraph.
- A box starts with a `<div>` with `left` and `top` at the start of a line and ends with `</div>` at the start of a line. Keep the blank lines inside. `id` may be missing in new boxes.
- The point 0, 0 is the top left corner below the title. Lengths are pixels. The main text usually starts there, is up to 720 wide and grows downwards, so put boxes to its right (`left` from 760).
- `class="locked"` keeps a box in place.
- A box that only holds `![[picture.png]]`, `![[paper.pdf#page=2]]` or `![[report.docx]]` is a picture, a PDF page or a file.
- Most pages need no boxes. Write plain Markdown unless a position matters.

## Markdown

- Links: `[[Page]]`, `[[Folder/Page#Heading|label]]`, embed: `![[Page]]`
- Tasks: `- [ ]` and `- [x]`, tags: `#tag`, mark: `==text==`
- Formulas: `$x^2$` in a line, `$$` blocks for whole lines, both LaTeX
- Callouts: `> [!tip] Title`
- Colours: `<span style="color: #e03131">text</span>`, `<mark style="background: #b2f2bb">text</mark>`. Also `<u>`, `<sup>` and `<sub>`
- Folds: `> [!tip]- Title` is a closed callout, `> [!section]+ Title` an open section without a box
- Comments: `%%not shown when presenting or printing%%`. Table of contents: `[TOC]` on its own line
- Alignment: `<div align="center">`, a blank line, the text, a blank line, `</div>`. `right` works too
- Columns: a `<div class="columns" style="display: flex; gap: 24px">` with one `<div style="flex: 1">` for each column, all with blank lines around the text
- Diagrams: a `mermaid` code block
- Slides: when a page is presented, every heading of level 1 or 2 and every `---` starts a new slide.

## Tasks and flashcards

```markdown
- [ ] Hand in the essay ⏫ 📅 2027-01-08 ⏰ 2027-01-07 18:00
- [ ] Take out the bins 🔁 every week 📅 2027-01-05

der Hund :: the dog

What is the derivative of $x^2$?
?
$2x$
```

- `📅` is the due day, `⏰` a reminder, `🔁` repeats (`every day`, `every 2 weeks`, `every month`, `every weekday`), `🔺 ⏫ 🔼 🔽 ⏬` is the priority. They stand at the end of the line.
- `::` asks for the right side, `:::` for both. A line with only `?` splits a longer card, `??` asks both ways. An empty line ends the card.
- On a page tagged `#cards` every `==word==` is a gap to fill.
- If you change both sides of a card, it counts as new and loses what the user has learned.

## Tables that calculate

A normal Markdown table with one more line directly below it. Cells starting with `=` are formulas.

```markdown
| Month | Income | Costs | Profit |
| --- | ---: | ---: | ---: |
| January | 1250 | 830 | =B2-C2 |
| February | 1980 | 910 | =B3-C3 |
| Total | =SUM(B2:B3) | =SUM(C2:C3) | =SUM(D2:D3) |
<!-- sheet {"name":"Sales","styles":{"B":{"format":"#,##0.00 €"},"A4":{"fill":"yellow"}}} -->
```

- Columns are A, B, C, the header is row 1. Function names work in English and German, arguments are separated by `;` or `,`.
- `{}` is enough as JSON. `name` is for charts. `styles` has columns (`"B"`) and cells (`"B2"`) with `format`, `fill` (`yellow`, `orange`, `red`, `pink`, `violet`, `blue`, `green`, `gray`) and `width`.
- Write formulas, not results. If you add a row, correct the references yourself.

## Charts

````markdown
```chart
type: line
title: Income and costs
table: Sales
x: Month
y: Income, Costs
style: smooth, points
```
````

- `type`: `columns`, `bars`, `line`, `area`, `pie`, `donut`, `scatter`, `radar`. Everything else is optional.
- Without `table` the chart uses the nearest table above it. Without `x` and `y` it uses the first column and all columns with numbers.
- `style`: `stacked`, `smooth`, `labels`, `points`, `sharp`, `no legend`, `no grid`. `palette`: `ocean`, `sunset`, `forest`, `berry`. `height` in pixels.
- Instead of a table, `data:` as the last line can be followed by CSV.

## Other files

- Attachments are in `Attachments/` (or `Anhänge/`) beside the page.
- A box with `class="ink"` shows the drawing of the page, an SVG in the attachments. Every stroke is one `<polyline>`. The `viewBox` says where the drawing is on the page. `left`, `top`, `width` and `height` of the box follow from the strokes, changing them has no effect.
- `![[Attachments/Recording.m4a]]` on its own line is a player. `Recording.marks.json` beside it links the time to what was written. Rename both together.
- `section.json`, `group.json` and `notebook.json` hold order, colour and icon. New pages appear without being listed.
- A folder with a `layout.json` is a page in the old format. VibeNote turns it into a Markdown file when it opens the notebook.
- Names starting with a dot belong to the app. Do not touch them.
