# Decisions

Each entry has a fixed number. Entries are not deleted. If one is replaced, it says which entry replaces it.

Types: decision, hurdle, change, limit. Times are IST.

## D-001: Write PDFs with pdf-writer

Decision, 2026-12-27 17:06

pdf-writer is low level, maintained and widely used. krilla offers more but is built on pdf-writer, and the project does not use libraries that wrap another PDF library. We write font embedding, images, transparency and tagging ourselves.

## D-002: Accept Rust and JSON input

Decision, 2026-12-27 17:06

Both produce the same document tree. JSON lets a website save a design and send it to a server. HTML input is out of scope.

## D-003: Support all major scripts

Decision, 2026-12-27 17:06

Latin, Indic, Arabic, Hebrew, Chinese, Japanese and Korean. This needs shaping, right to left text and font fallback from the start, so these are part of the text crate and not added later.

## D-004: Target PDF/UA-1 and PDF/A-2a

Decision, 2026-12-27 17:06

Both use PDF 1.7. Level A of PDF/A-2 needs tagged content, which PDF/UA-1 needs too.

## D-005: Use Taffy for flex layout

Decision, 2026-12-27 17:06

Taffy follows CSS flexbox and is widely used. It has no concept of pages, so page breaking is our own code.

## D-006: The caller supplies fonts

Decision, 2026-12-27 17:06

The core has no bundled fonts and does not search the system, which keeps it small and its output the same on every machine. An optional crate provides one Latin font.

## D-007: License under MIT or Apache-2.0

Decision, 2026-12-27 17:06

This is the usual choice for Rust libraries.

## D-008: Push to main

Decision, 2026-12-27 17:06

Each commit must build and pass its tests before it is pushed.

## D-009: Use icu_segmenter for line breaks

Decision, 2026-12-27 17:06

unicode-linebreak had its last release in 2023. icu_segmenter is maintained by the Unicode project and also handles languages written without spaces, such as Thai.

## D-010: Make SVG icons an optional feature

Decision, 2026-12-27 17:06

Icons are SVG files read with usvg. usvg brings in about half of all dependencies, so users who do not need icons can leave it out.

## H-001: PDF standards checker is not available in the development machine

Hurdle, 2026-12-27 17:06

Replaced by H-004. veraPDF cannot be downloaded there. It will run in GitHub Actions instead. qpdf and Poppler are available locally and catch structural errors before each push.

## H-002: Only stable Rust is available in the development machine

Hurdle, 2026-12-27 17:06

Fuzzing normally needs nightly Rust, and the WebAssembly target cannot be downloaded. Both will run in GitHub Actions. Property tests run locally.

## L-001: Two versions of skrifa are compiled

Limit, 2026-12-27 17:06

subsetter 0.2.6 depends on skrifa 0.42 while the latest is 0.50. This adds build time and some size. It goes away when subsetter updates.

Resolved, 2026-12-27 18:09. The older version is needed only for variable fonts, which are turned off in subsetter.

## D-011: Missing accessibility details give a warning

Decision, 2026-12-27 17:27

Rendering returns the PDF with a list of warnings when the title, the language or alternative text for an image is missing. It does not fail. Input that cannot produce a valid PDF, such as a page with no width, is still an error.

## D-012: Claim PDF/UA-1 only when there are no accessibility warnings

Decision, 2026-12-27 17:27

A PDF states in its metadata which standards it meets. A PDF with accessibility warnings leaves out the PDF/UA-1 claim, because the claim would be false.

## D-013: Keep the signature on commits

Decision, 2026-12-27 17:27

Replaced by D-017. The development machine signs commits with its own key. GitHub shows them as unverified because the key does not belong to the author's account.

## D-014: Layers only set the stacking order

Decision, 2026-12-27 17:31

All layers are always visible. Showing and hiding layers in the viewer is recorded as F-001 in [Future Scope](FUTURE_SCOPE.md).

## D-015: The page background covers the margins

Decision, 2026-12-27 17:34

From the outside in, a page has a background, a margin, padding and content. The background covers the whole sheet, as in CSS. Headers and footers go in the margin.

## D-016: Generate the sRGB color profile in code

Decision, 2026-12-27 17:34

PDF/A needs an embedded color profile. Ours is 584 bytes and built from the published sRGB values, so there is no third party file to license. It was compared with the Little CMS sRGB profile and differs by at most 1 of 256 steps.

## H-003: GitHub Actions does not run

Hurdle, 2026-12-27 17:34

GitHub reports that the account is locked because of a billing issue. The workflow is in place and starts when this is resolved.

Resolved, 2026-12-27 17:50. All jobs pass.

## H-004: veraPDF runs locally after all

Change, 2026-12-27 17:34

Replaces H-001. A WebAssembly build of veraPDF, @typfolio/verapdf-wasm 0.1.0, is available from npm. It is used on the development machine and is not part of this repository.

## D-017: Sign commits with a key made for this project

Decision, 2026-12-27 17:52

Replaces D-013. The public key is added to the author's GitHub account as a signing key, so GitHub shows the commits as verified. It signs commits only and gives no access to the account.

## D-018: Bold and italic need their own font files

Decision, 2026-12-27 17:52

Rendering returns an error when text asks for a style that its font family does not have. A font family reports which styles it has, so an editor can offer only those.

## D-019: Offer Inter and Noto Sans

Decision, 2026-12-27 17:52

Extends D-006. Both are available in the optional fonts crate, each in regular, bold, italic and bold italic. Each family is a separate feature, so users compile only what they need.

## D-020: A character without a glyph is an error

Decision, 2026-12-27 17:59

Replaced by D-030. If no font has a character, rendering stops and names the character. PDF/A does not allow missing glyphs, and text that disappears from an invoice must not go unnoticed. Adding a font that has the character solves it.

## D-021: Split words that are wider than the line

Decision, 2026-12-27 17:59

CSS lets such words run past the edge by default. On paper the rest would be lost, so we split them, like `overflow-wrap: anywhere`.

## L-002: Soft hyphens do not show a hyphen

Limit, 2026-12-27 17:59

Lines can break at a soft hyphen, but no hyphen is drawn there.

Resolved, 2026-12-28 05:21. A line that ends at a soft hyphen shows a hyphen, and the width of the hyphen counts. The text in the PDF keeps the soft hyphen, so copying gives back the original text.

## D-022: Draw accents and vowel signs as shapes

Decision, 2026-12-27 18:09

In scripts such as Hindi, Thai and Arabic, one letter can consist of a base and separate marks. When marks were written as text, Chrome, Poppler and MuPDF added stray characters or spaces when copying. Now the base carries the full text and the marks are drawn as shapes. The page looks the same, and all four engines that were tested (PDFium, pdf.js, Poppler, MuPDF) return the original text.

## D-023: One code for each meaning of a glyph

Decision, 2026-12-27 18:09

A glyph can stand for different text in different places. Each meaning gets its own code in the PDF, so copying and searching work without extra hints in the page.

## L-003: Fonts with CFF outlines rely on replacement text

Limit, 2026-12-27 18:09

These fonts allow one code for each glyph, so D-023 does not apply. If a glyph has two meanings, the second is written as replacement text, which some viewers ignore.

## L-004: Text does not continue on the next page yet

Limit, 2026-12-27 18:09

Content that is taller than the page runs off the bottom. Page breaks are T-021.

Resolved, 2026-12-27 18:36. See D-026.

## D-024: Tests read PDFs with lopdf

Decision, 2026-12-27 18:24

lopdf is used only by our tests, to open the finished PDF and check what is inside. It has its own PDF reader and does not build on another PDF library. It is a development dependency, so users of this library never compile it. The library writes PDFs with pdf-writer alone, as set in D-001.

## D-025: Headers and footers sit in the page margin

Decision, 2026-12-27 18:36

They are centered between the edge of the page and the content. If one is taller than its margin, the margin grows, so it never covers the content.

## D-026: How content breaks over pages

Decision, 2026-12-27 18:36

- Text breaks between lines. A single line of a paragraph is never left alone at the end or start of a page.
- Boxes with content continue on the next page, and their border stays open there. Boxes without content stay in one piece.
- Columns of a row break independently.
- Headings stay with the start of what follows them.
- Any component can start a new page, stay in one piece or stay with the next one.

Browsers follow the same rules when printing, except that they cut empty boxes.

## D-027: Each layer has its own flow

Decision, 2026-12-27 18:36

A layer starts at the top of the first page of its section and does not push other layers. The content of the section has order 0. Higher orders cover it and lower ones lie below it.

## D-028: Page numbers work only in repeated components

Decision, 2026-12-27 18:36

The number of pages is known only after the content is laid out. A page number inside the content could change that layout again, so it is an error there.

Replaced by D-065 for the number of pages. The number of the current page is still an error in the content.

## D-029: Content that does not fit never stops rendering

Decision, 2026-12-27 19:00

The data of a document is often known only in production, where a failed PDF is worse than an untidy one. Each element decides how it reacts when its content grows:

- An element without a fixed height grows and moves what follows. A minimum height keeps its size while the content is small.
- An element with a fixed height or an absolute position stays in place. Its content grows past its box and can cover other content.

Rendering returns a list of problems that names each element by its id. Strict rendering returns the same list as an error. It is meant for checking a design before real data is used.

Errors that data cannot cause are still errors in both cases, such as a page without width, a font family that does not exist, or bold text in a family without a bold font.

## D-030: Show a replacement for missing characters

Decision, 2026-12-27 19:00

Replaces D-020, because of D-029. If no font has a character, a replacement is drawn: U+FFFD, a white square or a question mark, whichever a font has. Copying still gives the original character. If a character exists only in a family without the bold or italic that was asked for, that family is used without it. Both are reported as problems.

## D-031: Lay out table cells one by one

Decision, 2026-12-27 19:08

Taffy can lay out tables as a grid, but its rows are numbered with 16 bits and it cannot split rows over pages. Our own table code sizes the columns first and then lays out each cell by itself. The time grows in step with the number of cells.

Column widths work like this: fixed widths and percentages come first, automatic columns get what their content needs, and shares divide the rest. When space is short, columns with little content keep their width and long texts wrap.

## D-032: How tables break over pages

Decision, 2026-12-27 19:08

Rows stay in one piece unless they are taller than a page. Header rows appear again on each page. Screen readers read only the first one. If a single row continues over several pages, the header is not repeated within it.

## D-033: Text styles come from surrounding components

Decision, 2026-12-27 19:08

As in CSS, a container, table, row or cell can set the style and alignment of the text inside it.

## L-005: Very large tables need much memory

Limit, 2026-12-27 19:08

A first measurement: 1,000 rows with 4 columns take 84 ms and 35 MB, 10,000 rows take 1 s and 304 MB. The time is in step with the size, but the memory is too high for small servers. Reducing it is a task on the checklist.

Improved on 2026-12-27 20:11. See D-036.

## D-034: Prepare images when they are loaded

Decision, 2026-12-27 19:14

`Image::new` checks the file and brings it into the form that a PDF stores. Rendering cannot fail because of an image, and an image that is used in many documents is prepared once. Files from customers can be damaged, so a server should handle the error of `Image::new`, for example by leaving the image out.

JPEG files and simple PNG files are stored as they are. Other PNG files and JPEG files with CMYK colors are converted, because PDF or PDF/A does not allow them. Images over 100 million pixels are rejected.

## D-035: Images without a description give a warning

Decision, 2026-12-27 19:14

This follows D-011. Images that add nothing to the content can be marked as decorative.

## D-036: Keep data only as long as a step needs it

Decision, 2026-12-27 20:11

Most of the memory in L-005 was held by data that no later step needed. The output is the same byte for byte.

- Table cells share one Taffy tree that holds one cell at a time. Between the steps, only the shaped text of each cell is kept.
- Measuring text no longer copies its glyphs.
- Shaped text, blocks and pages are freed as soon as the next step has used them.
- Lists that usually hold one item do not reserve room for more.

Highest memory use while rendering, including the document itself:

| Document | Before | After |
| --- | --- | --- |
| Table with 1,000 rows and 4 columns | not measured | 8 MB |
| Table with 10,000 rows and 4 columns | 337 MB | 77 MB |
| 2,000 paragraphs on 240 pages | 105 MB | 40 MB |

A 10,000 row table still takes about 1 second. 32 MB of its 77 MB is the document that the caller builds.

Measured again on 2026-12-27 21:32, after links and lists were added: 86 MB for the 10,000 row table and 40 MB for the paragraphs.

`crates/facade/tests/memory.rs` fails if a table row or a paragraph needs clearly more memory than now. It uses dhat, which only the tests depend on.

## L-006: Tables make large files

Limit, 2026-12-27 20:11

The PDF of a table with 10,000 rows and 4 columns has 12.2 MB. In a table with 3,000 rows, the tags for screen readers take 77 percent of the file and the list of objects takes 14 percent. Neither is compressed yet. PDF 1.7 and PDF/A-2 allow storing them compressed.

Solved. See D-046.

## D-037: Users bring their own icons

Decision, 2026-12-27 20:40

There is no icon set in the library. An icon is an SVG image in the same component as photos and logos. A set can be added later as an optional package without a breaking change.

## D-038: Draw vectors from one simple model

Decision, 2026-12-27 20:40

The crate `drawing` describes a picture as filled shapes, groups, clips and masks. SVG files are turned into it when they are loaded, and the PDF writer only knows this model. Color emoji will use it too.

Lines are turned into filled shapes. PDFium, which Chrome uses, draws every line at least one pixel wide, so small flags and logos became black.

8,918 of 8,940 files from four public icon sets load. The others use filters, repeating gradients or have no size. 300 files of each set were compared with Chrome.

## D-039: SVG files cannot refer to other files

Decision, 2026-12-27 20:40

usvg opens local files that an SVG names. A file from a customer could then show content of the server, so this is turned off.

Content that would be left out gives an error when the file is loaded. This keeps D-034: an image that has loaded cannot fail later.

## D-040: Color emoji are text

Decision, 2026-12-27 20:49

The feature `emoji` adds Noto Color Emoji, a font with shapes instead of pixels. It is off by default because it adds 5 MB to a program. Any other font with color shapes works too: `Fonts::emoji` says which font to use.

In the PDF an emoji is a character of a Type 3 font. It can be copied, searched and read aloud, which an image could not. Poppler, PDFium, MuPDF and pdf.js read families, flags and skin tones correctly.

Unicode decides what is an emoji. A heart is text unless an invisible character after it asks for an emoji. Digits and the copyright sign stay in the text font. The emoji font is used for other characters only if no other font has them.

## L-007: Emoji in transparent text

Limit, 2026-12-27 20:49

Parts of an emoji that have their own transparency ignore the transparency of the text. Emoji in a transparent watermark can look too strong.

## D-041: Bullets are shapes and belong to the first line

Decision, 2026-12-27 20:58

Discs, circles and squares are drawn and not taken from a font, because many fonts lack some of them. Numbers, letters and other markers are text. Screen readers learn from the list itself which kind of bullet it has.

A marker is attached to the first line of its item. If that line moves to the next page, the marker moves too.

The space for markers is as wide as the widest one needs, unless `indent` is set. Browsers use a fixed space, where long numbers can reach past the edge. If the first text of a list is written from right to left, the markers are on the right.

## D-042: Links that could do harm are left out

Decision, 2026-12-27 21:09

A link leads to a web address or, with `#id`, to a component of the document. Pieces of text and whole components can be links.

Links often come from customer data. Addresses that run code or open local files (`javascript`, `vbscript`, `data` and `file`) are left out, and so are links to an id that does not exist. Both are listed in the problems, so the PDF is still made.

Links have no look of their own, because the design decides how they look. Browsers make them blue and underlined.

## D-043: Links are tagged in headers and footers too

Decision, 2026-12-27 21:09

Screen readers skip repeated content, but PDF/UA-1 wants every clickable area to be tagged. So the text of a link in a footer is read, and the rest of the footer is not. Links in watermarks are not clickable, because viewers do not turn clickable areas.

## D-044: JSON holds only the names of images

Decision, 2026-12-27 21:24

Saved designs stay small, and one design can show another logo for each customer. The program adds the images with `Document::image`. A name without an image is listed in the problems and leaves its place empty, so the PDF is still made.

`json::write` returns an error if a picture has an image without a name.

## D-045: The JSON format has its own types

Decision, 2026-12-27 21:24

The crate `json` has types for the format and converts them to the document. The Rust types can change without breaking saved designs. Each document has a version, which is checked first.

- One `style` object holds what CSS would, with the same names where CSS has them.
- Common values have a short form: `"20mm"`, `"50%"`, `"2fr"`, `"A4 landscape"`, or plain text as a table cell.
- Unknown fields and styles without an effect are errors. A design that loads has no typing mistakes in its field names.
- Errors name the place, such as `sections[0].children[2].style.width`. Serde loses the place in objects with a `type`, so these are read by our own code.

The schema in `docs/schema` is generated from the types. A test fails if it is out of date.

## D-046: Pack small objects together

Decision, 2026-12-27 23:14

Tags, links and other small objects are packed into compressed groups of 200, which PDF calls object streams. The list of objects is compressed too. This solves L-006.

| Document | Before | After |
| --- | --- | --- |
| Table with 10,000 rows and 4 columns | 12.2 MB | 1.9 MB |
| 2,000 paragraphs on 240 pages | 0.7 MB | 0.4 MB |
| Invoice on 3 pages | 81 KB | 27 KB |

pdf-writer cannot do this, so `objects.rs` puts the file together. pdf-writer still writes each object. The large table takes about 15 percent longer.

Programs from before 2003, which know only PDF 1.4, cannot open the files. The files already needed PDF 1.7.

## D-047: Headings become bookmarks without being asked

Decision, 2026-12-27 23:19

PDF guidelines for accessibility want an outline in long documents, and it changes nothing on the pages. So each heading becomes a bookmark, except in headers and footers and in repeated table headers. `Bookmarks::None` turns this off.

A heading belongs to the closest one before it with a higher rank, even if a level is skipped.

## D-048: Dividers start and end with a dash

Decision, 2026-12-27 23:19

The gap between dashes or dots is stretched or shrunk so that a whole number of them fits. Browsers do the same. Screen readers skip dividers.

## D-049: QR codes are pictures

Decision, 2026-12-27 23:22

A QR code is a vector drawing inside the picture component, so size, links and descriptions work the same. The crate `qrcode` finds out which squares are dark.

- It is black even if the text around it is white, because scanners need a dark code on a light background. A color can be set.
- The empty border that scanners need is part of the picture.
- If a text does not fit, the code uses less error correction. If it still does not fit, the problem is reported and the place stays empty.

The codes were read back with zxing from the output of Poppler, PDFium and MuPDF.

## D-050: Random documents check rules that always hold

Decision, 2026-12-28 01:09

The crate `testing` builds random documents with proptest. The tests in `crates/facade/tests/properties.rs` check five rules:

- Every document renders, and the file can be opened.
- JSON gives back the same document.
- The same document gives the same bytes.
- No text is lost or painted twice.
- No line is cut by the end of a page.

A document that breaks a rule is made as small as possible and shown as JSON. A normal run tries 64 documents for each rule. `PROPTEST_CASES=10000` tries more.

The first runs found these mistakes, which are fixed and have tests of their own:

- A dashed line above the content of the page stopped rendering.
- Joined table rows taller than a page led to the error for too many pages.
- A table header taller than half a page was cut instead of continuing.
- Large list markers were cut, and items without text covered each other.
- `break_before` on the first component left an empty page.
- JSON lost the `fit` of QR codes.

## D-051: Limits for columns and nesting

Decision, 2026-12-28 01:09

- A cell spans at most 1000 columns, as in browsers. Columns that no cell starts in are merged with the one before, so a wrong span does not squeeze the rest of the table.
- Components can be nested 64 levels deep. More is an error, because it would need more stack than server threads have, and running out of stack ends the whole program.

## D-052: Contract tests hold the format and the API in place

Decision, 2026-12-28 01:13

`crates/json/tests/contract` has saved documents of version 1 of the JSON format. Every later version has to read them the same way:

- `every-field.json` uses every field and value. Writing it again gives the same file.
- `defaults.json` leaves everything out, and `defaults-written-out.json` spells it out. Both mean the same, so a default cannot change unnoticed.
- `short-forms.json` and `long-forms.json` do the same for shorter ways to write a value.

A test compares the files with the schema and names every field and value that is in none of them.

`crates/facade/tests/api.rs` uses every public name and the exact signature of each function. After the first release, `cargo-semver-checks` can compare versions in full, see T-046.

## D-053: Fuzz tests run every week

Decision, 2026-12-28 02:03

`fuzz` has three targets for cargo-fuzz: designs in JSON, fonts and images. Damaged input has to give an error, and everything that is accepted has to render. `.github/workflows/weekly.yml` runs each for ten minutes with nightly Rust, which cargo-fuzz needs, and checks the rules of D-050 with 10,000 documents. It can also be started by hand.

The first four million inputs found one mistake. A font whose name table points outside of the file stopped programs built without optimization, because of an addition without an overflow check in `subsetter`. Such fonts are now rejected when they are loaded.

## D-054: Benchmarks have a crate of their own

Decision, 2026-12-28 02:03

`crates/benchmarks` holds benchmarks with criterion and two tools: `stress` renders larger and larger documents, and `load` renders on many threads. Results are in BENCHMARKS.md.

They do not run on every push, because shared machines are too uneven to compare times. The test `memory.rs` runs on every push and fails if a table row or a paragraph needs much more memory than now.

## D-055: Headers and footers leave a quarter of the content area

Decision, 2026-12-28 02:36

A header or footer that grows takes room from the content, see D-025. With a very tall one, only a sliver was left, and a short document needed more than 100,000 pages, which is an error. Now they have to leave a quarter of the designed height. A taller one covers the content and is reported, as it already was when no room was left at all.

The weekly run found this with random documents, along with a crash for components placed further down than 100,000 pages.

## D-056: Golden tests record where everything is

Decision, 2026-12-28 02:56

`crates/layout/tests/golden` has eight designs in JSON. Each has a text file with the place of every box, line of text and picture on every page. A change in the layout shows up as a difference in these files, which can be read and reviewed.

Drawing the designs for the first time showed four mistakes, which are fixed:

- The background of a row covered the text of a cell that reaches into the row from above. As in CSS, a background now lies only behind the cells that start in its row.
- A thin line of the border showed at the page end if a box continues on the next page.
- `break_before` on the first component in a box left an empty part of the box behind. Now the box moves along.
- An absolute component with a top and a bottom kept its height when page breaks made its parent taller.

`crates/facade/tests/golden` does the same for the PDF itself. Its text files list every object of five small files, with the drawing instructions line by line. The files were checked with veraPDF and looked at in Poppler, PDFium and MuPDF before they were saved.

## D-057: Outlines are read in the units of the font

Decision, 2026-12-28 04:29

Accents and vowel signs are drawn as shapes, see D-022. Their outlines were read for a font size of 1, which skrifa rounds to parts of 64, so they were slightly misshapen. They are now read in the units of the font and scaled afterwards. A test compares measurements and outlines with values from fontTools.

## D-058: Opacity fades a component as one picture

Decision, 2026-12-28 05:30

Every component has an opacity from 0 to 1, as in CSS. Its parts are first drawn over each other and then fade together, so a background does not shine through the text on it. For a single color, transparency in the color itself is enough and needs less space.

In the PDF, a faded component is a group that is drawn by itself. The tags refer to the text inside of the group, so screen readers, links and bookmarks work as usual. The files pass PDF/A-2a and PDF/UA-1.

Emoji in a component with opacity fade correctly, which avoids the limit in L-007.

## D-059: GitHub checks that text can be copied

Decision, 2026-12-28 06:52

A job copies the text of the example `languages` with Poppler, PDFium, MuPDF and pdf.js and looks for each word, on every push. The script is in Python because the four readers have packages for it. It is only a check and not part of the library.

## D-060: Mutation tests show what the tests miss

Decision, 2026-12-28 07:30

cargo-mutants changes the code in about 3,300 small ways, such as a plus into a minus, and runs the tests for each. A change that no test notices points to a missing test. The settings are in `.cargo/mutants.toml`, and the weekly run does all of them in eight parts and lists what was missed.

The first runs led to the golden tests of D-056 and to comparisons with Pillow, fontTools, HarfBuzz and LittleCMS, and these found several mistakes in the library. Not every missed change matters: many only turn `>` into `>=` at a limit that is a tolerance anyway. So a missed change does not fail the run.

The first complete run on GitHub caught 2,699 of 2,850 changes that compile, or 95 percent. Tests for the gaps that matter followed.

## D-061: JSON rejects numbers that are too large

Hurdle, 2026-12-28 07:47

The weekly fuzzing found a design with a `shrink` of more than 60 digits. It was read as infinity, so it could not be saved again. The same happened with a length that only became too large in points, such as `3e38in`. Both are now errors that name the place in the design, as was already the case for lengths in plain points. In the Rust interface such values were already reported by `render`.

## D-062: One setting turns the layout around for Arabic and Hebrew

Decision, 2026-12-28 12:10

Text in Arabic or Hebrew was already set from right to left, but rows and tables still started on the left. Putting the cells in reverse order looks right on paper, but screen readers and copied text then get the columns in the wrong order.

`Document::reading_direction` (`readingDirection` in JSON) now starts rows, tables, lists, boxes with a fixed width and all lines on the right. This includes lines that begin with a number or a Latin word, as with `direction: rtl` in CSS. The content keeps its order. Viewers are told as well, so that they show facing pages in the right order.

`left` and `right` in margins, padding and positions stay as they are, as in CSS. The direction is not taken from the language, so a change of the language never moves anything.

## D-063: An absolute component stays whole on its page

Decision, 2026-12-28 12:29

An absolute component was cut at the end of the content area and continued on the next page. A strip along the edge of a page was missing its upper part and made an extra page, and a picture in the same place did not show at all. Text placed in the lower margin moved to the next page.

Now it is drawn in one piece on the page it belongs to, and it can cover the margins. That is the page where it starts, or with only a `bottom` distance the page of the edge it is measured from. If it is too tall for the rest of the page, it still continues and is reported as before.

A component with both `top` and `bottom` and no height is different. It fills the box around it, so it continues on other pages together with that box.

## D-064: Columns keep their width when nothing can shrink

Decision, 2026-12-29 00:40

The weekly tests stopped at an assertion in Taffy. The cause was in our own tables. Boxes with a fixed width, for example, give a column that cannot become narrower. If a table is exactly as wide as such columns, rounding can make it a tiny bit too narrow. The code then divided the free space by the difference between the widest and the narrowest width, which is zero, and the column got a width that is not a number.

Taffy checks this only in debug builds. In a release build the layout is often still right, because the bad width was only used while measuring. Otherwise the PDF contains `NaN`, and the columns after that one are missing. Of 9,000 random tables with fixed boxes inside rows and other tables, 6 had such a width and 2 of them gave a broken PDF.

Such columns now keep the width of their content. All other widths are computed as before.

## D-065: Text can show the page of another component

Decision, 2026-12-29 01:20

`Span::page_of("chapter-2")`, or `"pageOf": "#chapter-2"` in JSON, shows the number of the page on which a component starts, for a table of contents or "see page 5". It works in the content and in headers, footers and watermarks. The number of pages now works in the content too. A reference is not a link, because the design decides whether the number, the whole line or nothing can be clicked.

A number can need more or less room than the one assumed before, which can move its target. So the layout is repeated until all numbers are right:

- Only sections that show a wrong number are laid out again. A table of contents in a section of its own costs almost nothing. In the same section as the chapters, all of them are laid out twice.
- Between the passes, only the page of each component that is referred to is kept. The old pages are freed before the new ones are made.
- The first pass assumes numbers with two digits, unless the target comes in an earlier section.
- Documents without references in the content are laid out once, as before. In headers and footers, references do not need another pass, because their height is always measured with four digits.
- After five passes, the last result is used and each wrong number is reported. In 40,000 random documents, no layout that settled needed more than four passes, and 117 never settled. One such case is a longer number that moves its target back to a page with a shorter number.

Which page counts:

- It is the first page on which something of the component can be seen. Empty space at its top does not count, and neither do absolute components inside of it. A link to the same component leads to that page as well.
- An empty component counts where it is placed. It does not add a page.
- A component in a header or footer starts on the first page of its section, and one in the watermark on page 1.
- If an id is used twice, the first one counts, as for links.

An unknown id shows `?` and is reported like a link to an unknown id.

Links to and from table cells and list items did not work, because their ids were not looked at. They do now, so a contents page can refer to them in both ways.

Time for a report with 201 pages and 40 chapters, on one core:

| Contents | With written numbers | With references |
| --- | --- | --- |
| In a section of their own | 321 ms | 326 ms |
| In the same section | 321 ms | 523 ms |

The highest memory use was 37 MB in all four cases.

## D-066: Templates are designs with places for data

Decision, 2026-12-29 01:31

A design can now be read once with `json::Template::read` and filled for every customer with `fill`. It is the format of a document with `{{customer.name}}` in text and the fields `showIf`, `showUnless` and `repeat`. Documents do not change: `json::read` still takes `{{` as text, and says that a design with one of the new fields is a template.

What the design can say:

- Values work only where text is content. Sizes, colors, names of fonts, the language, names of layers and the text of list markers are fixed, so data can never make a design invalid.
- The place of `pageOf` can have values after the `#`, as in `#chapter-{{chapter.id}}`, so a contents page can be repeated over the chapters.
- `{{{{` prints two braces. Names cannot have punctuation other than `_` and `-`, so a mistake is not taken for a name.
- The item of `"repeat": "item in items"` always has a name. With bare names, a field that an item lacks would silently show a value of the same name from outside. A repeat inside of another one has to use a different name.
- Conditions on a repeated element are checked for each item. Those that do not use the item also decide whether the list is needed at all, so a list that is not needed is not reported as missing.
- Table cells cannot be hidden or repeated, because the cells after them would move to other columns.

What happens with data:

- The library does not format anything. Numbers print as the JSON writes them. For this, the data is turned into JSON text and numbers are taken from there, because a price of `0.1` in a Rust `f32` would otherwise print as `0.10000000149011612`. This needs the feature `raw_value` of serde_json.
- A missing value is blank and reported once, with all places that use it and the number of items that lack it. Everything inside of null is null and not reported.
- Titles, ids, links and descriptions that end up blank are left out, as if the design did not have them. So a blank title or description gives the usual accessibility warning.
- Links that cannot work, unknown images and texts that are too long for a QR code were already reported without an error. If an id appears twice, links lead to the first one.
- A PDF needs a page. If no section is shown, the document has one empty page with the style of the first section, and this is reported.

The filled design does not exist as JSON in between. The types of the format read it directly from the template and the data, which keeps the rules for documents and templates the same and long lists cheap.

## D-067: The margin for rounding grows with the length of a document

Decision, 2026-12-30 17:45

Content is laid out on one endless page and then divided. Positions are `f32`, which has 24 binary digits, so they get coarser further down: steps of 0.06 points after 1,000 pages of A4 and 0.5 points after 10,000. Two positions counted as equal if they were at most 0.01 points apart. Further down, the top of a page could then count as the end of the page before it. In a document of 1,200 pages of A4 with margins of 20 mm, 65 pages had a line in the bottom margin. Without margins, such lines were outside of the page. Nothing was reported.

The margin for rounding is now 0.01 points or at least 4 steps of an `f32` at that position, whichever is larger. Content that starts a little above a page because of rounding moves to the top of it. Up to about 20,000 points, which is 25 pages of A4, nothing changes. All examples have the same bytes as before.

A test checks all 100,000 possible pages with many page heights. Documents with 10,000 pages and a table with 80,000 rows were checked by reading the PDF: nothing was missing or outside of its area.

Exact positions would need `f64` in the layout and in Taffy, which only has `f32`. In very long documents, a line can be off by about one step, which cannot be seen.

## D-068: Kani proves properties of small functions

Decision, 2026-12-30 18:25

Tests try examples, and random tests try many of them. Kani is a model checker that covers all inputs within stated limits. It runs on the code of the library and has no effect on normal builds or on users.

There are 11 proofs in modules named `proofs`:

| Function | What is proven |
| --- | --- |
| Widths of table columns, 4 proofs | For two columns of any kind and sizes up to 14,400 points, every width is a real number and not negative. The same for three automatic columns that have to shrink |
| Places in the PDF file | A place is never cut off when it is written |
| Tree of bookmarks | For any four headings, all links between them agree |
| Colors, 2 proofs | Text of up to 9 ASCII characters never causes a panic, and every color can be written as `#rrggbbaa` and read back |
| Numbers in JSON | A number is finite or an error |
| Size of images | An accepted size is within the limit |
| Overlap of ranges in text | A place is in the overlap exactly if it is in both ranges |

To make sure that the proofs notice mistakes, each function was broken on purpose. All 11 failed. The mistake of D-064 is found in seconds.

What was learned:

- The first version of the proof for column widths found another case. A column of about 1e-38 points in a table with more room got an endless width. This is fixed.
- A proof is only as good as its assumptions. The old mistake in `squeeze` could first be "proven" to be absent, because the proof assumed something about the caller that is not true.
- Where all inputs can be counted, trying all of them is better. Multiplying and dividing `f32` numbers takes a prover too long, but all 100,000 pages can be checked in less than a second (D-067). Letters and Roman numerals of lists are tested in the same way.
- Text, vectors that grow and `f32` arithmetic make proofs slow. Layout as a whole, shaping of text and dependencies stay with random tests, fuzz tests and veraPDF.

Verus so far leaves the results of `f32` arithmetic open and needs the code in its own form. Creusot has just changed how it treats such numbers. Aeneas would need proofs in Lean that are much longer than the code. The proofs run once a week.
