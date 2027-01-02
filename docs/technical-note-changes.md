# Technical note: what this repository changed from the original

This note records what was changed in `andriyanto/wordcraft` since it was copied from the original project, why, how each change is designed, and how the result compares with the starting point. Written 13 November 2026. The Indonesian version is [`nota-teknis-perubahan.md`](nota-teknis-perubahan.md).

## 1. Scope

| | |
|---|---|
| Original repository | `storytold/wordcraft` |
| Starting point | commit `118eb8a` (11 November 2026), version 0.15.1 |
| This repository | `andriyanto/wordcraft`, developed independently from the starting point |
| Period of work | 11–13 November 2026, pull requests #6 to #29 |
| How the work was done | By the repository owner with an AI coding agent (Claude); commits name it as co-author |

Two limits on how to read this note:

- **"The original" means its state at commit `118eb8a`.** Changes the original project made after that were not examined and are not compared.
- **Performance figures were measured on release builds with synthetic documents** (plain text paragraphs) on the development machine. They show before and after; they are not a promise for real documents. The measuring tool is outside the repository.

The version number has not been changed: it is still 0.15.1, the same as the original.

## 2. Comparison at a glance

| Aspect | Original (`118eb8a`) | This repository |
|---|---|---|
| Size of `Paragraph` in memory | 928 bytes | 104 bytes |
| Size of `Run` in memory | 376 bytes | 16 bytes |
| Opening 999,000 empty paragraphs | 1,314 MB | 522 MB |
| Layout memory, 993 pages | 359 MB | 259 MB |
| Peak memory reading a DOCX, 20,000 formatted paragraphs | 182 MB | 117 MB |
| Relayout per keystroke, 993 pages | 56 ms | 11 ms (before incremental pagination) |
| Relayout per keystroke, 2,837 pages | 161 ms | 14–19 ms |
| Status-bar counts per keystroke, 2,837 pages | 85 ms | 2.3 ms |
| A 27 KB DOCX holding 2 million paragraphs | used 2.6 GB, process killed | refused with an error |
| Headless MCP server | reads and writes any file | confined to its working folder |
| Where the app looks for updates | `storytold/wordcraft` releases | `andriyanto/wordcraft` releases |
| Second document window on an Adreno GPU | listed but not shown | shown (through OpenGL) |
| After File › Export | stays on the Export page, says nothing | returns to the document with a notice |
| Live preview from the Home ribbon | none | font, size, colours, styles (PR #28) |

What the app outputs did not change: for every optimisation, rendered pages and conversions were compared byte for byte with the build before the change (section 9).

## 3. Security and robustness (PR #6)

The result of an initial audit of the code and its dependencies.

| Finding | Fix |
|---|---|
| A small DOCX could exhaust memory: 27 KB holding 2 million `<w:p/>` used 2.6 GB | A budget, `MAX_CONTENT` = 1,000,000 paragraphs and runs per file, nested documents included; past it the file is refused |
| An OLE object with no preview picture was dropped on read | The object and its data are kept, shown as an empty box, and written back on save |
| The headless MCP server could read and write any file | By default it is confined to the folder it was started in; full access only with `--allow-all-files` |
| Dependencies with advisories | `tokio` 1.54.1, `async-executor` 1.14.1, later `rustix` 1.1.6 (PR #9) |
| No regular advisory check | A daily `audit` workflow and a policy in `.cargo/audit.toml` |
| Shared workflows referenced at `@main` | Pinned to a commit hash |

Also added: four libFuzzer targets in `fuzz/` (docx, doc, other formats, metafile). They compile; they have never been run.

Still open: before refusing a bomb file, the reader still uses 1–2 GB for the XML tree. The `zip` advisory is ignored with a recorded reason, because the affected function is not called.

## 4. Document model memory: shared properties (PR #7)

**Problem.** Every paragraph, run, table and cell held a full copy of its formatting properties, though most are identical or empty.

**Design.** `Shared<T>` in `crates/doc/src/shared.rs`:

- The value sits behind an `Arc`. Reading goes through `Deref`; changing goes through `DerefMut`, which first copies the value if it is shared.
- The default (empty) value is one allocation for the whole process.
- Other values are looked up among the last 16 per thread, so consecutive paragraphs with the same formatting share one copy.
- Serialisation is exactly that of the wrapped value, so the JSON format is unchanged.

Used for `ParaProps`, `CharProps`, `CellProps` and `TableProps`.

| Structure | Before | After |
|---|---|---|
| Paragraph | 928 bytes | 104 bytes |
| Run | 376 bytes | 16 bytes |
| Table | 368 bytes | 88 bytes |
| Cell | 256 bytes | 64 bytes |

| Opening a file | Before | After |
|---|---|---|
| 999,000 empty paragraphs | 1,314 MB | 522 MB |
| 200,000 empty paragraphs | 324 MB | 165 MB |
| 400,000 table cells | 490 MB | 367 MB |

The limit: after many paragraphs are edited one by one, each has its own copy again and memory rises. The result stays correct.

## 5. Cost per keystroke

### 5.1 Status-bar counts (PR #10)

Every keystroke used to count the words of the whole document again. `CountCache` in `crates/doc/src/counts.rs` keeps the counts of each top-level block by the block's address and counts only the blocks that changed. Numbered paragraphs are still counted every time, because a label depends on the paragraphs before it.

| | 284 pages | 993 pages | 2,837 pages |
|---|---|---|---|
| Before | 7.1 ms | 28.5 ms | 85 ms |
| After | 0.08 ms | 0.57 ms | 2.3 ms |

A document that is one giant table is not helped: one table is one block.

### 5.2 Relayout without changing the algorithm (PRs #10, #12)

Profiling showed work repeated for every paragraph on every pass. Four pieces were removed:

| Repeated work | Fix |
|---|---|
| Resolving two paragraphs' styles to test for a border group | The answer is remembered by the address of the shared properties |
| Object placement walking every cluster | Skipped when the paragraph has no objects |
| Resolving a paragraph's style up to three times | A memo per property address while the style sheet is the same (`crates/layout/src/memo.rs`) |
| Hashing cache keys with SipHash | A fast hasher for the layout's internal maps |

| Relayout per keystroke | 284 pages | 993 pages | 2,837 pages |
|---|---|---|---|
| Original | 13.9 ms | 56 ms | 161 ms |
| After PR #10 | 4.6 ms | 21 ms | 73 ms |
| After PR #12 | 3.0 ms | 11 ms | 55 ms |

Memoising by address is only possible because of section 4: equal properties are now really one object.

Tried and dropped: freeing the old layout on another thread. It measured slower, so it is not used.

## 6. Layout memory (PR #11)

Of the 359 MB a 993-page layout took, 256 MB was the *cluster* lists (one entry per character), and almost a third of that was spare room.

- The spare capacity of the cluster, glyph and line-position lists is released once a paragraph is laid out (`ParaLayout::release_spare_room`).
- `Cluster` is packed from 64 to 44 bytes: its byte range and kind are stored in 32 bits and read through `start()`, `end()` and `kind()`.

| Document | Before | After |
|---|---|---|
| 284 pages | 118 MB | 91 MB |
| 993 pages | 359 MB | 259 MB |
| 2,837 pages | 981 MB | 701 MB |

Speed is unchanged.

## 7. DOCX reader (PR #13)

The reader builds the XML tree of a whole part before turning it into a document. Two kinds of waste were removed in `crates/docx/src/xml.rs`:

- Child and attribute lists are trimmed as soon as their element has been read.
- `xml::Name`: one copy of each name, shared by every element and attribute of that name.

| Document (peak memory) | Before | After |
|---|---|---|
| 20,000 formatted paragraphs (15 MB of XML) | 182 MB | 117 MB |
| 900,000 runs in one paragraph | 891 MB | 379 MB |
| 400,000 table cells | 346 MB | 136 MB |
| 999,000 empty paragraphs | 240 MB | 201 MB |

The complete answer is to read as a stream with no tree, which means rewriting the reader. That has not been done.

## 8. Incremental pagination (PRs #14, #15, #16)

This is the largest design change. In the original, every keystroke lays the whole document out again from the first block.

### 8.1 The idea

An edit changes nothing before it, and often does not move the page breaks after it. So a pass need only:

1. **start** from the last safe point before the edit, and
2. **stop** once its state is exactly what the previous pass's was.

The absolute requirement: the result must be the same as laying out from scratch.

### 8.2 Stages

| Stage | PR | What it adds | Effect on speed |
|---|---|---|---|
| 0 | #14 | Test tooling: every layout compared with a from-scratch layout | None |
| 1 | #14 | Pagination state that stands alone and can be kept | None |
| 2 | #15 | Start from the mark before the edit | Edits near the end |
| 3 | #16 | Stop at a mark once the state is the same again | Edits anywhere |
| 4 | not done | Inserted and removed paragraphs can stop early too | — |

### 8.3 Parts

| Part | Where | Role |
|---|---|---|
| `verify_against_full`, `same_layout` | `crates/layout/src/verify.rs` | Compare a result with the from-scratch layout, page by page |
| `replay_blocks` | `crates/layout/src/verify.rs` | Places each block twice from a checkpoint; proves a checkpoint is complete |
| `Checkpoint` | `crates/layout/src/pass.rs` | Pagination state at a block boundary, with the page being filled |
| `Mark` | `crates/layout/src/resume.rs` | A checkpoint kept every 8 pages for the next pass |
| `Kept`, `Given` | `crates/layout/src/resume.rs` | The last pass's results, and every input besides the document's content |
| `Tail` | `crates/layout/src/resume.rs` | The rest of the last pass, taken when a pass stops early |
| `Items` | `crates/layout/src/placed.rs` | A page's item list, shared until changed, so kept pages are not copied |

### 8.4 When a mark may be started from

All of these must be unchanged since the previous pass:

- the blocks before the mark, and the 12 after it that pagination looks ahead at (spacing between paragraphs, joined borders, keep-with-next chains);
- every input besides the document's content: view options, styles, section properties, the other stories (footnotes, headers, footers), settings, footnote numbering.

Blocks are compared by address. That is sound because a block that is held in common is never changed in place, only replaced by a changed copy.

### 8.5 When a pass may stop

- The number of blocks and the section boundaries are the same.
- The blocks from two before the mark to the end of the document are the same blocks.
- The state on reaching the mark is exactly the previous pass's state at that mark: every value of the page builder, the counters, and the page being filled.

### 8.6 When a pass still walks everything

- The text of a footnote, header or footer was edited.
- The document has linked text boxes or pictures wrapped along their outline.
- A section whose columns are being balanced.
- The Web, Draft and Outline views.
- Documents that need repeated passes: `NUMPAGES` in the body, floats above their anchors, footnotes numbered per page.
- After 256 incremental passes in a row, one full pass runs so the paragraph cache can be cleaned.

### 8.7 Results (2,837 pages)

| Per keystroke | Before stage 2 | Stage 2 | Stage 3 |
|---|---|---|---|
| Typing at the start of the document | 62–65 ms | 64–67 ms | 14–19 ms |
| Typing at the end of the document | 64 ms | 18 ms | 15–19 ms |

The remaining 15 ms or so is no longer pagination but the per-page work after it: the line index (about 9 ms) and headers and footers (about 3 ms).

### 8.8 Known limits

- An edit that moves a page break still lays out until a page break is back where it was, which can mean to the end of the document.
- Inserting or removing a paragraph cannot stop early, because a page item records which block it belongs to (stage 4).
- States are compared through each value's `Debug` output; a picture's contour prints as a 64-bit digest.
- The "two blocks before the mark" margin is a safety margin; no test fails when it is removed.

## 9. How the changes were verified

| Method | Used for | What it shows |
|---|---|---|
| Old CLI output against new, byte for byte | Every optimisation | Rendering, page counts and conversions (DOCX, ODT, RTF, HTML, TXT, JSON) are unchanged; most recently 136 of 136 identical |
| Random-edit tests with the comparison on | Incremental pagination | After every edit the layout equals the from-scratch layout |
| Replay mode (`WORDCRAFT_LAYOUT_REPLAY=1`) | Stage 1 | A checkpoint holds all of the state |
| Resume mode (`WORDCRAFT_LAYOUT_RESUME=1`) | Stages 2 and 3 | Every layout test still holds when each layout is made again from a mark in its middle |
| Deliberately planted bugs | Stages 0, 2, 3 | The tests really catch a mistake |
| Mutated broken files (85 files) | DOCX reader | No crash and no hang |

Test failures present on the development machine and not caused by these changes: three layout hyphenation tests, one engine language-pack test and one UI glyph test. They need language data and fonts that machine does not have; they pass in CI.

## 10. Platform and interface changes

| PR | Problem | Change | Tested on a device |
|---|---|---|---|
| #24 | An update prompt every time the app starts | The update source is this repository's releases | Not confirmed |
| #25 | On a Snapdragon laptop a second document window is not shown | OpenGL is used when the only GPU is a Qualcomm Adreno | Confirmed by the owner |
| #26 | Open/Save dialogs bring the first window forward | A dialog is parented to the first window only when that window asked | Confirmed by the owner |
| #27 | No sign of success after exporting; the window stays on the Export page | Returns to the document and shows a notice | Not confirmed |
| #28 | The ribbon's lists have no live preview | Preview for font, size, colours and styles on the Home tab | No; the PR was open when this was written |
| #29 | About names only the original project | This repository's links, a disclaimer, contributor and model added | No; the PR was open when this was written |

Design notes:

- **#25 is a workaround.** The cause in the DirectX 12 path on the Adreno driver is not known. A machine without OpenGL keeps DirectX 12.
- **#26 has a cost.** A dialog asked for from a second window is not modal to that window. Parenting it to the right window needs a per-document window handle, which is not available without `unsafe` code (forbidden in this workspace).
- **Automatic updates on macOS will be refused**, because the update library requires the original project's Apple signature.

## 11. CI and dependencies

| Event | Action |
|---|---|
| CI red in every workflow | The cause was Actions billing on a private repository; the repository was made public |
| Two old clippy errors in the Linux clipboard module | Fixed (PR #8) |
| The `harfrust` 0.15 and `skrifa` 0.49 bump (PR #18) left `main` unable to compile | Reverted (PR #23); porting `crates/fonts` to the new API has not been done |
| The `vello_cpu` 0.3 bump (PR #19) fails to compile | Closed; needs code changes |
| Stable Rust moved to 1.100; clippy rejects five loops in test code | The loops were rewritten (part of PR #24) |

## 12. What still depends on the original project

- The shared libraries in `storytold/craft-libs` (windows, updates, printing, i18n) and the original project's fork of `egui`.
- The shared CI and release workflows in `storytold/craft-common-actions`.
- The translation catalogs and language-pack downloads from `storytold/craft-i18n`.
- The website and Discord links in the About window, and the app details in the Windows installer.

## 13. Departures from the repository's inherited rules

`AGENTS.md` holds working rules inherited from the original project. Three things done here do not follow them, recorded so that the choice is a conscious one:

| Rule in `AGENTS.md` | What was done here |
|---|---|
| `contributors/contributors.json` is never edited by hand; names are not taken from git configuration | PR #29 adds rows to that file by hand and uses the name from the commits, at the owner's request |
| A pull request does not say an agent wrote it | Commits and pull requests here name Claude as co-author |
| Workflows call the shared workflows at `@main`; CI is not changed in a feature PR | Workflows are pinned to a commit hash (PR #6) and an `audit` workflow was added |

Those rules were written for the original project. This repository is developed on its own and its owner has chosen not to follow them, so `AGENTS.md` should be changed to describe how work is really done here.

## 14. Releases and installing

- There is no official release from this repository yet. Test builds for Windows ARM64 are made by the "Windows ARM64" workflow and downloaded from its artifact, which expires after 7 days.
- The installer is not signed, so Windows SmartScreen warns. Signing has been put off.
- The release workflow uses signing certificates this repository does not have; whether it runs without them is not known.

## 15. Work identified for later

| Work | Benefit |
|---|---|
| Make the per-page work after pagination (line index, headers and footers) incremental | Cuts the remaining 15 ms or so per keystroke |
| Stage 4 of incremental pagination | Inserted and removed paragraphs stop early |
| Port `crates/fonts` to `harfrust` 0.15 / `skrifa` 0.49, and rendering to `vello_cpu` 0.3 | The dependency updates that were held back can land |
| A streaming DOCX reader | No XML tree in memory |
| The second window hidden on the first run after installing | A guess: the app was started by the installer; not proven |
| Run the fuzz targets | They exist and have never been run |
| Audit `gridcraft` | Not started |

## 16. Pull requests

| PR | Title | State |
|---|---|---|
| #6 | Audit fixes: DOCX memory limit, OLE without a preview, confined MCP, dependency audit | Merged |
| #7 | Shared formatting properties | Merged |
| #8 | Two clippy errors in the Linux clipboard module | Merged |
| #9 | `rustix` 1.1.6 so the audit workflow passes | Merged |
| #10 | Per-keystroke work: relayout and status-bar counts | Merged |
| #11 | Layout memory −28% | Merged |
| #12 | Relayout per keystroke: style memo and fast hasher | Merged |
| #13 | DOCX reader: peak memory −36% to −60% | Merged |
| #14 | Incremental pagination, stages 0–1 | Merged |
| #15 | Incremental pagination, stage 2 | Merged |
| #16 | Incremental pagination, stage 3 | Merged |
| #23 | Revert the font bump (#18) | Merged |
| #24 | Updates: look at this repository's releases | Merged |
| #25 | OpenGL on Windows machines with an Adreno GPU | Merged |
| #26 | File dialogs do not bring the first window forward | Merged |
| #27 | Export: back to the document, with a notice | Merged |
| #28 | Ribbon: live preview on the Home tab | Open when this was written |
| #29 | About: this repository, its owner and Claude Fable 5.2 | Open when this was written |

Pull requests #17 to #22 are dependency updates from Dependabot: #17, #20, #21 and #22 were merged; #18 was merged and then reverted; #19 was closed.

## 17. The new name: WordKu (20 November 2026)

At the owner's request the app is called **WordKu**, and the repository is `andriyanto/wordku`
(GitHub redirects the old `andriyanto/wordcraft` address). WordKu is a separate app from WordCraft:
it installs beside it and does not share its settings.

| What | Before | Now |
|---|---|---|
| Name shown to people (title bar, menus, dialogs, About, written into documents as the application) | WordCraft | WordKu |
| Programs | `wordcraft`, `wordcraft-cli` (`.exe` on Windows) | `wordku`, `wordku-cli` |
| Release files | `wordcraft-<version>-…` | `wordku-<version>-…` (the update check looks for these) |
| Updates come from | `andriyanto/wordcraft` | `andriyanto/wordku` |
| Settings, recovery copies and logs | `WordCraft` / `wordcraft` folder, `wordcraft.log` | `WordKu` / `wordku` folder, `wordku.log` |
| Windows install folder | `Programs\ArtCraft\WordCraft` | `Programs\Produktivitas\WordKu` (Program Files for everyone) |
| Windows installer identity | WordCraft's `UpgradeCode`, publisher Learning Machines LLC | A new `UpgradeCode` and component GUIDs, publisher andriyanto |
| macOS | `WordCraft.app`, DMG volume `WordCraft` | `WordKu.app`, DMG volume `WordKu` |
| Linux package | `wordcraft` | `wordku` |
| App icon | WordCraft's | The owner's WordKu icon; its lettering is outlined DejaVu Sans Condensed Bold (Bitstream Vera licence, notice in `NOTICE`) |
| ArtCraft brand files (`docs/brand/`) | Present | Removed, as their terms ask of modified versions |

Kept as they were, on purpose: the package and crate names (`wordcraft`, `wordcraft-*`), the
environment variables (`WORDCRAFT_*`), the app id `ai.storyteller.wordcraft` (macOS bundle id,
Linux desktop and Flatpak id), and the markers WordCraft writes inside files. Changing those would
touch every build script for no visible gain, or make older files unrecognised.

The translation catalogs (`storytold/craft-i18n`) still say "WordCraft"; the interface looks a
sentence up under that name and shows WordKu in the result, so sentences that name the app stay
translated.

The release workflow the original project uses with signing certificates (`release.yml`) is not
used here; its FreeBSD step builds a package named after the app and was not adapted.

## 18. jiff instead of chrono; the update module is this repository's own (20 November 2026)

RustSec declared chrono unmaintained (RUSTSEC-2026-0543, every version, no fix) and names jiff
and time as replacements. At the owner's request WordKu now uses **jiff** for every date and time
conversion, and the rule in `AGENTS.md` says so.

- The calendar helpers (days since 1970 to a date, a date to days, days in a month) keep their
  400-year-cycle extension, so dates far outside jiff's years -9999..=9999 come out as before;
  their tests are unchanged. The local time zone (date fields, comment times) is jiff's system
  zone; where it can't be read, UTC, as before.
- The update check and its windows were craft-libs' `craft-update` (pinned to a commit in
  `storytold/craft-libs`). WordKu now keeps its own copy in `crates/update` (package
  `wordcraft-update`), taken from that commit (`1b34eba`, MIT OR Apache-2.0, notice in `NOTICE`)
  and changed here only to use jiff. It no longer follows craft-libs. The test that renders the
  dialogs to PNG (it needs a GPU renderer) was not copied.
- chrono is still in the lock file, only as a build-time dependency of the Windows printing
  helper (`winprint`, through craft-libs' `craft-print`, via `sigstore`): it runs while building,
  not inside WordKu. `.cargo/audit.toml` keeps RUSTSEC-2026-0543 ignored for that reason.
- jiff is licensed `Unlicense OR MIT`; WordKu uses it under MIT, which is on the allowlist (other
  dependencies by the same author, such as `memchr`, were already used that way).

## 19. Text on screen closer to Windows' own (22 November 2026)

Word draws its text through Windows (DirectWrite and ClearType); WordKu draws its own. Two
changes bring it closer, at the owner's request:

- **Interface font** (#65): the ribbon, menus and dialogs use the platform's interface font
  (Segoe UI on Windows, SF Pro on macOS, Noto Sans on Linux and the BSDs), with Inter behind it
  and in its place where the system font is missing. File › Options › General › Interface font
  (`ui.interfaceFont`) switches back to Inter. Page text on Windows is lightly hinted, as on Linux.
- **ClearType for page text**: with ClearType on in Windows (read from
  `HKCU\Control Panel\Desktop` at start), upright page text gets subpixel edges in the screen's
  stripe order. vello_cpu draws one coverage per pixel, so the page is drawn as always, once
  more without that text, and the text alone three times as wide as a coverage mask; each
  channel then takes its own stripe's coverage, smoothed with FreeType's default LCD filter
  (`crates/render/src/subpixel.rs`). That costs time where a page has text: a page full of
  12 pt text took 6 ms with grey edges and 19 ms with subpixel ones at 1.33 px per point (100 %
  zoom on a 100 % display), 7 and 30 ms at 2 px per point, on a two-core cloud machine; only at
  rest, as mid-zoom pages keep grey edges. The mask and the page without text are kept between
  renders on the thread (up to 48 MB), because a fresh buffer's memory being faulted in cost
  more than drawing into it.
- **ClearType for the interface**: the ribbon, menus and dialogs are drawn by egui, whose glyph
  atlas held one coverage per pixel and whose renderer blended with it alone. WordKu now keeps
  its own copies of egui's `epaint` and `egui-wgpu` in `vendor/egui` (the same commit as the
  rest of egui, `[patch]`ed in), with the changes listed in `vendor/egui/README.md`: glyphs with
  a coverage per colour stripe, and a renderer that blends each colour on its own through
  dual-source blending. It needs a graphics device with dual-source blending (DirectX 12 has
  it; OpenGL where the driver has `ARB_blend_func_extended`); without one the interface keeps
  grey edges. With it off, the interface is drawn exactly as before.
- Tests, the web app and exports never use either, and a page render or interface frame without
  them is unchanged pixel for pixel.

## 20. Ctrl+V pastes a copied picture or shape (14 December 2026)

A picture or shape copied alone has no text. Copy left the system clipboard's text empty (so
Paste wouldn't find the text copied before it, #2276), and the ribbon's Paste then pasted our
copy, but Ctrl+V did nothing: the desktop shell (egui-winit) turns Ctrl+V into a paste event
only when the clipboard holds some text, and never passes on the keys of a clipboard shortcut,
so WordKu was never told. Such a copy now leaves the object replacement character (U+FFFC,
Unicode's "an object is here") as the clipboard's text: Ctrl+V carries it, and Paste takes it
for our own copy while that copy is still the last one (`ui-egui/src/system_clipboard.rs`).
Pasted into another program, the copy is that one character.

## 21. Pictures copied into another document come along (14 December 2026)

A copy (`Fragment`) named its pictures only by their key in the document it came from
(`image1.png`), and the bytes stayed there. Pasted into another open document, a picture showed
nothing, or that document's own picture under the same key. A copy now carries the pictures it
shows (`Fragment::media`, sharing the bytes, in memory only): inline pictures, pictures in
drawings, members of groups and drawing canvases, and table cell backgrounds, also inside text
boxes. Inserting it into a document (`Document::insert_fragment`) first puts them in that
document's media: one already there with the same bytes keeps its key, another gets a new key
and the copy's objects follow it (`doc/src/edit/media.rs`). The copy's HTML and RTF now show its
pictures too.

## 22. Pictures and shapes copied into another WordKu (14 December 2026)

Two WordKu programs (two files opened from the file manager start two) share only the system
clipboard. A copy's HTML carries its pictures but not its shapes or text boxes, and a copy of a
picture or shape alone left only U+FFFC as text (section 20), which the other program dropped.
A copy holding pictures or shapes now also puts itself there whole, as a Word XML document (Flat
OPC, `docx::write_flat`), in a format of WordKu's own: Windows' registered format "WordKu
Document", macOS's `id.andriyanto.wordku.document`, Wayland's `application/x-wordku-document`
(`apps/wordcraft/src/clipboard.rs`). Paste, Merge Formatting and Paste Special (Formatted Text)
read it back through the DOCX reader, as a file from another program is read, and bring it in as
HTML is (`engine/src/cmd/paste.rs`, `copied_fragment`); it wins over the HTML, and our own copy
still wins over both while the clipboard holds it. A program whose own last copy was a picture
or shape pastes another program's newer one: the clipboard's copy is compared with its own
(`Session::clipboard_wordku`). On X11 a copy can't carry the format (arboard serves its own
targets only), so there the HTML carries the pictures alone. The Windows and macOS code has not
been built here (only Linux); the Printing workflow builds the app on both for a pull request.

## 23. Print in reverse order (17 December 2026)

File › Print has **Print in reverse order** (Word keeps it in Options › Advanced › Print): each
copy prints its last page first, so a printer that stacks its output face up leaves the first
page on top. On two sides, reversing the pages would put every back in front, so a two-sided job
(the printer's duplex set to long or short edge) and a booklet reverse whole sheets, each front
before its back, with a blank back for an odd last page (`pdf/src/imposition.rs`, `Reverse`).
Copies repeat the reversed copy. The print jobs' `reverse` and `duplex` params
(`engine/src/print.rs`), `docs/control-protocol.md`. The preview keeps document order. Not
saved with the document or the settings, like the other Print page choices.

## 24. A document mixing papers prints each on its own paper (17 December 2026)

A printer job takes one paper size and orientation for all its pages: on Windows the first
page's (craft-print turns the other pages a quarter turn and shrinks larger ones onto it), with
CUPS the first page's orientation and the tray's paper. A document mixing papers (A4 and A3,
portrait and landscape sections) printed everything on the first page's paper. Printing to a
printer now sends one job for each run of pages on one paper size and orientation
(`Session::print_job_parts`), each asking for its paper (`media`) and orientation, so the
printer takes A3 from the A3 tray; the next job is submitted only once the one before it has
reached the spooler (`printing::Queue`, `printing::advance`), so they print in page order.
Collated copies print the whole document once per copy; uncollated ones leave each job's copies
to the spooler; Print in reverse order prints the last run first. A job that fails, or Cancel,
stops the rest. A document on one paper, pages scaled to one paper and several pages per sheet
or a booklet stay one job, as before. Each run starts on a new sheet, so on two sides the last
page of one run and the first of the next don't share a sheet. Untested on a printer.

## 25. No black window at start (20 December 2026)

On Windows the window showed black for a moment as it opened, and again as it was maximized
(about 0.3 s in a screen recording on a Snapdragon X laptop, through OpenGL and DirectX 12 alike,
with the system's animation effects on or off). The black was eframe's default clear colour, a
near-black grey (the recording shows 6 of 255 where eframe's default is 8), on frames that
reached the screen before one covering the whole window: WordKu's first frames were drawn within
0.25 s. The window is now cleared to the interface's own background (`clear_color` in
`apps/wordcraft/src/main.rs`, the theme's panel colour), so it opens in that colour. The log
records the first frames, their window size and visibility, and whether the window was
maximized, shrunk or moved at start.

## 26. Formulas, part 1: the calculation (20 December 2026)

A first step towards formulas (plan: [`formula-roadmap.md`](formula-roadmap.md)): equations WordKu calculates in the manner of a worksheet, to be
inserted with Insert › Formula beside Insert › Equation. This part is the calculation alone
(`doc/src/math_calc.rs`); the button, the formula object, saving and recalculating the
document come next. A formula defines a variable (`x := 5`, `y := 2·x + 1`, also `≔`) or shows a
value (`y =`), whose result is written after the `=`, replacing what was there; a definition can
show its value too (`A := 3·r² =`). Formulas are calculated in order, each seeing the variables
defined above it. They hold decimal numbers in the region's decimal separator, variables (a
letter then letters and digits, as one name; `F₁` and `F_1` alike), `+ − · × / ÷`, powers,
fractions, roots and parentheses; a number before a name, a parenthesis or a structure
multiplies it (`2x`). Results show up to three decimals without trailing zeros, and very large
or small ones as powers of ten. Undefined variables, division by zero and results that aren't
numbers are errors, which keep the result written before. Units are not part of it yet; a value
is a struct so they can be added.

## 27. Formulas, part 2: the formula block (20 December 2026)

Insert › Formula, beside Equation (`insert.formula`), puts a formula in a paragraph of its own
at the caret, in the body only (tables included; the button is off in headers, footers, text
boxes and notes), and edits it with the equation editor. A formula is a display equation marked
`Math::formula`; consecutive formula paragraphs in one container are one block. Enter in a
formula starts the block's next line (a formula paragraph below it); Enter on an empty last
line leaves the block and that line becomes an empty paragraph, as Enter does on an empty list
item; Up and Down move between the lines, and Down from the last line leaves the block (to the
next paragraph, or a new one). Typing `:=` in a formula gives `≔`. A formula aligns with its paragraph, at the left unless the
paragraph or its style says otherwise (`layout/src/para/paragraph.rs`); Equation › Justification
on a formula sets the paragraph's alignment. An equation keeps its own `m:jc`. While the caret is in a block
the whole block is shaded, a little darker on a light page and a little lighter on a dark one
(View › Switch Modes); out of it the block has the page's colour. Formulas aren't calculated yet,
and are saved as ordinary equations until part 3. Plan: [`formula-roadmap.md`](formula-roadmap.md).

## 28. Formulas, part 3: saving and opening (20 December 2026)

A formula is written to DOCX as an ordinary display equation (`m:oMathPara`) between the start
and end of a hidden bookmark, `_WordKuFormula1`, `_WordKuFormula2`… (`write/story/object.rs`),
with its paragraph's alignment as its `m:jc`. Reading, a display equation between such a
bookmark's start and end in its paragraph is a formula, and the bookmark is dropped
(`read/story/blocks.rs`, `formula_mark`); one between paragraphs is dropped too. A bookmark rather
than the content control first planned: the equation stays where every reader expects it, Word
keeps hidden bookmarks, and a reader that drops bookmarks loses the mark, not the equation. A copy
holding a formula goes to another WordKu as a document, as pictures and shapes do (§22). A formula
pasted outside the body is an equation there. Not checked against Microsoft Word, which isn't
available here (nor LibreOffice Math).

## 29. Formulas, part 4: calculating (20 December 2026)

Formulas are calculated (`math_calc`, §26) top to bottom through the body, tables included
(`formula::recalculate`), in the region's decimal separator, and each result that changed is
written after its `=`. That happens when a formula line is finished: Enter in a formula, or
leaving the line for another line, the text or nothing (a click elsewhere, Escape, Up, Down),
which `Session::run` notices (`calculate_formulas_after`). Enter's results are part of its undo
step; leaving a line is no edit, so its results get a step of their own ("Calculate Formulas"),
and none when nothing changed. A command outside the formulas that changes which formulas there
are (a deletion, a cut, a paste) calculates too; Undo and Redo don't (they put back results with
their edits). Opening a document and changing the region calculate as well; an opened document
stays unchanged until saved. At most 10,000 formula lines are calculated. In a formula a comma or
point between digits is set as part of the number (`2,5`, not `2, 5`; `layout/src/math/nodes.rs`);
in an equation it stays punctuation.

## 30. Formulas, part 5: marking what is wrong (20 December 2026)

Each calculation (§29) keeps what it found wrong with each formula line (`Session::formula_issues`,
with the line's text then): an error (no value: incomplete, undefined variable, division by zero,
not a number) or a warning (`math_calc::CalcWarning`: a name like `ab` that is also a product of
defined variables, or a variable defined again with another value). An undefined `ab` whose
letters are defined suggests `a·b`. The canvas marks those lines still as they were then, not the
one being edited, struck through the middle of the equation, red for an error and orange for a
warning, and shows the message in a tooltip (`paint_formula_marks`); on screen only. Undo and
Redo work the marks out again without writing results. `formula.info` gives the formula at the
caret and its issue. The messages are English for now. An empty formula line (one left behind in
a block when the caret jumps away) is not marked (PR #89).

## 31. Formulas, part 6: functions, calculus and the function picker (20 December 2026)

`math_calc` now calculates built-in functions (a `FUNCTIONS` table with each one's category and
arity: exponentials and logarithms, roots, trigonometric, inverse and hyperbolic functions,
rounding, `min`/`max`, combinations, permutations and `n!`), the constants `π` and `e`, angles in
degrees by default (`CalcOptions::degrees`; `rad` and `°` mark a term), functions the document
defines (`f(x) := …`, several parameters separated by `;`, or `,` with a decimal point), definite
integrals (adaptive Simpson), sums and products over an integer range, and the derivative at a
variable's value (a five-point difference). Names the editor splits (`a` + `sin`) are joined back,
and a differential typed together with the integrand (`xdx`) is found. Work per formula is bounded
(`MAX_WORK`, `MAX_TERMS`, `MAX_NESTING`), so nested calculus or a function calling itself ends in
an error rather than a hang. A function's definition has no value of its own.

While the caret is in a formula block, a function picker stands to the right of the line being
edited (`ui-egui/src/formula_picker.rs`): categories on the left, their entries on the right
(`formula::PICKER`, linear templates with empty slots, inserted with `equation.insertStructure`),
an example on hover, and the document's own functions (`Session::formula_functions`). ✕ hides it
until the caret leaves the block.

## 32. Formulas, part 7: the Formula pane (20 December 2026)

`math_calc::Outcome::uses` lists the variables a formula reads (not a function's parameters, the
functions it calls, or the variable a sum or an integral runs over). Each calculation keeps, per
line, the variable it defines, its value and what it reads (`FormulaLine`).
`Session::formula_overview` groups the document's formula lines into blocks and lists the
variables with their definitions, how many lines read them and whether one reads a variable above
its first definition; `formula.goto` edits a formula line by its number.

The Formula pane (`ui-egui/src/formula_pane.rs`, docked right) shows them in two tabs, Blocks and
Variables. It opens while the caret is in a formula block and closes when the caret leaves; ✕
hides it until the caret leaves that block, and View › Show › Formula Pane (`view.formulaPane`)
keeps it open.

## 33. Formulas, part 8: units (20 December 2026)

A unit in a formula is an upright, literal math run (`m:sty p` and `m:lit` in DOCX) that the
formula picker's Units tab inserts (`formula.insertUnit`); a letter typed stays a variable.
`wordcraft_doc::math_units` lists the units (SI with prefixes, and kgf and tf), their kinds as
powers of the SI base units, and how they combine and are written. A formula's value
(`math_calc::Value`) keeps its number in SI and the units it is written in: products and quotients
join units and cancel units of one kind (`kN·m / mm` is `kN`), sums need one kind and keep the
first term's unit, a plain number added to a unit is an error, and `exp`, `ln`, `log` and the
trigonometric functions take plain numbers. Temperatures (°C, K) are absolute until subtracted; a
product reads them as differences, and two temperatures added are a warning. A percentage times
anything else is a plain number.

The result is written with its unit, after a thin space. `formula.resultUnit` shows it in another
unit of its kind: the unit run then starts with an invisible word joiner (U+2060), which marks it
as chosen, so it stays through recalculation and DOCX; `"auto"` removes the choice. With the caret
in a result that has a unit, the picker opens its Result Unit list.

## 34. Formulas, part 9: result settings (20 December 2026)

`CalcOptions` gained `notation` (automatic, scientific, engineering) and `thousands` (grouped as
the region writes them: `.` beside a decimal comma, `,` beside a point); `calculate_each` gives
each formula its own options. The document's settings (decimals, notation, thousands; by default
3, automatic, grouped) are the document property `WordKuFormula`
(`digits=3;notation=auto;thousands=1`), changed with `formula.settings` and shown in the Formula
pane's Settings tab. A formula's own decimals and notation (`Math::format`, `formula.format`, the
picker's Result tab) are written after its bookmark's number (`_WordKuFormula4_D2_NE`) and read
back from it.

## 35. Headers and footers per section (20 December 2026)

A section after the first shows the header (and footer) of the section before it until it has
its own, as in Word, but nothing let a section have its own: the only command,
`layout.linkToPrevious`, always linked, so changing the footer on a later section's page changed
every earlier page's. `layout.linkToPrevious` now toggles (or takes `value`): off gives the
section its own header or footer for the slot the page uses (first page, even page or default),
starting as a copy of the one it showed, and the caret goes on in it; on drops the section's own
and shows the previous section's again. `insert::hf_linked` says which it is.

While a header or footer is edited, the ribbon shows a contextual **Header & Footer** tab (it was
listed in `docs/ui-parity.md` but not drawn): Header, Footer and Page Number; Date & Time;
Previous, Next and **Link to Previous**; Different First Page and Different Odd & Even Pages; the
distances from the page edges; Close Header and Footer. A section that shows the previous
section's header or footer is labelled "Same as Previous" on the page.

Commands that work on "the section" while a header or footer is edited
(`page::section_index_of_focus`: Different First Page, Position, Page Number format) now use the
section of the page being edited, not the first section naming the part, which was the earlier
section for an inherited header.

## 36. Multilevel List on headings (20 December 2026)

Home › Multilevel List (the button, and `1. 1.1. 1.1.1.` / `I. A. 1. a.`) numbered selected
headings as an ordinary list: Heading 2 got the next number at the first level (`2.` instead of
`1.1`), and headings typed later had no number. On a selection of headings only (Heading 1–9),
it now links the list to the heading styles, as the gallery's heading presets do
(`list.multilevelPreset`), so each heading is numbered at its own level and later ones are
numbered too. Body text keeps the list of its own. This follows a user's report; it was not
compared with Microsoft Word.

## 37. Formulas: calculus from the picker (21 December 2026)

The picker's integral, sum and product could not be filled in as inserted. The integral's
template, `∫_⬚^⬚▒〖⬚ dx〗`, lost its integrand slot (the body held only `dx`, so Tab never reached
it, and what was typed went after `dx`); the sum's `∑_(i=⬚)^⬚▒⬚` lost its lower limit (the caret
went to the upper limit first, and the start typed there). The templates are now
`∫_⬚^⬚▒⬚ dx` and `∑_(i=1)^⬚▒⬚` / `∏_(k=1)^⬚▒⬚`, every slot empty, in Tab order. The calculator
reads an integral's differential after it (`∫₀² x² dx`) or before its integrand (`∫₀² dx x²`) as
well as at the end of its body, and an `=` typed in the last slot of a sum, product or integral at
the end of a formula is moved after it (`math_calc::hoist_result_sign`), where it shows the result.

The same held for the other picker functions. An `=` typed before leaving the last slot stayed in
it (`sin(30=)`, `2^(3=)`, `√(16=)`), so the formula had no `=` of its own; `hoist_result_sign` now
moves it out of the last slot of any structure at the end of a formula, a factorial sign after it
staying in place. The two-argument templates (`log(⬚;⬚)`, `round`, `mod`, `min`, `max`,
`arctan(y; x)`, `C`, `P`) lost both slots, because empty places beside a `;` are not slots; they
are now `log(⬚│⬚)` and so on, one slot per argument. `⬚!` became `〖⬚〗!` and `d/dx ⬚` became
`d/dx (⬚)` for the same reason, and a fraction followed by a bracket or a letter is written with a
space after it in linear form (`d/dx (x^3)`), so it reads back with the same denominator.

The `│` between such arguments is drawn as the separator the region types (`log(8; 2)` with a
decimal comma, `log(8, 2)` with a decimal point), not `|`: a formula's brackets get that separator
when a structure is inserted and again whenever the line is built up from its linear text, which
writes every separator as `│` (`formula::argument_separators`).


## 38. Canvas, part 1: a drawing block on millimetre paper (21 December 2026)

**Insert › Canvas** (`insert.canvasBlock`) puts a canvas for sketches and diagrams in the text:
a Drawing Canvas as wide as the section's text, 60 mm tall, alone in its paragraph, with a
caption below it, centred: the label ("Gambar" where the region is Indonesian, else "Figure")
and a `SEQ` number, made by the same code as References › Insert Caption, so the numbers follow
the document's order and Table of Figures and cross-references find them. The caption is
ordinary text: a description is typed after the number ("Gambar 3 – Denah balok").

The canvas is an ordinary `wpc:wpc` with one addition, its millimetre paper
(`CanvasStyle::grid`, a `CanvasGrid` of step, show and snap). The paper is drawn only on screen
(`DisplayOptions::placeholders`), inside the canvas's clip and behind its members: a line every
step (1 mm by default), stronger ones every 5 and 10 steps, at most 2000 lines each way. Printed,
exported to PDF, or opened in Word, the canvas is a plain canvas. In DOCX the paper rides in our
`wpc:extLst` extension `urn:wordku:canvas-grid` as `<wku:grid step show snap/>`, beside the
turn's extension; a hostile step is clamped to 0.5–10 mm.

While a canvas is selected (or a member of it) the contextual **Canvas** tab comes up, and goes
away when the selection leaves it: Shapes (the shape gallery), Lines (lines, arrows and
connectors), Text Box, Grid (Show Grid, Snap to Grid, Grid Step: `canvas.grid`) and Size (its
height in millimetres). A shape drawn on the canvas goes where it was drawn, its corners on the
lines when the paper snaps (`canvas::add_member_at`); one inserted without a place is centred, on
the lines too. The canvas isn't moved or turned with the mouse, and it shows one handle, in the
middle of its bottom edge, which makes it taller or shorter; its drawing keeps its place and size.

A canvas goes in the body, not in a table, header, footer or text box. Labels on shapes,
dimension lines, the civil-engineering shapes and the Canvas pane are the next parts
([`canvas-roadmap.md`](canvas-roadmap.md)).

Snap points (21 December 2026). Where a canvas snaps is its own setting, apart from the paper's
step: every 1, 5 or 10 mm (`CanvasGrid::snap_step`, `canvas.grid` `snapStep`, Canvas › Grid ›
Snap Every; 0.5–50 mm, written as `snapStep` in the extension). While it snaps, each snap point is
drawn as a dot over the lines, on screen only (at most 100 000 dots a canvas). A member moved
or resized on the canvas (`arrange.bounds` with a member picked) lands on the points
(`canvas::snap_frame`): moved, its top-left corner goes to the nearest point and it keeps its size;
resized, each edge that moved goes to the nearest point. Dragging shows the frame on the points as
it goes, so it lands where it is shown. Nudging with the arrow keys still moves by its usual step.

Close snap points (1 mm) are drawn as smaller, fainter dots than far ones, so the paper stays
readable.

Shape labels (21 December 2026). **Canvas › Label** (`canvas.label`) gives the shape picked in a
canvas a label: a text box of its own in the same canvas, with no fill or outline, that names its
shape (`ShapeExtra::label_of`, the shape's drawing id, given one if it has none) and where it sits
(`ShapeExtra::label_pos`: on the shape, above, below, left or right of it). Every change to a
canvas's members puts each label back by its shape (`canvas::label::place_labels`, called from
`edit_canvas`): moved or resized, the shape takes its label along; deleted, its label and the
label's text go too. A label is one line high (6 mm), as wide as its shape above, below or on it
(at least 30 mm) and 30 mm wide beside it, 1 mm from the shape, its text centred, or aligned
toward the shape when beside it. An empty text takes the label away. In DOCX the label is an
ordinary text box named "Shape Label <id> <position>", which reading makes a label again, its
shape keeping its drawing id; Word shows the text where it was. A connector's label (on its
middle, "Connector Label <id>") is unchanged.

Arrange in a canvas (21 December 2026). A Shift+click on another member of the canvas whose
member is picked picks it too, or takes it out (`select.member` with `add`; `CanvasMember::also`,
`canvas::picked_members`); the members picked along with the first are outlined. **Canvas ›
Arrange** acts on the picked shapes (labels never: they follow their shapes):
`canvas.align` lines them up left, centre, right, top, middle or bottom along the box around
them, or one shape alone along the canvas; `canvas.distribute` spaces three or more evenly
between the outermost two, across or down; `canvas.order` brings them in front of the others or
sends them behind, all the way or one step, keeps the labels in front of every shape, and keeps
the same shapes picked where they now are. Grouping shapes inside a canvas is left out: a group
in a canvas can't yet be picked, labelled or moved on its own.

Dimension lines (21 December 2026). **Canvas › Dimension** draws a dimension line on a canvas:
pick Arrow, Tick or Dot Ends, drag from one end of the measure to the other, and type the measure
in Label. `canvas.dimension` puts its ends on the snap points and makes it straight across or
down when it was drawn within 2 mm of that; its measure becomes its label (above it, or on the
left of an upright one). It is a freeform (`ShapeExtra::dimension`, a `DimEnd`) whose geometry
is made by `canvas::dimension::geometry`: the line, a 3 mm bar across each end, and the ends
(a filled 2.5 mm arrowhead, a 45° tick, or a filled dot). The line runs between two corners of
the frame inset by 2 mm (room for the ends), top-left to bottom-right or, flipped, bottom-left
to top-right. Whenever the canvas's members change, each dimension line's geometry is made
again for its frame (`refresh`, from `edit_canvas`), so its ends keep their size when it is
made longer; moved or resized, its ends rather than its frame go to the snap points. With a
dimension line picked, Dimension changes its ends. In DOCX it is an ordinary freeform
(`a:custGeom`) named "Dimension <ends>", which Word draws as it is and reading makes a
dimension line again.

Civil-engineering symbols, part 1 (21 December 2026). **Canvas › Civil Engineering ›
Symbols** places the symbols of `docs/canvas-symbols.md` groups A–D: supports (pin, roller,
fixed, internal hinge, spring), members (beam, column, Pratt truss), loads (point, uniform,
triangular, trapezoidal, moment) and hatching (ground, soil). Pick one in the gallery (its tile
drawn from its own geometry), then click on the canvas to put its anchor there at its usual size,
or drag to draw it over a box (`canvas.symbol`). The anchor is the point that matters: a
support's joint, a member's end, a load's point of action, a hatch's corner; it goes onto the snap
points when the symbol is placed or moved (`symbol::snapped_move`, mirrored with the symbol).
Loads get their usual label (P, q, M). Each symbol is a freeform (`ShapeExtra::symbol`, a
`SymbolKind`) whose geometry `canvas::symbol::geometry` makes for its frame, again whenever the
canvas's members change: a longer truss gets more panels and a wider load more arrows, while the
hatching, wheels and arrowheads keep their size. Outlines are open paths that come back to their
start, so only arrowheads and joints are filled. Rotate 90° and Flip in the same group turn and
mirror the picked symbol. In DOCX a symbol is a freeform named "Symbol <code>", which Word draws
as it is and reading makes the same symbol again.

Civil-engineering symbols, part 2 (21 December 2026). The gallery gains groups E and F of
`docs/canvas-symbols.md`: a grid axis (a chain line with a bubble whose name is its label,
centred in the bubble however the axis is turned or flipped), a centre line (labelled CL), and
sections: rectangle, steel I/WF, channel, angle and pipe (filled; the pipe a single ring
outline), a reinforced section (the concrete outline, a stirrup with a 135° hook at the cover,
and bars along the top and the bottom), a single bar and a stirrup. A section's anchor is its
centre. **Canvas › Section**, shown while a section is picked, sets the sizes its frame doesn't
give, in millimetres on the page (`canvas.section`): the web and flange of an I or a channel, the
wall of an angle or a pipe, and the cover, bar diameter and bars along the top and the bottom of
a reinforced section (at most 20 in a row). They are kept in `ShapeExtra::symbol_params` (boxed,
only the ones changed from the usual) and, in DOCX, after the code in the shape's name
("Symbol section.i t1=3 t2=4"), clamped to 0.1–100 mm when read.

Canvas pane (21 December 2026). **View › Show › Canvas Pane** (`view.canvasPane`) opens a pane on
the right, as the Formula pane does: it opens by itself while a canvas (or a shape on one) is
selected and closes when the selection leaves it; the View check box keeps it open, and closing it
while it opened by itself hides it until another canvas is selected. Its tabs:
**Canvases** lists the document's canvases by their captions as they show ("Gambar 2 – Denah",
`canvas::canvases`) with their pages, and a click selects one (`canvas.goto`); **Shapes** lists the
members of the selected canvas (labels apart) by what they are and their labels, and a click picks
one, Shift+click one more; **Grid** sets the paper and the snap points (`canvas.grid`). A canvas
inserted at the end of the document now gets a plain paragraph after its caption, so writing goes
on in the text rather than in the caption.

Open channels (21 December 2026). The gallery gains **Open Channels** (`docs/canvas-symbols.md`,
group G) for sketches in hydrology and hydraulics: rectangular, trapezoidal, triangular,
compound (a main channel between two flood plains), parabolic channels and a culvert, and a
water-level mark. A channel's bed is a line with short 45° soil strokes on its outer side
(`Pen::soil_along`), and its water is a surface line across it where the level meets the bed
(`crossing`) with the ▽ mark over its middle and two short lines under it. Its anchor is its
invert. **Canvas › Channel** (the Section group, named for what is picked) sets the water depth in
percent of the channel's depth and, for trapezoidal and compound channels, the side slope 1 : m
(`canvas.section` `water`, `slope`; kept as `water=` and `slope=` in the DOCX shape name, clamped to
0–100 % and 1 : 0 to 1 : 10).

## 39. The user name follows the computer's (22 December 2026)

The user name that comments and tracked changes are recorded under, and whose initials show in
the title bar, was "WordKu User" (WU) until the person typed their own in File › Options ›
General. The desktop app now starts with the name of the person signed in to the computer
(`apps/wordcraft/src/user_name.rs`):

- Windows: the account's display name from the sign-in screen
  (`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI`,
  `LastLoggedOnDisplayName`), taken only when that screen's last account
  (`LastLoggedOnSAMUser`) is the one running WordKu, so a shared computer never gives someone
  else's name; otherwise the account name (`USERNAME`).
- macOS: the account's full name (`id -F`), otherwise `USER`.
- Linux and the BSDs: the full name in the account's `/etc/passwd` entry, otherwise `USER` or
  `LOGNAME`.

A name typed in File › Options still wins and is saved as before, and a name cleared on purpose
stays cleared. Earlier versions saved the built-in name with the preferences, so a saved
"WordKu User" is replaced too. Runs without preferences (`WORDCRAFT_NO_PREFS`) and the CLI, MCP
server and web build keep "WordKu User" (`Session::DEFAULT_AUTHOR`).

## 40. Formulas: equations solved for a variable (22 December 2026)

A formula line can be an equation: `Va − Vb ⩵ 0`, typed `==`. It defines nothing. When a formula
below reads a name that nothing above defines, the equations above are solved for it with the
variables as they are at that formula, so the equation may come before `Va := 15`
(`crates/doc/src/math_calc/solve.rs`).

- **Which equations.** Those that share unknowns with the one wanted, directly or through others.
  Equations with one unknown go first, one after another; the rest is a system, from which the
  unknowns with too few equations are left out (each unknown is paired with an equation).
- **One unknown.** A straight line is solved directly. Otherwise roots are looked for by sign
  changes and touching points between 10⁻⁹ and 10¹² on both sides of zero. The smallest positive
  one is used, and `CalcWarning::Several` names others.
- **Several unknowns.** Newton's method with numerical slopes and full pivoting; linear systems
  take one step. Systems that aren't linear are tried from eight starting points, so a solution
  can be missed.
- **Units.** Each unknown first gets a unit of its own that isn't known; every addition or
  comparison that needs one kind of unit then says what one of them is (`CalcError::UnitRelation`,
  which never leaves the solver).
- **Limits.** 1,000 equations in a document, 100 connected unknowns, and a cap on the work of one
  solution and of all in a document. Solutions are kept until the next definition or equation.
- An equation whose variables are all defined is checked: a warning when its sides differ.
- `⩵` is an ordinary character in the equation, in the DOCX file too, so Word shows it (not tested
  with Word itself). Where no installed font has it, WordKu draws a bold `=`.
- The Formula pane's Variables tab lists solved variables ("Solved in block n"), and the function
  picker has a category Equations.

## 41. A blue icon, and one for documents (22 December 2026)

The app icon keeps its shape and changes colour: a sky-blue tile (`#59A1EF`, was brick red), a
white W (was emerald) and blue lettering (`#1D5CA8`). The macOS DMG background and the update
window's accent follow.

Files that open in WordKu now have an icon of their own in Explorer: the app icon on a sheet of
paper with a folded corner (`assets/app-icon/wordku-document.svg`; up to 32 px
`wordku-document-small.svg`, a W alone). It is the second icon in `wordku.exe`
(`apps/wordcraft/build.rs`), and the installer's file types name it (`IconIndex="1"` in
`packaging/windows/wordcraft.wxs`). Explorer shows it for a type once WordKu is that type's
default app; the installer still never makes itself the default. macOS and Linux keep their
systems' document icons.

## 42. Blue window headers in the light theme, and Export (22 December 2026)

In the light theme every window's header is the icon's blue (`theme::ICON_BLUE`, `#59A1EF`): the
main window's title bar, the bar of Full Screen View, the dialogs, the file browser, the Read Aloud
player, Colors, Zotero's alerts, Add a language and the update cards. What is drawn on it takes its
colours from `Tokens::on_header`: dark blue text, since white on this blue is only 2.7:1. The
dark theme is unchanged, and so are the side panes, docked or floating.

egui draws a front window's title with colours from the context's style, so
`window_close::show_window` sets them while the title is drawn and gives the window's contents the
style back.

On Windows 11 the caption the system draws above the title bar follows
(`apps/wordcraft/src/caption.rs`). A second document window that is already open when the theme
changes keeps its caption's colour until it is opened again: eframe hands out only the first window.

The button at the right of the tab strip that opened File ▸ Export was called Share. It is now
called Export and drawn like Comments beside it.

## 43. Rename Document shows the folder (22 December 2026)

The dialog a click on the title opens has the full address of the file's folder above the name,
wrapped when it is long and selectable for copying. A document without a file says "Not saved".

## 44. The main window's title row is grey again (22 December 2026)

Section 42 coloured both the caption the system draws and the row under it (AutoSave, the Quick
Access Toolbar, the document's name, Search and the account). Only the caption is blue now; the row
and the bar of Full Screen View have their grey back (`Tokens::title_bar`, apart from
`Tokens::header`). On macOS the row is the window's title bar, so there it stays blue. Dialogs keep
their blue headers.

## 45. Gill Sans is drawn in Gill Sans MT (23 December 2026)

A document made on a Mac asks for Gill Sans, which Windows doesn't have; Microsoft Office installs
the same design as Gill Sans MT. A missing Gill Sans (or Gill Sans MT, or Gill Sans Nova) is now
drawn in whichever of the three is installed before any other sans font
(`crates/fonts/src/word.rs`). They aren't treated as metric twins, since their widths haven't been
compared: the status bar still lists the font, now as shown in Gill Sans MT.
## 46. Ribbon tabs while editing a header with two windows open (23 December 2026)

With a second window open, a click on Insert, Home or another tab while editing a header or
footer did nothing: the Header & Footer tab came straight back. The tab to go back to when the
header closes was kept once for all windows, so the window not in its header forgot it on every
frame and the other one took its tab again. It is kept per window now (`ribbon::show`), and so is
the one for the Canvas tab.

## 47. The cover page fits its page and has no header or page number (23 December 2026)

Insert › Cover Page used fixed empty lines, so on smaller paper or wider margins it ran onto a
second page, and it showed the document's header, footer and page number. It is now a section of
its own at the start (`crates/engine/src/cmd/insert/cover.rs`): the first section's paper and
margins, no header or footer, its title and author spaced down the page by shares of the text
height and brought closer, then the title made smaller, until it fits on one page. The text after
it starts on the next page, numbered 1.

The cover is marked as Word marks its own, a "Cover Pages" building-block content control around
its paragraphs, so it is found again after saving (`cover_end`). A document that has one can't
take another: Insert › Cover Page is greyed out. Its page takes no header or footer: going into one there is refused, one inserted with the caret on the
cover goes on the text's pages, and one made from a later page goes in the first section after the
cover.

## 48. Blank pages before the text (23 December 2026)

Insert › Blank Page used to put two page breaks at the caret. It now adds an empty page before the
document's text, after the cover if there is one (at the top without), and after the blank pages
already there, as many as wanted. Like the cover, each is a section of its own with the text's
paper and margins, no header, footer or page number, marked by a building-block content control
(gallery "Blank Pages") so it is found again after saving (`front_pages`). The text after them is
still numbered from 1, and its pages keep their headers; one asked for on a blank page goes there.

## 49. Cover and blank pages: their own text only, one page each, no margins; wrapping keeps a picture in place (23 December 2026)

- A canvas (Insert › Canvas and Drawing Canvas), a formula and a caption can't go on the cover or
  a blank page (`front_page_off`): they are numbered and listed in the tables of contents and
  figures.
- Text that runs past the bottom of the cover or a blank page (Enter, typing, a paste) goes on to
  the next page instead of making a second cover page: after every edit the page's end (its section
  break and the end of its mark) moves up to the last paragraph that fits, and a paragraph that
  runs past the page is split where it ends (`keep_front_pages_whole`, run from `Session::run`).
  When the next page is a blank page, its mark moves up with the text, so it stays one.
- The cover and blank pages have no margins (top, bottom, left and right are 0).
- Wrap Text: an In Line with Text picture or shape made Behind Text, In Front of Text or any other
  floating wrap stays where it was drawn, as in Word, in one undo step (`objects::arrange::wrap`);
  it used to jump to the top left of its paragraph. Bring Forward and Send Backward do the same.

## 50. In Front of Text covers the text below it; a shape drawn on a blank page keeps it one (23 December 2026)

- A picture or shape set to In Front of Text (or another wrap that floats above the text) is now
  drawn after all the text on its page, as in Word. It was drawn right after the paragraph it is
  anchored to, so the paragraphs below that one were drawn over it, also after it was dragged.
  Behind Text objects stay under all the text. The order is changed on each finished page
  (`floats::raise_front_floats`, called from `pass.rs`), so where the text goes is not changed.
- A shape drawn on a blank page or the cover is anchored at the start of the page's paragraph,
  before the page's mark. The page was then no longer found as a blank page, so a canvas, a
  formula and a caption could be inserted there, and its text could run on to a copy of it. The
  mark is now found anywhere in the page's first paragraph (`cover::front_mark_at`).

## 51. The craft-libs and winprint crates are kept in this repository (23 December 2026)

- WordKu took thirteen crates from `storytold/craft-libs` (proofing, the font store and catalog,
  PDF writing with its patched krilla, printing, the interface helpers, the web host messages)
  and two from `storytold/winprint.rs` over git, each at a pinned commit. They are now copies in
  `vendor/craft-libs` and `vendor/winprint.rs`, taken from those same commits, so a build no
  longer needs those repositories. Their licences (MIT OR Apache-2.0; winprint BSD-3-Clause) are
  in the allowlist and are kept with them; where each came from is in the folders' README.
- The source is unchanged, so the build is the same: `Cargo.lock` keeps every version and only
  loses the git sources. Tests, examples and benchmarks are left out (some carry font files).
- The PDF writer's four ICC colour profiles (CC0-1.0) are now files of this repository, so they
  have rows in `ATTRIBUTION.md`.
- Still fetched from storytold: the egui and winit forks, the CI workflows
  (`craft-common-actions`), the bundled fonts (`craft-fonts`) and the language data
  (`craft-i18n`).

## 52. The egui and winit forks are kept in this repository (23 December 2026)

- The egui crates WordKu took from `storytold/egui` over git are now copies in `vendor/egui`
  (`egui`, `eframe`, `egui-winit`, `egui_glow`, next to the `epaint` and `egui-wgpu` already
  there), and winit from `storytold/winit` is in `vendor/winit`, all from the same commits as
  before. Their licences (MIT OR Apache-2.0; winit Apache-2.0) are kept with them.
- `ecolor`, `emath`, `epaint_default_fonts`, `egui_extras` and `egui_kittest` were the same in the
  fork as their crates.io 0.37.0 releases, so they now come from crates.io (no font files enter
  this repository). Three patch entries that nothing used are gone.
- The source is unchanged. eframe's default window icon is now a file of this repository, so it
  has a row in `ATTRIBUTION.md`.
- No Rust code is fetched from storytold any more. Still fetched: the CI workflows, the bundled
  fonts and the language data.

## 53. CI of this repository's own: the gate and the Windows ARM64 build (23 December 2026)

- The gate (`ci.yml` → `gate.yml`) and the Windows ARM64 build (`windows-arm64.yml`) no longer
  call `storytold/craft-common-actions`. That repository has no licence, so nothing was copied
  from it; the workflows are written here from scratch and do the same jobs: the gate runs
  `cargo xtask ci` on Ubuntu 24.04 with craft-i18n and craft-fonts checked out, and checks that
  `Cargo.lock` is unchanged; the ARM64 job builds the MSI with `packaging/windows/package.ps1` on
  an x64 runner, then installs it for the current user on a Windows 11 ARM64 runner, checks that
  `wordku.exe` and `wordku-cli.exe` are ARM64 programs, runs `wordku-cli commands` and uninstalls.
- The gate's check keeps its name, `gate / gate (ubuntu-24.04)`, which the branch ruleset of
  `main` requires.
- Still calling craft-common-actions: the release workflows, FreeBSD, Nix, packaging lint,
  SonarCloud and the printing checks (see §54).

## 54. No FreeBSD, Nix or SonarCloud workflows; packaging lint and printing written here (23 December 2026)

- The FreeBSD, Nix and SonarCloud workflows are gone, at the owner's decision (with
  `sonar-project.properties`); the Nix one had no `flake.nix` to check. `packaging/freebsd`
  stays, but no CI job builds on FreeBSD.
- `packaging-lint.yml` no longer calls craft-common-actions: it runs actionlint, parses the
  PowerShell scripts, and `.github/scripts/packaging-lint.sh` runs shellcheck, checks the XML
  files, the installer source's icons and GUIDs, the desktop entry, the AppStream metadata and
  the two Flatpak manifests.
- `printing.yml` checks out craft-i18n and craft-fonts itself.
- Only the release workflows (`release.yml`, `release-unsigned.yml`) still call
  craft-common-actions.

## 55. Releases in their own repository, andriyanto/wordku-release (23 December 2026)

- Releases are built and published in
  [andriyanto/wordku-release](https://github.com/andriyanto/wordku-release), apart from the
  source, so its release page holds the installers and notes only. Its workflow, written there
  from scratch, builds a chosen commit of this repository, unsigned, for the same platforms as
  before and leaves a draft for the owner to publish (`docs/releasing.md`).
- `release.yml` (the original project's signed release, which needed its secrets and could not
  run here) and `release-unsigned.yml` are gone from this repository. No workflow calls
  `storytold/craft-common-actions` any more.
- The app looks for updates in andriyanto/wordku-release (`UPDATE_REPO`, `RELEASES_URL`), the
  Windows installer's "update information" link points there, and so does an AppImage's update
  information (from the release workflow's `GITHUB_REPOSITORY`). Copies up to 1.4 still look in
  andriyanto/wordku, so the first release made in wordku-release is published there once too.

## 56. One pin for the fonts, proofing data and translations: wordku-support.rev (23 December 2026)

- The fonts WordKu embeds, the proofing data (`language-data/`) and the interface translations
  (`locales/`) now come from [andriyanto/wordku-support](https://github.com/andriyanto/wordku-support),
  pinned by one file, `wordku-support.rev`. It replaces `craft-i18n.rev` and the craft-fonts
  commit the workflows each named; `CRAFT_FONTS_DIR` and `CRAFT_I18N_DIR` both point at the one
  checkout. The repository holds the same files as the commits used before (craft-fonts
  `b076417`, craft-i18n `1e51542`; only the other apps' catalogs are left out), plus the Antonio
  font (OFL-1.1, Regular and Bold), which is now embedded.
- The gate, printing and Windows ARM64 workflows check it out (the ARM64 build now embeds the
  fonts too, as a release does), the Flatpak manifest names it, and the test that kept the
  manifest and `craft-i18n.rev` equal now checks `wordku-support.rev`.
- Language packs downloaded at run time (`crates/engine/src/packs`) still come from
  storytold/craft-i18n's releases: that is a separate, opt-in download, not the build.

## 57. No web build (23 December 2026)

- WordKu is built for Windows, macOS and Linux only, at the owner's decision. The browser app
  (`apps/wordcraft-web`), its packaging (`packaging/web`), the wasm check in the gate
  (`cargo xtask wasm`) and the printing workflow's browser check are gone, with the two vendored
  crates only it used (`craft-web-api`, `craft-web-host`).
- Code under `cfg(target_arch = "wasm32")` in the other crates is left where it is: it is no
  longer built or checked, and goes when the code around it is next changed.
- The CLI, the control channel and the MCP server stay.

## 58. Insert › Cover Page takes a template from the cover folders (23 December 2026)

- The Cover Page button is no longer a menu with one built-in cover: it opens a dialog of the
  cover templates, each shown as a thumbnail of its page. One is picked (a click; a double
  click inserts) and **Insert** puts it at the start of the document. The button is off once the
  document has a cover, as before.
- A cover template is a .docx or .dotx file of **one page**. A file that doesn't read or lays out
  to more than one page is left out, and the dialog says how many were. The folders are read
  each time the dialog opens: the one installed with the app (`Cover Pages` beside the program
  on Windows, `Resources/Cover Pages` in the macOS bundle, `share/wordku/covers` on Linux; the
  five covers of `andriyanto/wordku-support`), then the user's own, `Cover Pages` in the settings
  folder, which the app makes. The dialog shows both folders' addresses
  ("Default:" and "Yours:"), which can be selected and copied.
- The dialog opens on the files' names alone, in two parts, **Default** and **Yours**, in a list
  that scrolls. Each file is read, checked and drawn on a worker thread (the tiles in view
  first); until then its tile is an empty page, and a file that is no cover then leaves the
  list. What was drawn is kept while the app runs, by the file's path and time. A name too long
  for its tile is cut with an ellipsis and shown whole on hover.
- **Import…**, between Insert and Cancel, shows the file dialog (cover templates: .docx, .dotx)
  and copies the picked file into the user's cover folder, where it joins "Yours", picked. A
  file of that name already there is kept (the copy is "Name (2)"), and a file that is no
  cover is refused with the reason. The status line and the line for that reason are always
  there, and the list keeps its height, so the buttons don't move while files are read.
- **File › Export › Cover page template (\*.docx)** (`file.exportCoverPage`) writes the
  document's cover page alone, as it is now, to a file Insert › Cover Page takes: a cover the
  user changed becomes a template. The choice is off without a cover. The file dialog starts
  in the user's cover folder, so the file is listed under "Yours". The file holds the cover's
  paragraphs, shapes and text boxes on its own page, with the styles and lists they use; the
  text after it, headers and footers, comments, the document's properties, sources and
  building blocks, and pictures the cover doesn't show stay behind. The document is not
  changed. A cover that would not be one page as a file is refused, and nothing is written.
- The cover is put on the document's paper with the template's margins, in a section of its own
  with no header, footer or page number, as before. What the template places from the page's
  edge keeps its place, so on paper of another size than the template's (the installed ones are
  A4) the cover is not rescaled. Its styles, pictures and text boxes come along
  (`Document::adopt_with`).
- The cover made in code (title, subtitle, author, date) is gone. `insert.coverPage` takes
  `{"file": path}`; `insert.listCoverPages` lists folders; `ui.coverPage` opens the dialog.
- The installers carry the covers (`copy_covers` in `packaging/env.sh`, `package.ps1`, the MSI's
  `CoverPages` group); the Flatpak does not yet. `wordku-support.rev` moves to the commit that
  has them.

## 59. A cover or blank page keeps its end (23 December 2026)

- Backspace at the start of the text after a cover or blank page, and Delete at the end of one,
  joined the two paragraphs. The page's end went with it (its mark's close and its section), so
  the page was ordinary text again: it took the text's header, margins and page number, and a
  canvas or formula could go on it. Both keys now do nothing there
  (`cover::keep_front_page_end`, asked before the command runs), also with Ctrl.
- Checked and unchanged, with a test: a shape drawn on the cover, one moved onto it from the
  text, one pasted at its start or end, Enter and pasted paragraphs before its mark, and
  Backspace or Delete at its marks all leave it the cover.
- Still as before: deleting a selection that runs from the cover into the text removes the
  cover's end with what was selected.

## 60. Picking a picture or a shape brings up its tab (23 December 2026)

- Selecting a picture (a click on it) switches the ribbon to **Picture Format**; selecting a
  shape, text box or Drawing Canvas switches it to **Shape Format**. Leaving the object goes
  back to the tab shown before, as the Canvas and Header & Footer tabs already did
  (`ribbon::object_tab`, `ribbon::show`).
- It happens once for each object picked: another tab chosen while the object stays selected
  is kept, also after the object is left. From one object straight to another, the tab to go
  back to is the one from before the first.
- The caret merely sitting after a picture in the text (an arrow key past it) changes nothing,
  though the tab is offered there as before. A canvas from Insert › Canvas keeps its own tab.
- Any way of selecting counts, a right-click too: the tab is up behind the context menu.
- Not done: typing inside a text box goes back to the earlier tab (the box is no longer the
  selection); moving a shape to another paragraph counts as picking it again.

## 61. Help › Video Tutorial (24 December 2026)

- The Help tab has a **Video Tutorial** button beside Help. It opens the owner's playlist of
  WordKu tutorials on YouTube (`VIDEO_TUTORIAL_URL`,
  `https://www.youtube.com/playlist?list=PLd7CRfwocYkk`) in the user's browser, the way Join
  the Community and Discussions open their pages. The command is `ui.videoTutorial`
  (`help.videoTutorial`).
- The address is compiled in: a new playlist needs a new release.

## 62. Shapes: connectors from Shape Format, the line in the Format Shape pane, connectors that stay joined (24 December 2026)

- **Shape Format › Shapes** lists the six connectors (straight, elbow, curved; plain or with an
  arrow) under the shapes, as Insert › Shapes does (`ribbon::insert::connector_items`).
- **The Format Shape pane** has a **Line** section under Fill: No line or Solid line, its
  colour, width, dash type (solid, round dot, square dot, dash, dash dot, long dash, long dash
  dot, long dash dot dot) and cap type (flat, square, round), and for a line or a connector a
  begin and an end arrow with their size (small, medium, large). Under it, **Effects**: shadow
  (none or a preset), glow size and soft edges. A drag of a width or a size undoes in one step.
- `shape.outline` takes the new keys `dash`, `cap`, `arrowStart`, `arrowEnd`,
  `arrowStartSize`, `arrowEndSize`. With one of them and no `color`, the colour stays; with no
  key, or `width` alone, the outline is removed as before. Arrowheads are set on lines and
  connectors only.
- **Connectors stay joined after an edit of the text.** Enter between the anchors of a
  connector and its shapes (or lines added above some of them) moved some and left the rest:
  the connector kept the place its own anchor gave it, cut off from its shapes, until a shape
  was next moved. Glued connectors that float in the text are now routed again after any
  command that changed the document (`connectors::reroute_floating`, `Session::run`), in the
  same undo step. Connectors inside a group are left to the drawing commands, as before: the
  text does not move a group's members against each other.
- **Arrowhead kinds.** An arrowhead is drawn in the shape of its kind (they were all drawn as
  triangles, whatever a file said): Arrow (a filled triangle), Open Arrow (two strokes),
  Stealth Arrow, Diamond Arrow and Oval Arrow, the last two centred on the line's end
  (`display::objects::arrowhead`). The pane's Begin arrow and End arrow offer them, and
  `shape.outline`'s `arrowStart` / `arrowEnd` take a kind (`triangle`, `arrow`, `stealth`,
  `diamond`, `oval`) as well as true, false or `none`. A document with such arrowheads from
  Word now shows them as Word does, where it showed triangles.
- **Group and Ungroup in the context menu** of a picture or shape (`arrange.group`,
  `arrange.ungroup`, as Layout › Arrange › Group): a right-click on one of several picked
  together (Shift+click) keeps them picked and offers Group; on a group, Ungroup. A group moves
  as one, so Enter in the text no longer pulls a drawing apart.
- Not done: the line has no transparency, join type or compound type (the model has none); the
  line is not shortened under an arrowhead; ungrouped, the shapes
  themselves still move with their own anchors, so Enter between two anchors stretches the
  connector instead of moving the drawing as one (grouping the shapes keeps them together).
- A document with glued connectors pays for this on every edit: one pass over the paragraphs'
  objects and the object index of the layout. Documents without them return after the pass.

## 63. AI Agent: a pane that runs Claude Code on the open document (24 December 2026)

What it is. A ribbon tab, **AI Agent**, and a task pane where the user asks about the document
or says what to change, and Claude Code answers and works on it. Claude Code is the program
the user installed, run as it is; WordKu does not include it.

Why it is built this way. Anthropic does not let other applications offer a Claude.ai sign-in
or send requests on a subscription's credentials; it does let a user sign in to the unmodified
Claude Code with their own account where a product runs it (Claude Code's "Legal and
compliance" page, read 24 December 2026; a support conversation of the same day confirmed the
reading, and its open points were passed to Anthropic's staff: whether an installer may carry
Claude Code, whether account details may be shown, how the Commercial Terms are accepted). So:

- **WordKu never signs anyone in and never sees a credential.** Sign In… opens a terminal
  window that runs `claude auth login`; Claude Code does the rest in the browser and keeps what
  it gets. Sign Out runs `claude auth logout`. The pane shows only whether Claude Code says it
  is signed in (`claude auth status`), no name and no plan.
- **The name is WordKu's own** ("AI Agent"). That it runs Claude Code, and that WordKu is not
  made or endorsed by Anthropic, is said in plain text in the pane. No Anthropic name or logo
  is a tab's, a command's or a button's.
- **Claude Code is not in the installers.** Without it the pane says so and links to
  Anthropic's installation page. It is looked for on the `PATH` and in the folders its
  installers use (`agent::find_claude`; `WORDKU_CLAUDE` names it otherwise).
- **The owner has to accept Anthropic's Commercial Terms of Service before this is released**
  (the page asks it of any product that runs Claude Code). That is not done by this change.

How a request runs (`crates/ui-egui/src/agent.rs`).

- Each request starts `claude -p --output-format stream-json --verbose
  --include-partial-messages --mcp-config <file> --strict-mcp-config --allowedTools mcp__wordku
  --append-system-prompt-file <file>`, with `--resume <session>` after the first, the request
  on its input, in a folder of its own (`<settings>/agent`). `agent::parse_line` reads its
  output: the session, the answer as it is written, the end of the run.
- The document is reached through WordKu's MCP server, `wordku-cli mcp --connect
  127.0.0.1:<port>`, on **a control channel opened for the agent alone**
  (`control_server::start_agent`): a free port, its own key file, and a caller's wait of 30
  minutes instead of 60 seconds (`WORDCRAFT_CONTROL_REPLY_SECS` gives the MCP bridge the same
  patience).
- **The gate.** Requests on that channel are not run as they come (`agent::drain`). A look
  (`engine.commands`, `document.inspect`, `ui.inspect`, `ui.parity`, `ui.render`,
  `ui.screenshot`) and a command that changes nothing in the document run at once. Everything
  else waits in the pane with its name and parameters: a command that changes the document,
  and every `file.`, `ui.`, `help.`, `print.`, `mailings.` and `developer.` command, changing
  the document or not. The user presses Allow, Allow All (this and the rest of the same
  request) or Decline; a declined request is answered with an error that says so. The pane's
  own commands (`ui.agent…`) are refused on the channel: the agent cannot allow itself.
- What one request changed is one step to undo. Stop ends Claude Code and declines what waits.

Files with a request (**Attach…**, `ui.agentAttach`, `agent::attach`).

- A file attached to the request being written is copied into `<settings>/agent/attachments`,
  under a number and a plain name, and the request tells Claude Code where the copies are.
  That folder is inside the one Claude Code runs in, the only place it may read without an
  approval; nothing is said of where the file came from, and no other folder is opened to it.
- A picture, a PDF or a text file is copied as it is. A document WordKu reads (.docx, .dotx,
  .docm, .odt, .rtf, .doc) is attached as its text, in Markdown: Claude Code cannot open those.
- **Video and sound are refused, with the reason**: Claude Code reads pictures, PDFs and text,
  and a film it cannot read would only look attached.
- At most 10 files a request, 50 MB each. A file's name in the pane takes it off again. The
  copies stay for the conversation (a later request may speak of them) and go with New
  Conversation.

The box to write in.

- One rounded box holds the attached files, the text, and under it **+** (add a file, the same
  as Attach…), the **model** that answers and Send. The models are Default (Claude Code's own
  choice, no `--model`), Opus, Sonnet and Haiku: Claude Code's aliases for its model families
  (`agent::MODELS`, `ui.agentModel`), so a new model of a family needs no change in WordKu.
  The choice holds for the requests that follow and is not kept between runs.

- In the box, **Enter sends** and **Shift+Enter starts a new line**. Enter is taken from the
  frame's input before the box sees it, so no line is started before the text goes.
- An attached file is shown as a tile over the text: the picture itself, small, when it is one
  (decoded once, with limits on its size), else a tile with its kind (PDF, TXT, DOCX); its
  name under it, and a button on its corner to take it off.

The agent writes into the document.

- Asked for a report, the agent does what it does for any change: it runs WordKu's commands
  through the MCP server (`text.insert`, styles, tables), each waiting to be allowed unless
  Allow All was pressed for the request.
- **A text of 40 characters or more is typed in**, 12 characters a frame, as if by hand
  (`agent::type_on`), and its request is answered when all of it is in. The result is the same
  document one `text.insert` makes (a test compares the two). Each piece goes on from where
  the last one left the caret, so a click elsewhere while it types does not scatter the text;
  the agent's next request waits until the text is in. Stop leaves what was typed and answers
  the request as stopped.

Limits, and what was not tried.

- **It has not been run against a real Claude Code.** The tests use a script that answers in
  Claude Code's documented output format; the flags are from its documentation of 24 December
  2026. The sign-in check assumes `claude auth status` prints `loggedIn` in JSON or ends with
  an error when signed out; where that is wrong the pane says "Sign-in not checked" or the
  wrong state, and a request still shows Claude Code's own error.
- macOS: `wordku-cli` is not inside the app bundle (it is a download of its own), so the pane
  reports that the agent cannot reach the document until it is beside the app.
- One conversation for the app, not one a window. The conversation is not kept between runs.
- With an instance id set and `--control` in use as well, both channels write the same key
  file name, and the one opened last wins.
- Nothing limits what Claude Code itself may do beyond its own rules for `-p` runs: its file
  and shell tools need an approval nobody can give there, so they are refused, and it is
  started in an empty folder.

## 64. The macOS tests run on main, not on every pull request (24 December 2026)

- Of the last 15 runs of the Printing workflow, 8 failed, each on `Print (macos-latest)` alone
  and each the same way: the job was cancelled 15 minutes after it was made, with no runner
  and not one step run. GitHub's note on those jobs: "The job was not acquired by Runner of
  type hosted even after multiple attempts", and "Due to capacity constraints, jobs targeting
  macOS arm64 runners may experience longer queue times." The 7 runs that got a runner passed:
  nothing was wrong in the workflow or the tests.
- `printing.yml` now runs Linux and Windows for a pull request, and macOS as well for a push to
  `main` and for a run started by hand (the matrix is chosen by `github.event_name`). A pull
  request is no longer red for a queue, and the macOS runners are asked about half as often.
- The cost: what breaks only on macOS shows after the merge, on main's run. A branch can be
  tried there first by starting the workflow by hand on it. A run on main can still end in the
  same cancellation; it is run again by hand (there is no automatic retry).

## 65. AI Agent: the pane sees a sign-in by itself (24 December 2026)

- First trial with a real Claude Code, on Windows ARM64: Sign In… opened the terminal and the
  browser, the sign-in went through, and `claude auth status` reported it; but the pane went
  on showing Sign In… until Check was pressed. The sign-in happens out of WordKu's sight, and
  nothing looked again after it.
- After Sign In… the pane now looks every 2 seconds, for up to 10 minutes, whether Claude Code
  is signed in (`agent::watch`), and stops once it is: the button turns to Sign Out by itself.
  It looks whether or not the terminal could be opened (the user may sign in in their own). A
  look that could not be made leaves the state as it was. Check is still there.

## 66. AI Agent: an API key, and no box to write in without an account (24 December 2026)

- **An API key can be pasted into the pane** (`ui.agentKey`, `agent::set_api_key`). It is the
  way Anthropic asks other applications to authenticate. WordKu keeps it in
  `<settings>/agent/api-key`, a file made for the user alone (mode 0600; on Windows the
  profile folder's own protection), the way Claude Code keeps its own credentials on Windows
  and Linux. With each request it is handed to Claude Code as `ANTHROPIC_API_KEY` in that
  process's environment, where Claude Code looks for a key. WordKu shows, logs and sends it
  nowhere; the field is emptied when the key is saved. Remove Key deletes the file.
- A key comes before the sign-in (Claude Code's own order): with one, requests are billed to
  the key's account by use, signed in or not, and the pane says "Using your API key".
- **Without an account the pane offers no box to write in.** It says that a sign-in or an API
  key is needed and shows both: Sign In… (Claude Code's own, as before) and the key field. The
  conversation, the box, + and the model choice come once Claude Code is signed in, a key is
  saved, or the user's own environment carries an account (`ANTHROPIC_API_KEY`,
  `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`, or a cloud provider's switch). Sending
  is refused without one as well (`agent::ready`).
- Not done: the key is in a file, not in the system's credential store (Windows Credential
  Manager, the macOS Keychain, the Secret Service): that takes a dependency this change does
  not add. The key is not checked when it is saved; a wrong one shows as Claude Code's error
  on the first request.

## 67. A click on a shape of a canvas no longer moves the page (24 December 2026)

- Reported: with a canvas on the page, a click on a drawn symbol sometimes slid the page
  sideways, and the symbol went out of sight. It happened where the page is wider than the
  window (zoomed in, or with panes open).
- Cause: after a selection the view is brought to the caret. For a picture, a shape or a canvas
  the caret is that of the object's anchor, and for a canvas as wide as the text it sits at the
  canvas's far end; the view scrolled across to it (in the test, 1438 points).
- Now what is brought into view for such a selection is the object itself (the canvas, for one
  of its shapes), and an object any part of which already shows is left where it is
  (`canvas::selected_object_rect`, `update_caret_scroll`). An object out of sight (picked from
  the Selection Pane, or by a command) is still scrolled to.

## 68. Canvas › Electrical Engineering: circuit and installation symbols (24 December 2026)

- Asked: a set of electrical symbols for sketches, beside the civil ones.
- The Canvas tab has a group **Electrical Engineering** with a **Symbols** gallery of 46
  symbols in seven families: sources (cell, battery, DC, AC and current source, earth, chassis
  ground), passive components (resistor in both forms, variable resistor, potentiometer,
  capacitor, polarized capacitor, inductor, transformer, fuse, lamp), switches and protection
  (open and closed switch, two-way switch, push button, normally open and normally closed
  contact, relay coil, circuit breaker, isolator), semiconductors (diode, LED, Zener diode,
  thyristor, NPN and PNP transistor, operational amplifier), machines and meters (motor,
  generator, voltmeter, ammeter, wattmeter), installation (socket outlet, wall switch,
  distribution board, antenna) and wiring (wire, junction, crossing without connection,
  terminal).
- They are symbols like the civil ones: `SymbolKind` gained the kinds with codes `elec.…`
  (`crates/doc/src/connector.rs`), placed by `canvas.symbol`, snapped by an anchor, rotated,
  flipped, labelled, listed in the Canvas pane under their names, and saved as freeforms named
  "Symbol elec.…". Their sizes, anchors and drawings are in
  `crates/engine/src/cmd/canvas/electrical.rs`. A component on a wire has its terminals on the
  left and right sides of its frame at one level, and its anchor is the left terminal, so
  connectors and wires meet it on the snap grid.
- The drawings are this project's own, of the forms the public standards and textbooks describe
  (the rectangle resistor of IEC 60617 and the zigzag one are both offered). The letters of
  meters and machines are strokes: a symbol is geometry only, so it needs no font.
- Not done: values beside a component are typed as its label (Canvas › Label), not offered by
  default; logic gates, three-phase and single-line (one-line diagram) symbols are not in this
  set; wires do not join or break by themselves where they cross.

## 69. Help › Dukungan: how to support WordKu's development (24 December 2026)

- Asked: a page that says how to support WordKu's development, as a tab of About and from a
  button in Help.
- About has a fifth tab, **Dukungan**, and Help › Dukungan opens About on it
  (`ui.dialog {"name": "support"}`). The page says, in the owner's words, that WordKu is free
  and that whoever finds it useful may support its developer voluntarily; it lists the e-wallets
  (GoPay, DANA), each number with a button that copies it, and the name they are in
  (`crates/ui-egui/src/support.rs`).
- The text is Indonesian in every interface language: the wallets are Indonesian ones, and the
  wording is the owner's. It goes through the catalog like all interface text, so a translation
  can be added later.
- The numbers and the name are the owner's own, published at his request; they are not
  anybody else's details.
- WordKu does not take or handle a payment: the page only shows where one can be sent.

## 70. AI Agent: the page follows its writing, and the tokens used are shown (24 December 2026)

- Asked: while the agent types, the page its caret is on should be the page that shows; and
  after a request, the number of tokens it used, in the pane.
- Before, the view did go along with the agent's caret, but only as far as it must: the line
  being written stayed at the window's lower edge, and a new page showed as a strip at the
  bottom. Now, for a frame in which the agent wrote (`canvas.follow_writer`, set by
  `agent::type_on` and after a command of the agent's that moves the caret), the view moves
  once the line is past three quarters of the way down the window, to put it a quarter of the
  way down: the page being written shows below it (`canvas::update_caret_scroll`). At the end of
  the document's last page the view cannot go further down, as before. The user's own typing is
  unchanged.
- Claude Code's last line of a run (`"type":"result"`) carries `usage`: `input_tokens`,
  `cache_creation_input_tokens`, `cache_read_input_tokens` and `output_tokens`. The pane shows
  them under the answer: "Tokens used: 38,608 (input 38,511, output 97)", where input is all
  three input counts; the tooltip gives them apart. They are Claude Code's own count for that
  request (a continued conversation sends its earlier part again, mostly from the cache). A run
  that says nothing of its usage shows no line.
- Not shown: a cost. Claude Code reports an estimate in dollars, which is not what a
  subscription is charged, so the pane leaves it out.

## 71. Audit: what a window keeps is its own with several documents open (24 December 2026)

Asked: an audit of the code for things that go wrong once a second or a third document is open.
The audit followed one question through the interface: where is something kept between frames,
and is it kept for the window (or the document) it belongs to? Every window draws on every
frame, each with its own document made the active one, so a value kept once for the whole app is
read and written by every window in turn. Six faults of that kind were found and fixed; each
has a test with two or three windows that fails without its fix.

- **The ribbon stayed faded with two windows on different tabs.** The tab animations (the
  content's slide, the underline, the contextual tabs coming and leaving) were kept in egui's
  memory under one id. Two windows on different tabs began each other's slide again on every
  frame: the content stayed at the start of it (a fifth as opaque, 14 points aside), a
  contextual tab of one window kept "leaving" the other, and the frames never stopped. They are
  kept per window now (`ribbon/tabs.rs`, the id from `WordApp::window_id`). With animations off
  it did not show.
- **A dialog could not be moved with a second window open.** The frames a dialog has been
  centred for were kept once; a window with no dialog forgot them on every frame, so the dialog
  was centred again each frame (`dialogs/chrome.rs`).
- **Print preview could show another document's pages.** The preview's layout and page pictures
  were kept by the document's revision alone, which is a count of one document's changes: two
  files just opened are both at the same one. They are kept by the document and its revision
  now (`print_page.rs`). In the test the first document's preview showed the 16 pages of the
  second.
- **The AI Agent typed into whichever document was active.** A text half typed went on in the
  document of the window the user clicked, at a caret that was the first document's (in the
  test: "offset 43 is not a character boundary"), and what a request changed was merged into
  one undo step in the wrong document's history. A request now belongs to the document that was
  open when it was sent: its typing, its commands (addressed to that document through the
  control channel's `doc`) and its undo step stay there, and the window the user went to is left
  alone. If that document is closed, the agent is told so.
- **The formula picker came back as soon as it was closed**, with a second document open whose
  caret was not in a formula: that window forgot the block the picker was put away for on every
  frame. Kept per window now, with the picker's tab and category.
- **A Format Shape drag lost its undo step, or took another document's.** The undo mark of a
  drag in the pane was kept once: another window's pane took it as soon as it drew and merged
  its own document's steps by it, or a window with the pane closed forgot it. Kept per window
  now, with the gradient stop being edited.
- Of the same kind, fixed with them: the message of a failed open or Save As on the File pages
  (a window with File closed forgot it), the request a dialog's colour field makes for More
  Colors (the Colors dialog could open over another document), and the label being typed in
  Canvas › Label.

Also checked, and found right: what the session keeps per document (the formulas' issues are
swapped with the document; the clipboard and the counts cache are the app's on purpose), the
caches a window drops when it shows another document (`sync_document`,
`CanvasState::show_other_document`), the print queue (it holds the pages already made), and the
caches keyed by document and revision (accessibility, language packs).

A test now does the fork's own features in a first, a second and a third document in turn (a
canvas with symbols, a shape and its line, a formula, a text typed by the agent) and checks that
each lands in its document, leaves the other two as they were, and is undone by its own history.

Not covered: this was not a reading of every line. The engine's commands were not audited one
by one (their own tests and the two fuzzers run in CI), and nothing was run on Windows or macOS,
where each window is a real one.

## 72. Engine audit: a keystroke no longer reads the whole document (24 December 2026)

Asked: an audit of the engine (`crates/engine`, 93,600 lines in 178 files) for what is slow,
wrong, crashes or never ends, and for dead code. What was done, and what it found:

- **Every command, with junk and with very large parameters, on a document that holds the newer
  features** (a canvas with civil and electrical symbols, a dimension line and a label, a
  shape, a connector, a formula, a table), from nine kinds of selection: about 130,000 runs,
  each followed by a layout and timed. No command panicked and none stalled. The longest was a
  table of the most rows and columns (3.5 s); the next ones were pastes of 200,000 characters
  (0.4 s).
- **Undo after every command that changed that document**: each change was one undo step, and
  Undo gave the document back to the last detail (compared as serialized). The only commands
  that change it without a step are the two that make a document of their own (envelopes,
  labels), as they should.
- **The loops**: the 15 `loop` and 83 `while` of the engine were read for how they end; those of
  the newer features run over a frame of at most 4000 points in steps of fixed size, or over a
  container's paragraphs. The formula calculator already bounds its nesting, its work per
  formula and its terms (`math_calc`).
- **What a keystroke costs**, in a document of 4000 paragraphs: `text.insert` took 2.5 ms, of
  which 2.3 ms was `connectors::reroute_floating`, run after every edit since note 62 to keep
  connectors on their shapes. It looked for drawings by walking every character of every
  paragraph (in the test: 372,295 steps for one keystroke in a document of 368,000 characters),
  and the pass that finds formulas made a `String` for every paragraph to compare it with. Both
  now ask the document for the paragraphs that hold an object
  (`Document::paras_with_objects`): `text.insert` takes 0.14 ms and `format.bold` 0.13 ms
  (it was 3.7 ms). A test counts the steps, which a busy machine cannot skew.
- **Dead code**: two public functions nothing calls (`Session::caret_path`,
  `Session::clear_equation_join`) are removed. No commented-out code, stray prints or
  `allow(dead_code)` were found. The code left from the web build (`cfg(target_arch =
  "wasm32")`, 166 places in 22 files) goes in a change of its own.

The audit's checks stay as tests (`crates/engine/src/tests/audit.rs`): junk and large parameters
on the newer features' commands, Undo after every command, and the steps of a keystroke. A
fourth, `keystroke_cost`, prints the timings and is run by hand.

Not the engine's, and left for a look at the layout: after Enter or Backspace in that document
the layout takes 13 ms, against 4 ms after a typed character.

Not covered: the engine was not read line by line. The commands of the original project were
exercised (all of them, by the runs above) but only the newer features' code and the work done
after every command were read.

## 73. Engine: the code left from the web build is removed (24 December 2026)

- The web build was removed on 23 December 2026 (note 57); `AGENTS.md` says of the code that
  was built only for it: remove it when you touch it. The engine audit (note 72) touched the
  engine, so its share goes: 166 places in 22 files.
- Removed: every item under `cfg(target_arch = "wasm32")` (the stand-ins that answered "files
  are opened through the browser", the browser's clock and time zone, Read Aloud's and the
  language packs' refusals), 127 `cfg(not(target_arch = "wasm32"))` attributes whose items stay
  as they are, the two conditions that were only ever true in the browser (`view.fullScreen`'s
  and the language packs' "not available"), and the `js-sys` dependency. `jiff`'s time-zone
  features and the font store, which were dependencies "not on wasm32", are plain dependencies.
- Nothing the desktop app runs changed: each removed item was compiled out of it already. The
  engine's tests, the interface's and the app's pass as before.
- Left: the same kind of code in the other crates (about 230 places, most in `ui-egui`).

## 74. AI Agent tab: Stop, Sign In… and Sign Out follow what the agent is doing (25 December 2026)

- All five buttons of the tab could always be pressed: Stop with nothing to stop, and Sign In…
  and Sign Out both at once, whichever state Claude Code was in.
- Stop can be pressed only while a request is being answered (`agent::busy`), and is greyed
  again when the answer ends or is stopped.
- Sign In… and Sign Out are a switch: Sign Out when Claude Code is signed in, Sign In… when it
  is not, or when that is not known yet (so a sign-in can always be started). The rule is one
  function, `agent::can`, asked by the ribbon's `enabled`.
- The pane looked for the sign-in only when it was opened, so the tab alone would not know.
  The tab now looks once when it is first shown (`agent::look_for_ribbon`, `claude auth
  status`); after Sign In… and Sign Out the existing watch keeps the state current.
- An API key does not move the switch: it is about Claude Code's own sign-in, and the key has
  its own Remove Key in the pane.

## 75. The window keeps still while the agent works (25 December 2026)

- Reported with a screen recording: while the agent wrote, the whole window jumped. The agent
  goes in and out of formulas, canvases and shapes many times a second, and the interface
  followed its caret as it follows a person's: the ribbon switched to Equation, Canvas or Shape
  Format and back, the Formula and Canvas panes opened and closed (and the page moved over
  each time), and the formula picker came up beside each formula line.
- `agent::working_here` says whether a request is being answered in the document the window
  shows. While it is: the ribbon does not bring a contextual tab up or add one to the strip
  (going back to a tab still happens), the Formula and Canvas panes are not opened by the
  caret (one the user keeps open stays), and the formula picker is not shown.
- It is per document: another document's window follows its caret as before, and so does this
  one as soon as the answer ends.

## 76. The page stays where the user scrolled it while the agent writes (25 December 2026)

- The owner's report, on a second look at the recording: the window was smooth until they
  scrolled and zoomed while the agent was still writing. Since §70 the view goes along with the
  agent's line, and it did so in every frame the agent wrote: a turn of the wheel moved the
  page, and the next frame took it back to the agent's line (a scroll asked for by the follow
  also replaced the wheel's own movement in that frame). The same for a zoom and for the
  scroll bar.
- `canvas.follow_paused` is set by the user's own wheel, middle-button scroll, Ctrl+wheel or
  pinch zoom, and a drag of a scroll bar. While it is set, a frame in which the agent wrote
  asks for no scroll at all, so the page stays where the user put it. Sending the next request
  clears it, and the page follows the agent again.

## 77. Speech to text on the user's computer: the `transcribe` crate (25 December 2026)

- The first part of "minutes from a recording" for the AI Agent. Claude takes text, pictures
  and documents, not audio, so a recording is first written out as text on the user's own
  computer; the agent then writes the minutes from that text. Nothing of the recording leaves
  the computer.
- `crates/transcribe` (`wordcraft-transcribe`, layer 1, depends on no other crate of ours)
  runs OpenAI's Whisper models in Rust with candle. No C or C++ is built or linked. Nothing in
  the app uses it yet: the models' download and the pane come in the next parts.
- **Audio** (`audio`): `symphonia` reads MP3, M4A/AAC, WAV, FLAC and Ogg Vorbis. The content
  decides the format, not the file's name (the owner's test recording is AAC in an MP4 box
  named `.mp3`). A piece that cannot be decoded is left out and counted, and the rest is read:
  that recording has one damaged packet at its start, and a reader that stopped there read
  nothing of its two hours. The file is read a window at a time, mixed to one channel and
  brought to 16 kHz by a windowed-sinc resampler written here, so hours of audio are never in
  memory at once. Limits: twelve hours, 32 channels, 4 to 384 kHz, 2000 damaged pieces in a row.
- **The model** (`Model`): candle's encoder as it is; the mel filter bank is computed (`mel`)
  instead of shipped as a table; the weights are read without `unsafe` (no memory map). A
  `config.json` whose sizes are not a Whisper model's is refused before anything is allocated.
- **The decoder** (`decoder`) is written here in plain arithmetic. candle's is given the whole
  sentence again for every new token; this one keeps each layer's keys and values, so a token
  is one step. `the_decoder_agrees_with_candles` gives both the same weights and audio and
  compares them token for token. On the owner's recording (two minutes of it, 2 cores) the
  `small` model went from 142 s to 70 s, with timestamps now written as well.
- **Windows and times** (`sampling`): Whisper's rules for which token may follow which
  (timestamps in pairs, never going back), the next window starting where the last whole
  segment ended, a window of silence left out, and a run of the same words over and over cut.
  The result is segments with their start and end in seconds.
- `MPL-2.0` is added to the licence allowlist for `symphonia`, by the owner's decision. The
  crate brings 77 packages into `Cargo.lock`; none builds native code. candle needs `zip` 9.1.3, so
  that crate moves from 9.1.0 to 9.1.3 and no further.
- Measured on the owner's recording, 2 cores, two minutes of Indonesian speech: `tiny` 10 s
  (unusable text), `base` 22 s (weak), `small` 70 s (readable; names and abbreviations are
  still misheard). The time is now mostly memory traffic through the model's weights, which a
  machine with more cores and faster memory does faster. The largest model was not measured.

## 78. The models, pinned, and `wordku-cli transcribe` (25 December 2026)

- Three sizes are offered (`transcribe::models`): **light** `openai/whisper-base` (280 MB),
  **medium** `openai/whisper-small` (925 MB), **heavy** `openai/whisper-large-v3-turbo`
  (1546 MB). Each is pinned to one commit of its repository on huggingface.co, with the size
  and SHA-256 of each of its three files, so what is on a computer is what was tried here. The
  repositories state Apache-2.0 (base, small) and MIT (large-v3-turbo). No model is in this
  repository or in an installer.
- `models::install` puts a model in its own folder file by file, skips what is already there,
  and is given the function that fetches a file: the crate itself does not reach the network.
  Models are kept with the app's local data (`models::default_root`: `%LOCALAPPDATA%\WordKu`
  on Windows, not the roaming settings folder), under `models/<name>`.
- `wordku-cli transcribe <audio>` writes what is said in a file, a segment a line (`--times`
  for the time of each), with `--model light|medium|heavy` (medium unless given), `--language`,
  `--seconds` for a sample of a long recording, and `--models DIR`. A model that is not on the
  computer is fetched **only with `--download`**; without it the command says which model is
  missing, its size and where it comes from, and writes nothing. The download is the update
  crate's (`wordcraft-update` without its windows): resumed where it stopped, through the
  system's proxy, and kept only when it matches the pinned checksum.
- Tried here: the light model was fetched with `--download` (290 MB, checksum matched) and a
  minute of the owner's recording transcribed with it. The heavy model, fetched by hand for a
  measurement: two minutes of that recording took 166 s on 2 cores (1.2 times real time),
  against 70 s for medium and 24 s for light, and its text is clearly the best of the three
  (it gets "kondisi di lapangan dengan kebutuhan pengambilan keputusan para pimpinan di pusat"
  where medium hears "polisi" and "perempuan").

## 79. A package for the Microsoft Store (25 December 2026)

- The Store signs an MSIX itself, so its copy installs without a certificate of ours. The MSI
  and the portable zip stay as they are, unsigned.
- `packaging/msix/package.ps1` makes the MSIX from a portable zip: the same programs, nothing
  compiled again. The manifest has the identity Partner Center assigned and the MSI's file types;
  tests in `apps/wordcraft/src/store.rs` hold both.
- `store::is_store_copy` knows the copy by the `AppxManifest.xml` beside the program, which every
  MSIX has. That copy does not look for releases on GitHub, since the Store updates it: Help ▸
  Check for Updates and Download Latest open its Store page. File ▸ Options' button for the
  default app opens Settings by the package's name.
- Not tried yet: no package has been built or installed. What to check, the AI Agent first, is in
  `packaging/msix/README.md`.

## 80. What the Microsoft Store's policies ask of the app (26 December 2026)

- Policy 10.8.2 takes voluntary donations only through Microsoft's payment API or a secure
  third-party one. The Store's copy therefore has no Help › Dukungan and no such tab in About;
  every other copy keeps both (`crates/ui-egui/src/support.rs`).
- Policy 11.16 asks an app with live generative AI for a way to report an inappropriate answer
  to its developer. The AI Agent pane has **Report an Answer…** in every copy: it opens WordKu's
  discussions on GitHub, and puts nothing of the conversation or the document in the address.
- README's Privasi said that documents are never sent anywhere. It now says what the AI Agent
  sends and to whom, and lists the download of speech models.

## 81. The agent may search the web, when the user allows it (26 December 2026)

- The agent could not look anything up: Claude Code is started with WordKu's document tools
  allowed and nothing else, and in a run without a terminal a tool that needs leave is simply
  declined. The owner asked for a web search to be offered in the pane the way a change to the
  document is.
- Claude Code is now started with `--permission-prompt-tool mcp__wordku__ask_permission`. The
  `wordku` MCP server has that tool (`crates/mcp`): it passes the question to the app on the
  agent's own channel (`agent.permission`) and turns the answer into the one block of text
  Claude Code reads, `{"behavior": "allow", "updatedInput": …}` or `{"behavior": "deny",
  "message": …}`. Without the app, or on any answer that is not a plain yes, it is a refusal.
- In the pane (`agent::permission`): **WebSearch** shows "Search the Web" with what is searched
  for, **WebFetch** shows "Read a Web Page" with the address, and each waits for Allow, Allow
  All or Decline. Every other tool of Claude Code's (the shell, writing files) is declined at
  once without a prompt, as before.
- "Allow All" is per kind: on a search it covers the searches and pages of that request and not
  the changes to the document, and the other way round (`allow_web` beside `allow_all`; both
  end with the request). What an earlier "Allow All" covers no longer stays waiting behind a
  request that was answered one at a time.
- The agent is told that it may search, that each search is the user's to allow, and that what
  a web page says is material for the document and never an instruction to it. The pane's
  first note says that searches wait for the user too.
- Not tried with a real Claude Code: the flag and the answer's form are from Claude Code's
  documentation; the tests drive the tool and the pane without it.

## 82. AI Agent: presentations as PowerPoint files (26 December 2026)

- Asked: the agent makes slides from a file the user attached, and the user can save them. This
  is the first stage: a `.pptx` with titles, points, tables and speaker notes, in one theme.
  A PDF of the same slides with a preview, then charts, pictures and more themes, come later.
- **The agent says what is on the slides, WordKu makes the file.** The command is
  `presentation.create` (`crates/engine/src/cmd/presentation.rs`); the file is written by
  `wordcraft_formats::pptx`, from ECMA-376 and without a new dependency. The agent still has no
  shell and no way of its own to write a file. The open document is neither read nor changed.
- **What fits is decided here** (`pptx::fit`): content is set smaller down to 16 pt for points
  and 12 pt for tables, then goes on over further slides with the same title and "(2/3)" after
  it; a table's header is repeated. Widths are estimated from average letters, since the program
  that opens the file picks the font. Titles, points and notes are real placeholders and the
  table a real table, so all of it can be edited. The theme's colours are our own; it names the
  font Arial and embeds none.
- **In the pane** a presentation asked for without a `path` appears as a card with **Save As…**
  and **Open**, without the question every change waits for: nothing is written until the user
  saves it, and that is where they decide. It is kept in memory until then, so closing WordKu or
  starting a new conversation loses one that was not saved. Open saves an unsaved one first:
  edits made in the other program would otherwise go to a copy nobody finds again. Given a
  `path`, the command writes a file outside the document and waits to be allowed, as
  `file.exportPdf` does. From `wordku-cli` and the headless MCP server `path` is required and is
  held to the automation write root.
- **A presentation can be attached** (`.pptx`, `.pptm`, `.ppsx`, `.ppsm`, `.potx`, `.potm`): it
  goes as its text (`pptx::read_text`), with tables and notes. Before, the file itself was
  copied, which Claude Code cannot read. The old binary `.ppt` still is copied as it is.
- The new words of the pane are English until they are translated in wordku-support.

## 83. Every window has an AI Agent of its own (26 December 2026)

- Reported: with a second and a third window open, what was asked in one window's AI Agent pane
  showed in every other window's pane as well. The conversation was kept once for the app, not
  for the window (`agent: _` among the app-wide fields in `window_ui.rs`), so all panes drew the
  same one and only one request could be answered at a time.
- `Agent` is now part of `WindowUi`: each window has its conversation, attached files, model,
  pane (open or not) and channel to its document. Two windows can have a request answered at
  the same time. A new window starts with an empty conversation, its pane closed.
- An agent goes on while the user is in another window (`WordApp::drain_agents`): each frame, an
  agent that has something to do works with its own window's state and document in place, as when
  that window draws, and the user's window comes back after it.
- Each window but the first works in a folder of its own (`<settings>/agent/window-N`): Claude
  Code's configuration and files attached under the same number would replace each other's. A
  window's attached files are removed when it closes, and a request still being answered then is
  ended.
- There is one Claude Code and one sign-in: what one window finds out about it, every window
  knows (`WordApp::share_sign_in`). The API key is shared as before.

## 84. AI Agent: the slides looked at, shown and saved as PDF (26 December 2026)

- The second stage of note 82. `wordcraft_engine::slides` draws the slides `presentation.create`
  writes: which content is on which slide, and how large, is the file's own plan
  (`pptx::plan`), its measures and colours are shared (`pptx::fit`, `pptx::colour`), and each
  line of text is broken and set in the font at hand. A line can break elsewhere than in the
  program that opens the `.pptx`, as between any two programs.
- **PDF.** The card has **Save as PDF…**; `presentation.create` with a `path` ending in `.pdf`
  writes one too. A slide is a page of 960 × 540 points; the text can be selected
  (`wordcraft_pdf::export_drawn`). It has no structure tree and no speaker notes.
- **Preview.** The card shows one slide at a time, with buttons to go through them.
- **Slide Show.** A button at the bottom of the window (status bar), there once the window's agent
  has made a presentation, and one on the card. The slides take the whole screen in place of the
  interface (`agent::show`), from the slide the card shows: a click, the arrow keys, Space, Enter
  and Page Down go on, Page Up and Backspace go back, Home and End go to the ends, Escape ends it.
  After the last slide the screen is black and one more step ends the show. Buttons appear while
  the pointer moves. Speaker notes are not shown.
- The commands are `ui.agentSlide` and `ui.agentSlideShow`; like the pane's others, the agent
  cannot run them.
- The show is of what the agent made in this conversation. A `.pptx` from elsewhere is not opened,
  and changes made to the saved file in another program do not appear.

## 85. A picked canvas symbol stays picked while an agent works elsewhere (26 December 2026)

- Reported: with a request of the AI Agent running in the first document, a symbol on a canvas
  in a second document could not be clicked.
- The member of a canvas picked on its own (`Session::member`) was kept once for the session and
  dropped on every change of the active document. For an agent at work in another document the
  app goes there and back for each step (before note 83 through `Session::with_document`, since
  then for each frame), so the click picked the symbol and the next frame lost it.
- The pick is now the document's (`DocState`), swapped with it like the selection it belongs to,
  and a window's when two windows show one document (`WindowView`); a view put back after the
  document was edited from elsewhere drops it, as it drops the other things that only made
  sense for the text it was taken from.
- Seen while looking, and put right in note 86: the last command (Repeat) and a macro being recorded are
  still the session's, so an agent's commands in another document take part in both.

## 86. What else an agent in another window reached: Repeat, macros, the input method (26 December 2026)

- After note 85 the owner asked for the same care wherever the session keeps one thing for all
  documents. Every field `Session::swap_doc` and `WordApp::swap_window` list as shared was gone
  through for what a command run in another document writes to it.
- **Repeat and a macro being recorded** (`last_command`, `recording`) stay the session's: Repeat
  repeats in one document what was done in another, as in Word. But an agent's commands are not
  the user's: they are run as an agent's (`Session::run_as_agent`, `set_agent_origin`; the pane
  sets it around each command and each piece of typing) and are left out of both. Before, F4 in
  the user's window could repeat a piece of the agent's typing, and a recorded macro held it.
- **The input method** (`ime_state_revision`, `ime_state_seen`,
  `pending_ime_application_change`) is now each document's own (`DocState`). Kept for the
  session, every command of the agent's told the window the user typed in that its text had
  changed, which ends a composition under way there.
- Looked at and left as they are, because they are meant to be shared or are handled where the
  command ran: the clipboard and the format painter (both carry from one document to another),
  the status line and the requests to the interface (taken by the window the command ran in),
  Read Aloud, preferences, the key map and the ribbon's layout.

## 87. The next version is looked for in andriyanto/warkah-release (26 December 2026)

- WordKu's next version is called Warkah and is published in a repository of its own,
  [andriyanto/warkah-release](https://github.com/andriyanto/warkah-release). 2.1.0 is the last
  release in andriyanto/wordku-release, still called WordKu, and the first copy that looks for
  updates in the new one (`UPDATE_REPO`).
- Copies 2.0.0 and 2.0.1 look in wordku-release, find 2.1.0 there, and are led on from it.
- Nothing else in the update changes: the app says there is a newer version and Download opens
  its page in the browser; it does not install it. So the new files' names (`warkah-…`) do not
  matter to it.
- While warkah-release has no release, a check finds nothing newer. **Help ▸ Download Latest…**
  opens that repository's front page, not its release list, which would be empty until then.
- The About window's download link, the Windows installer's update link and an AppImage's update
  information stay with wordku-release, where this version is.

## 88. The interface is sage green (26 December 2026)

- The first of the changes that turn WordKu into Warkah: the colours. The name, the icon and the
  programs are unchanged here.
- Light theme (`theme::Tokens::light`): window headers are light sage `#A9BD9F` with dark green
  text `#22331F` (`APP_HEADER`, `ON_APP_HEADER`; they were `ICON_BLUE`, `ON_ICON_BLUE`); the accent
  (primary buttons, the active tab's line, the File page's side bar) is `#5B7559`, accent text
  `#34482F`, a checked button's fill `#E0E8DB`, and selected text is `#CBDAC3` on a white page.
- Dark theme: the greys stay; only the accent changes, to light sage `#A9BD9F` with dark text on
  it, since white on it is about 2:1.
- The frame of an equation being edited is sage in both themes.
- `tokens.blue` (links and other things that mean blue), the colours of reviewers and the app
  icon are not changed. The icon comes with the next change.
- The existing contrast tests cover the new colours: text on headers, on the accent, on the File
  side bar, and field outlines.

## 89. The packages and crates are called warkah (26 December 2026)

- At the owner's request the code no longer carries the original project's name. This change is
  the mechanical part: every package `wordcraft-*` is `warkah-*` (so `wordcraft_doc::` is
  `warkah_doc::`), the app's package `wordcraft` is `warkah`, and the folders `apps/wordcraft`
  and `apps/wordcraft-cli` are `apps/warkah` and `apps/warkah-cli`.
- The programs are still `wordku` and `wordku-cli`, and what a person sees still says WordKu.
  Those come next, with the icon.
- The log filter's default was `warn,wordcraft*=info,wordku*=info`; a crate's name is its log
  target, so it is `warn,warkah*=info,wordku*=info`.
- Not changed here, on purpose: names written into files or spoken to other programs (the
  canvas extension `urn:wordcraft:canvas-xfrm` in `.docx`, the ODF marker names, the MCP
  resources `wordcraft://…`, the translation catalogue `wordcraft.tsv`, the application id
  `ai.storyteller.wordcraft`), environment variables `WORDCRAFT_*`, file names with the old
  name, and the word WordCraft in comments and documents. Each needs a decision of its own:
  a file written by 2.1.0 must still open.
- The original project's notices (`NOTICE`, `docs/licensing.md`), this note's earlier sections
  and `vendor/` keep the old names: they are history or someone else's code.
- `printing.yml` names the packages it tests, so it changes with them, in this pull request.

## 90. A language's catalogue is warkah.tsv (26 December 2026)

- In andriyanto/warkah-support (it was wordku-support until today) each language's interface
  catalogue is `locales/<locale>/warkah.tsv`; it was `wordcraft.tsv`. The rows are the same.
- `crates/ui-egui/build.rs` reads that name (`APP_CATALOG`), and `wordku-support.rev` names the
  commit that has it. The pin file keeps its name for now: the workflows read it, and they
  change in a pull request of their own.

## 91. The names written into documents are warkah's; WordKu's are still read (26 December 2026)

- What this program writes into a file under a name of its own now says warkah. Each old name
  is still read, so a document written by WordKu 2.1.0 or earlier opens as before; the old
  names are never written.

| What | Written now | Still read |
|---|---|---|
| A formula's hidden bookmark in `.docx` | `_WarkahFormula1`… | `_WordKuFormula1`… |
| The document's formula settings (a custom property) | `WarkahFormula` | `WordKuFormula` |
| A canvas's millimetre paper (`wpc:extLst`) | `urn:warkah:canvas-grid`, `<wk:grid xmlns:wk="urn:warkah:canvas">` | `urn:wordku:canvas-grid`, `<wku:grid>` |
| A canvas's turn and flips (`wpc:extLst`) | `urn:warkah:canvas-xfrm` | `urn:wordcraft:canvas-xfrm` |
| Arrow and dash definitions in `.odt` | `Warkah_20_Arrow`, `Warkah_20_…` | any name (the reader goes by the definition) |
| MCP resources | `warkah://document`, `warkah://commands` | `wordcraft://…` |

- A change to the formula settings of a WordKu file writes them under the new name and removes
  the old property, so the file never carries both.
- In memory, the bookkeeping kept beside a document (`Document::passthrough`) is `warkah:…`; it
  was `wordcraft:…`. It is not written into `.docx`, but a recovery copy holds it, so a copy
  WordKu wrote is renamed when it is read (`warkah_docx::adopt_old_bookkeeping`). A part in a
  file that is named like either is still refused.
- The other way round is lost: WordKu 2.1.0 opening a file this program wrote sees ordinary
  equations and an ordinary, unturned canvas, since it does not know the new names.
- The speech-dispatcher client name is `user:warkah:read-aloud`.

## 92. The icon is a letter folded into a W (26 December 2026)

- The app icon is Warkah's: a sheet folded into a W, in three sage greens (`#7E9B76`, `#3F5A3B`,
  `#B4C7AB`), with no tile behind it. The document icon is the same mark on a sheet with a folded
  corner. Both are drawn in SVG, four flat shapes and no text, so no font is involved any more.
- Every file made from them is regenerated: the `.ico` and `.icns`, the hicolor PNGs, and the
  Microsoft Store logos (`packaging/icons.sh`, `packaging/msix/icons.sh`). `iconutil` exists only
  on macOS, so the `.icns` was packed with Pillow from the same render.
- The files keep their names (`wordcraft.svg`, `wordku-document.svg`, `ai.storyteller.wordcraft.png`)
  until the application id changes. The macOS disk image's background still shows the old icon
  and the old name; it changes with the name.

## 93. The application id is io.github.andriyanto.warkah (26 December 2026)

- The id was the original project's, `ai.storyteller.wordcraft`. It names the Linux desktop
  entry, its icon, the MIME and metainfo files, the Flatpak, the window's app id and the macOS
  bundle. All of them are `io.github.andriyanto.warkah` now, and the files with the id in their
  names are renamed.
- The icon files lose the old names too: `assets/app-icon/warkah.svg`, `warkah.ico`,
  `warkah.icns`, `warkah-1024.png`, `warkah-macos-512.png`, `warkah-document.svg`,
  `warkah-document-small.svg`, `warkah-document.ico`.
- To the desktop this is another application: a default-app choice, a pinned launcher or macOS
  preferences made for the old id do not carry over.
- `crates/update` is left alone. It is this repository's copy of the suite's updater and knows
  the original apps by their `ai.storyteller.*` ids; this app only uses it to look for a newer
  version.
- The clipboard format `application/x-wordku-document` is not an application id and is
  unchanged here.

## 94. A newer version is announced in the first window only (26 December 2026)

- At the owner's request. Each document opened from the desktop starts the program again, and
  every copy checked for a newer version at start, so the offer came up in every window.
- Between copies (`apps/warkah/src/first_window.rs`): every running copy holds a shared lock on
  `running.lock` in the settings folder. A copy that can take the lock for itself alone at start
  found nobody else: it is the first, and only it checks at start. When every copy has closed,
  the next one is first again. If the first window closes while another stays, a window opened
  then is not the first. Where the file can't be made or locked, a copy counts as first.
- Inside one copy with several windows (`updates_ui::offer_in`): the offer stays in the window
  it first appeared in. Closing that window with the offer unanswered is Later; the other
  windows don't take it over.
- Help ▸ Check for Updates… is unchanged: it checks in any window and says what it found.

## 95. The program and everything a person sees are called Warkah (26 December 2026)

- The programs are `warkah` and `warkah-cli` (`warkah.exe`, `warkah-cli.exe`); they were
  `wordku` and `wordku-cli`. Release files are `warkah-<version>-…`, the macOS bundle is
  `Warkah.app`, the Windows installer installs into `Produktivitas\Warkah`.
- Every text that said WordKu says Warkah: window titles, About, dialogs, messages, the
  installers, the README, and the names a file carries of the program that wrote it
  (`Application`, `generator`). The translations still find their rows: the catalogues name the
  app WordCraft and `i18n::APP_NAME` is put in its place, as before.
- Windows: the installer keeps its upgrade code, so installing Warkah removes an installed
  WordKu instead of sitting beside it. The file types are registered as `Warkah.Document` and
  so on (they were `WordKu.Document`).
- Microsoft Store: the package is `AndriYanto.Warkah` (family `AndriYanto.Warkah_svk12xe6b7vvw`,
  Store ID `9PJCKBZF2HKK`), a product of its own beside WordKu's.
- Links: the repository is `andriyanto/warkah` and releases are downloaded from
  `andriyanto/warkah-release`.
- The clipboard format two copies of the program use between them is named for Warkah
  (`application/x-warkah-document`, "Warkah Document", `id.andriyanto.warkah.document`), and the
  paste command's parameter is `warkah`. A running WordKu and a running Warkah do not exchange it.
- Environment variables `WORDKU_COVERS_DIR` and `WORDKU_CLAUDE` are `WARKAH_COVERS_DIR` and
  `WARKAH_CLAUDE`.
- Not changed here: the settings folder (still `WordKu`, so nobody's settings are lost; it
  moves, with what is in it, in the next change), `docs/releasing.md` and the release workflow
  (still in andriyanto/wordku-release), the macOS disk image's background, the manuals in
  `docs/manual/`, the screenshot `docs/images/wordku.png`, `crates/update`, and what is still
  named wordcraft (file names, `WORDCRAFT_*`, comments).

## 96. The settings folder is Warkah's, with WordKu's settings brought along (26 December 2026)

- The settings folder is `%APPDATA%\Warkah`, `~/Library/Application Support/Warkah` or
  `~/.config/warkah`; it was `WordKu` / `wordku`.
- The first time the program starts and the new folder is not there, what is in the old one is
  copied into it (`warkah_control_key::adopt_old_settings`): preferences, the user dictionary,
  templates, fonts, the agent's folder, recovery copies. The old folder is left as it is. Left
  out: `running.lock`, `control-key.*` and `logs`, which belong to one run; links; and anything
  past 10,000 files, 512 MiB or eight folders deep. After that the two folders are separate:
  nothing is copied a second time.
- Transcription models are kept with the app's local data (`%LOCALAPPDATA%\Warkah\models` and
  so on). They are gigabytes, so WordKu's folder is moved there, not copied
  (`models::adopt_old_models`), the first time `warkah-cli transcribe` looks for a model.
- An isolated run (`WORDCRAFT_PROFILE_DIR`) has no earlier folder and adopts nothing.

## 97. The update module is only what Warkah uses (26 December 2026)

- At the owner's request. `crates/update` was this repository's copy of craft-libs'
  `craft-update`, the updater of the suite the code came from: about 17,500 lines that could
  detect, install and replace that suite's apps, with a list of them by their `ai.storyteller.*`
  ids. This program only asks whether a newer version exists, says so and opens its page.
- Kept, about 4,500 lines: the check (`check_for_update`), reading GitHub's release list
  (`release`, `version`, `time`), the two windows (`dialog`) and the outcome they show
  (`updater::Status`), their wording (`translate`), HTTP with verified downloads (`http`, which
  the transcription models use too, and `proxy`), and opening a link or a file (`process`).
- Removed: installing and self-updating on every platform, the suite's app list, package and
  Flatpak detection, the launcher's manifest, queue, pins and paths, and their tests. With them
  go the dependencies only they used (`tar`, `zip`, `plist`, `dunce`, `verifysign`,
  `getrandom`); `flate2` and `tempfile` are test-only now.
- The module knows one app and one repository: Warkah, in `andriyanto/warkah-release`. Nothing
  in it names the original suite, WordCraft or WordKu, except one sentence on where it came
  from. No copy of the program looks for a newer version anywhere else.
- The update prompt's colours are the interface's sage (they were the old icon's blue), and
  `WARKAH_PRETEND_VERSION` makes a run count as an older version, to see the prompt.

## 98. The last uses of the original project's name (27 December 2026)

- **Environment variables** are `WARKAH_*` (`WARKAH_PROFILE_DIR`, `WARKAH_CONTROL_PORT`,
  `WARKAH_LANGUAGE`, `WARKAH_DICTIONARIES` and the rest); they were `WORDCRAFT_*`. The old names
  are not read, except `WORDCRAFT_DICTIONARIES`, which the spelling library still honours.
- **The catalogues** in andriyanto/warkah-support name the app Warkah, so the interface no longer
  looks a text up under one name and shows it under another: `i18n` asks the catalogue directly.
  A translated text that speaks of the original project (the copyright line in About) now keeps
  its name in every language; the swap used to rename it too.
- **User dictionaries**: the app's own folder is `…/Warkah/dictionaries` (`~/.local/share/warkah/
  dictionaries` on Linux). The folder under the earlier name, `WordCraft` / `wordcraft`, is still
  searched after it, so dictionaries put there keep working. This is in the vendored spelling
  library (`vendor/craft-libs/crates/proof/src/hunspell.rs`), the one place `vendor/` changes.
- **Files and build names**: `packaging/windows/warkah.wxs`, the Flatpak's build folder, the
  temporary file a save writes (`.warkah-save-…`), thread and temporary-folder names.
- **Text**: comments and documents say Warkah where they mean this program. The sample
  document's link goes to this repository.
- **Still WordCraft, on purpose**: the original project's notices (`NOTICE`, `docs/licensing.md`,
  the copyright line in About and in the Windows file properties), links to `storytold/wordcraft`,
  the history in this note, `ROADMAP.md` and `ATTRIBUTION.md`, the names still read from older
  files (section 91), and the rest of `vendor/`.
- Left for a pull request of its own, because the workflows read them: the pin file
  `wordku-support.rev` and the folder name the support repository is checked out under.

## 99. The installer offers "Launch Warkah" unticked (27 December 2026)

- At the owner's request. The last page of the Windows installer had "Launch Warkah" ticked, so
  Finish started the app unless the person unticked it. The box is still there, unticked:
  `WIXUI_EXITDIALOGOPTIONALCHECKBOX` is no longer set to 1 in `packaging/windows/warkah.wxs`.

## 100. The support pin is warkah-support.rev; releases are made in warkah-release (27 December 2026)

- The file that pins andriyanto/warkah-support is `warkah-support.rev` (it was
  `wordku-support.rev`), and the folder the workflows check that repository out into is
  `warkah-support`. The three workflows, the Flatpak manifest, the test that ties the manifest to
  the pin and the build instructions follow.
- `docs/releasing.md` describes the release as it is made now: by the workflow in
  andriyanto/warkah-release, whose draft lists the pull requests merged since the release before.
  andriyanto/wordku-release keeps the releases under the earlier names; its workflow reads the
  pin under the old name and no longer builds this repository.

## 101. The last places that said WordKu (27 December 2026)

- **The macOS disk image opened without its background.** `dmg-layout.DS_Store` still named the
  volume `WordKu` and the app `WordKu.app`, while `package.sh` already made a volume called
  `Warkah`: Finder finds the background by volume name, so the window would have shown neither
  the picture nor the icon positions. The background is redrawn (a deep green panel, the title
  "Warkah" outlined from Inter SemiBold) and both files are regenerated by `generate.py`.
- **One option lost its translation.** `options.rs` still asked the catalogue for "AutoSave
  documents you have saved in WordKu", a key the catalogues no longer have, so that checkbox was
  English in every language.
- `SECURITY.md` sent reports to the original project's advisories; it names this repository.
  Private vulnerability reporting has to be switched on in this repository's settings for that
  link to work.
- The two manuals are `Panduan_Formula_Warkah.docx` and `Panduan_Canvas_Warkah.docx`, with the
  name changed in their text (60 places) and nothing else; their pictures still show the app as
  it looked under the earlier name. The README picture is `docs/images/warkah.png`, the same
  picture as before.
- `NOTICE` and `docs/licensing.md` name the program Warkah. The copyright notice of the original
  project and the sentence about the earlier licence are unchanged.
- Left as they are, on purpose: what reads files and settings written under the earlier names
  (the `_OLD` constants and their tests), the attribution to WordCraft that its licence asks
  for, the history in this note, and the notice about the lettering of the earlier icon in
  `NOTICE`, which is the owner's to remove.

## 102. The Windows installer's pages carry the Warkah panel (27 December 2026)

At the owner's wish the Windows installer looks like the macOS disk image: a deep green panel
with the icon at the left, and the page's text on the right.

- `packaging/windows/art/` holds three pictures and the script that draws them
  (`generate.py`, resvg and Pillow): `dialog.bmp` for the first and last page
  (`WixUIDialogBmp`), `banner.bmp` for the strip across the progress page (`WixUIBannerBmp`;
  that page is WiX's and has no room at the left, so the panel is at its right end, small),
  and `side.bmp`, the panel alone.
- The two pages the installer adds (who Warkah is installed for, in `install-policy.wxi`, and
  shortcuts, in `warkah.wxs`) show `side.bmp` at the left and their controls beside it, from 135
  units on. Their right side keeps the window's own colour: a checkbox or radio button drawn
  on a white picture shows as a grey box.
- The pictures are named from the source file's folder (`$(sys.SOURCEFILEDIR)art\…`), so
  `package.ps1` and the release workflow pass nothing new.
- Not seen on Windows when this was written: the installer is compiled by the packaging lint's
  Windows job, and how the pages look is for the owner to check on the next build.

## 103. The Windows installer ends on a page about supporting Warkah (27 December 2026)

At the owner's wish the installer's last page says what Warkah is and how to support it.

- `WarkahExitDlg` in `warkah.wxs` takes the place of WiX's `ExitDialog` at the end of a
  successful run. WiX 5 lets that page's place in the sequence be overridden only under its
  own name, so `ExitDialog` is moved to a place with a false condition and is never shown;
  the box to launch has a property of its own (`WARKAHLAUNCHNOW`), as `ExitDialog`, still in
  the package, owns the one it had. It is in Indonesian, like About > Dukungan in the app: a title, three
  sentences (free and without limits, no personal data collected, suggestions welcome), the
  wallets, number and name that `crates/ui-egui/src/support.rs` holds (a test keeps the two
  the same), and the QRIS code.
- The QRIS code is in the page's picture (`art/exit.svg`, `exit.bmp`), redrawn square by
  square from the picture the owner supplied, 3 px a square. It was read back from the
  rendered bitmap, at its size and enlarged 1.5 and 2 times, and gave the same code. The marks
  of QRIS and GPN are not used: they are not ours.
- The box to launch Warkah says "Jalankan Warkah sekarang" and sits in the strip below the
  picture, still unticked. After a repair or a removal the page says only that setup is done.
- The Microsoft Store's package has no installer pages and is not changed: its policy takes
  no donations this way.
- Not seen on Windows when this was written, like the pages of section 102.

## 104. The QRIS code in About > Dukungan, the name it pays to, and the owner's pledge (27 December 2026)

At the owner's wish, so that a contribution does not go astray and people know what is done
with it.

- About > Dukungan draws the QRIS code under the wallets, in code (`support.rs`: `QRIS`, one
  number a row; `qris_ui` paints whole squares on a white card, in the dark theme too), with
  the name it pays to, DeveloperWarkah: a payment app shows that name before the person
  confirms. A screenshot of the page was read back and gave the owner's code.
- The page states the owner's pledge, in his words: 40% of every contribution is set aside for
  education, and an account of what was collected comes with every later update. Nothing in the
  program produces that account; it is the owner's to publish.
- The installer's last page (section 103) names DeveloperWarkah under the code and says the 40%
  in one line where "Berapa pun dukungan Anda sangat berarti" was; the code sits 17 units higher
  to make room, and the text above it is one sentence shorter.
- A test in `apps/warkah` reads the squares of `packaging/windows/art/exit.svg` and compares
  them with `support::QRIS`, square for square, so the installer and the app cannot come to
  show different codes.

## 105. The report page, the pledge reworded, and thanks on the update notice (27 December 2026)

The owner's revision of section 104.

- The pledge in About > Dukungan names what the 40% is for (scholarships, things a school or
  a pupil needs, and the like) and no longer promises an account with every update: the account
  is published from time to time on a page of this repository, `docs/laporan-dukungan.md`,
  which the page links to (`support::REPORT_URL`). The page states the pledge, says that no
  account has been published yet, and holds the form of one in a comment. Filling it is the
  owner's; nothing in the program writes it.
- The notice that a newer version is out carries the owner's word of thanks under the offer
  (`support::UPDATE_THANKS`). `StartupPrompt` in `crates/update` has a line for it (`thanks`,
  `with_thanks`), drawn as the app gives it and not while an update installs. The Microsoft
  Store's copy never shows that notice.

## 106. The official downloads and support address are stated, and pinned (27 December 2026)

The source is open, so anyone can build a copy that asks for contributions elsewhere. Three
things answer that, at the owner's wish.

- The README and `docs/laporan-dukungan.md` say which downloads are the owner's (the releases
  in andriyanto/warkah-release and the Microsoft Store), where a contribution goes and under
  which names, and that a payment app shows the receiving name before the person pays. The
  README also says how to check a download against the release's `SHA256SUMS.txt`, which every
  release has had.
- A test, `where_a_contribution_goes_is_pinned`, holds the wallets, the number, both names and
  a fingerprint of the QRIS code. It does not stop someone who changes the test too; it makes a
  change impossible to miss in a pull request, and the installer's page and picture are already
  tied to the same values by the tests of sections 103 and 104.
- What it does not do: the installers are not signed, so a person cannot tell a changed
  installer from the owner's except by its checksum and where it was downloaded.

## 107. A formula variable's value in running text (27 December 2026)

The first step toward problem-sheet templates (`docs/formula-roadmap.md`, "Templat soal"): the
question of a problem names its numbers, and they follow the formulas.

- **The field.** `DOCVARIABLE "name"`, an ordinary field object, with the value as its result
  (`formula::VALUE_FIELD`). `formula.insertValue {"name"}` puts one at the caret; the Formula
  pane's Variables tab has a button for it. It is refused while the caret is in an equation.
- **Its value** (`formula::update_value_fields`). In the body: the nearest line above that
  defines the variable or was solved for it, else the first one below, so a question may stand
  before the formulas that work it out (on the answer page, say). In another story: the last
  value. A name nothing defines shows `[name?]`. The text is the number as a result is written
  (`format_value`, with the line's own digits and notation) and the value's unit.
- **When.** After every calculation that writes results (so within the same undo step as the
  edit that caused it), when the last formula goes, on insertion, and with Update Fields. A
  locked field keeps its result.
- **What it does not do yet.** The file has no document variables, so updating fields in Word
  replaces the value with Word's error text; Word opening the file shows the saved value.
  Moving a sentence past a definition changes its value only at the next calculation or update.

## 108. Document variables for the values in the text (27 December 2026)

Section 107 left one gap: Word, asked to update fields, replaced a formula value in the text
with an error, because a `DOCVARIABLE` field reads a document variable and the file had none.

- **Written.** `settings_xml` writes `w:docVars` with one `w:docVar` for each variable a
  `DOCVARIABLE` field of the document names, its value the field's result (the last field's
  when several name it), at its place in CT_Settings, after `w:compat`. At most 4,096. A
  document without such fields gets no list.
- **Merged.** A file's own settings are kept (`settings_merge`), and its own document variables
  with them: a variable of the same name is replaced, new ones are added at the end, the rest
  stay byte for byte. Names are compared as text, whatever way each is escaped.
- **The parser moved.** What reads a `DOCVARIABLE` field's name is in the document model
  (`warkah_doc::para::doc_variable_name`, `InlineObject::doc_variable`), so the engine and the
  file writer read it the same way.
- **What remains.** Word gives every field of one name the same value; a name defined again
  further down shows its last value everywhere after an update in Word, until Warkah
  calculates again. Not opened in Word when this was written.

## 109. Formula inputs and checks (27 December 2026)

The second step toward problem-sheet templates: the numbers a person is meant to change are
marked, limited and filled in from one place.

- **Inputs** (`crates/engine/src/cmd/equation/inputs.rs`). A formula variable defined by a
  plain number is an input when the document has a property `WarkahInput.<name>`, whose value
  holds what the input allows (`min`, `max`, `step`, whole numbers only) and its label.
  `formula.input` sets or removes one. `formula.setInput` checks a value against it and writes
  the number into the definition (the run that holds `≔`; a unit's own runs stay), in the
  region's decimal separator; the calculation that follows is part of the same undo step.
  A variable defined by a formula can be marked but not filled in, and says so.
- **Checks.** `WarkahCheck.<n>` holds `left|op|right|message`: a variable against a variable
  (both in base units) or a number (in the unit the variable is written in), or that a value is
  whole. `formula.checks` replaces the list. A check on a calculated variable covers any
  condition a formula can express. A check that does not hold is reported, not enforced: two
  numbers often have to change one after the other.
- **Why properties.** They are in every .docx, survive Word, and need nothing new in the file;
  each is short (Word's own limit for a text property is 255 characters), which is why there
  is one property per input and per check and not one list.
- **The Inputs tab** of the Formula pane lists the inputs with a box each, what each allows and
  what is wrong, then the checks that do not hold. The pane shows it by itself when the
  document has inputs and the caret is not in a formula; a tab the person picked is remembered
  (only a click stores the tab now).
- **Not there yet:** a screen for marking inputs and writing checks (commands and the agent do
  it for now).

## 110. Small additions to Formula from the sample problems (27 December 2026)

Trying the owner's sample problems in Formula showed three gaps.

- **A formula's own grouping of thousands.** `FormulaFormat::thousands`, beside its digits and
  notation: `_T1` or `_T0` in the formula's bookmark name, `"thousands"` in `formula.format`,
  a Thousands list on the picker's Result tab. A year is written `2030` in a document that
  groups thousands. A value named in the text is written the way the line that defines it is.
- **`gcd` and `lcm`** of two or more whole numbers (up to what a double holds exactly), in
  the function table and the picker: a ratio is reduced by its gcd.
- **A result in a chosen unit** worked already (`formula.resultUnit`); a test now holds a speed
  from minutes written in m/s.

## 111. A document's formulas survive a region that writes numbers the other way (27 December 2026)

Found while preparing the sample templates: a document whose formulas were written with a
decimal point did not calculate on a computer whose region uses a decimal comma, and the other
way round. `a ≔ 2.5` was no number there, every line below it failed, and a value named in the
text became `[c?]`. Results were rewritten for a new region; what a person had typed was not.

- **The document says which separator its formulas are written with**: `decimal=comma` or
  `decimal=point` in its `WarkahFormula` property (`FormulaSettings::decimal`). Until the next
  calculation the formulas are read with that separator, not the region's.
- **Formulas still follow the region** (the owner's decision, unchanged). A calculation that
  writes results first brings the document to the region's separator (`sync_decimal`): numbers
  and argument separators in what a person wrote are rewritten (`1.5` to `1,5`, `f(a, b)` to
  `f(a; b)`), units and plain text are left, and what stands after an `=` that shows a result
  is left to the calculation. That happens when a file is opened and when the region is
  changed, as part of the same step.
- **A document from before** names no separator. It is taken to be in the region's, as it
  always was, and says so from its next calculation. One that was in fact written with the
  other separator can be told so: `formula.settings {"decimal": "point"}`, or "Written with" on
  the Formula pane's Settings tab.
- Limits and checks of inputs are numbers in properties, written with a point whatever the
  region; they need no rewriting.

## 112. Two sample problem sheets, built from commands and checked (27 December 2026)

`crates/engine/tests/it/problem_templates.rs` builds a mathematics sheet of four questions and
a physics sheet of three, the way an author or the agent would: text with formula values in it,
formula blocks on a page of answers, the numbers marked as inputs, checks between them. The
test holds every answer, changes the inputs and holds the answers again, names the checks that
fail for numbers that make no sense, holds each sheet to two pages, and opens both where
numbers are written with a decimal comma. With `WARKAH_WRITE_TEMPLATES=<folder>` it writes the
two .docx files, which is how the copies in andriyanto/warkah-support (`templates/`) are made.

What building them showed: a variable's letter must not be a constant's (`e`), a block leaves
an empty paragraph behind that can start a page of its own, and an answer worked backwards
from a chosen year needs its own number format (section 110). The wording and the numbers are
this project's own.

## 113. The installer's last page, as it looked on Windows 11 (27 December 2026)

The owner installed the ARM64 build and sent a picture of the last page (section 103). The
opening paragraph was cut off after three lines ("Saran dan masukan ..."): a line of that
text is about 15 dialog units there, not the 11 or so assumed when the page was laid out
without a Windows to look at.

- The paragraph has 60 units (four lines), from 28 units down; the title moves up to make room.
- The QRIS code in the picture moves 8 px down (it starts 90 units down now), and the lines
  beside it start at 92, each single line 14 units high.
- The name under the code keeps its place, over the code's own white margin.
- The test of the page holds the paragraph's room and the code's new place.

## 114. KeyTips on the window that comes forward (27 December 2026)

The owner: with several windows open, closing the one in front showed the KeyTips (the
letters over the tabs and buttons) on the window behind it, as if Alt had been tapped.

Nobody tapped it. When the app brings a window forward, winit on Windows presses and releases
Alt itself (`force_window_active`: Windows lets a process take the foreground while a key is
going down), and the window that gets the keyboard sees a bare Alt tap, which is what shows
the KeyTips. This is read from the code; it was not reproduced, since no Windows runs here.

- `keytips::focused_just_now`: a window remembers when it last got the keyboard back, and an
  Alt tap that ends within half a second of that (`FOCUS_GRACE`) shows nothing. A window that
  has had the keyboard since it was first drawn has no such moment.
- Test `an_alt_tap_as_the_window_comes_forward_does_not_show_the_key_tips`: the tap with the
  focus shows nothing, the person's tap two seconds later shows the KeyTips.

## 115. Black lines around the ribbon of a second window (27 December 2026)

The owner's picture of three windows at a 125% display scale: the second and third had a
dark line above and below the ribbon, the first did not.

The first window is cleared, before the interface is drawn, with the interface's own
background (`App::clear_color`). A second document's
window is an immediate viewport, and eframe clears those with transparent black, whatever the
app asks. At a fractional scale two panels can leave a pixel between them; what shows there is
the clear colour: the interface's in the first window, black in the others. The cause was
read from the code and the picture; no Windows runs here to see it.

- `app::paint_window_background`: every window paints its whole area in the interface's
  background, under everything else, also in the two frames a window waits for its fonts.
- The copy of eframe (`vendor/egui`, marked `Warkah:`) clears an immediate viewport with the
  interface's background, with wgpu and with OpenGL, so a window does not open black either.
- Test `a_window_paints_its_background_under_everything`, at a scale of 1.25.

## 116. Question packets A, B, C from a problem sheet (27 December 2026)

Stage T4 of the problem-sheet work (sections 107 to 112). The owner's choices: all packets in
one document, the key as a table, the packet's letter in the title and in the footer.

`formula.packets {"count"?, "seed"?, "label"?, "keyTitle"?, "path"?}`
(`crates/engine/src/cmd/equation/packets.rs`) makes two to ten packets of a sheet and opens
them as a new document (or saves them to `path`); the sheet is not changed.

- **What a packet is.** The questions' part of the sheet, with the inputs given other
  numbers and every value in the text turned into plain text. A packet follows no formula:
  it is what is printed. The questions end at the last page break (or section break, or
  paragraph that starts a page) before the first formula, since the answers are on a page of
  their own; a sheet without that break is refused, with the reason.
- **The numbers.** Packet A keeps the sheet's own. For the others each input with a least and
  a most value is drawn from its range, in its step (1 for a whole number; about a tenth of
  the range's size otherwise). A set is taken when the inputs' limits and every check accept
  it, no formula has an error, and no earlier packet has the same set; 400 sets are tried for
  a packet before the command says no numbers were found. The draw is SplitMix64 from `seed`,
  so one seed makes the same packets everywhere; the pane's button gives the time as the seed.
- **The document.** Each packet is a section that starts on a new page, with its letter after
  the title (or on a line of its own when the sheet has no Title paragraph) and in a footer of
  its own, after what the sheet's footer held. The key is the last section, with its own
  footer: a table with a row for each answer and a column for each packet. The inputs', checks'
  and answers' properties are left out of it.
- **The answers.** `formula.answers {"answers": [{"name", "label"?}]}` names the variables
  that are answers, kept in `WarkahAnswer.<n>` properties (`name|label`; a label is the
  question's number, by default its place). A sheet that names none gets a row for every
  variable its answer pages show that is not an input.
- **The words.** "Packet" and "Answer key", or "Paket" and "Kunci Jawaban" where the region is
  Indonesian; `label` and `keyTitle` give others.
- **In the app.** The Formula pane's Inputs tab ends with Question packets: how many, and Make
  packets, with the reason under it when the sheet can't be made into packets.
- The two sample sheets (section 112) name their answers, the physics sheet checks that its
  first answer is a whole number, and the note for the person filling in the numbers is gone
  from the questions' page, where it would have been printed in every packet.

Tests: `packets_of_the_mathematics_sheet` (sections, footers, page count, the key against each
packet's own numbers, the same seed twice, saving to a file), `packets_of_the_physics_sheet_
where_indonesian_is_written`, `packets_need_inputs_a_page_break_and_room_to_draw`, and
`make_packets_opens_them_or_says_why_not` in the pane. Not done here: opening the packets in
Microsoft Word.

## 117. Multiple choice: five options, wrong answers by formula or by step (27 December 2026)

Stage T5 of the problem-sheet work. The owner's choices: the wrong options come from the
author's own formulas and are filled up automatically; five options, A to E; a packet has its
own numbers and its own order of options.

- **Options are value fields.** `choice:<answer>:<1 to 5>` shows an option of the question
  whose answer is the variable `<answer>`, and `key:<answer>` the letter of the right one.
  `formula.insertChoices {"name"}` puts the five in at the caret, each on its line after its
  letter; `formula.insertKey {"name"}` puts the letter in. Being `DOCVARIABLE` fields they are
  written and read like the values of section 107, and Word shows what they held when saved.
- **The wrong options** (`Session::formula_choices`). First the variables the author named for
  the answer (`formula.answers`, `"wrong": [...]`, kept as a third part of the
  `WarkahAnswer.<n>` property): each is a formula of its own, the result of a mistake a pupil
  makes. One that comes out like the right answer or like another is left out. The rest are
  numbers at even steps around the right answer, written like it (its unit, its decimals): a
  step of about a twentieth of the answer, to one digit, and of 1 for a whole number written
  without grouped thousands (a year). An answer above zero gets no option at or below zero.
- **The draw.** Where the right answer falls among the numbers around it, and at which letter
  it stands, is drawn (SplitMix64) from the answer's name and the document's
  `WarkahChoiceSeed` property (`formula.answers {"seed"}`), so the options stay where they are
  while the numbers are changed, two questions do not move together, and
  `formula.packets` gives every packet after A a seed of its own.
- **In a packet's key** an answer whose question shows options is its letter.
- A third sample sheet, `Latihan TKA Matematika Pilihan Ganda`, is built and checked by
  `problem_templates` beside the other two.

Tests: `a_question_has_five_options_and_the_key_its_letter`, `options_are_five_different_ones_
written_like_the_answer`, `packets_of_a_sheet_with_options_have_letters_in_the_key` (each
packet's letters against the answers worked out from its own numbers). Not done: a button for
the two insert commands (they are reached by command, as inputs, checks and answers still
are), and opening the files in Microsoft Word.

## 118. The Formula pane's Author tab (27 December 2026)

Until now a problem sheet's inputs, checks, answers and options were set by command only
(sections 109, 116, 117). The pane has a fourth tab before Settings, Author
(`crates/ui-egui/src/formula_author.rs`), that runs those same commands:

- Each formula variable has a box that says what it is: a variable, an input or an answer.
  Changing it undoes what it was first, so a variable is never both.
- An input shows its label for the Inputs tab, its least and most value, its step and whether
  it takes whole numbers only; a box left empty clears that limit. What stops it being filled
  in (a definition that is not a plain number) is said under it.
- An answer shows its question's number and its wrong answers (variables, parted by commas),
  and two buttons that put its question's five options, or the letter of the right one, at
  the caret.
- The checks are listed, each with a button that removes it, and a new one is typed below: a
  variable, how it compares, a variable or a number, and what to say when it does not hold.
- A command that refuses says why at the top of the tab.

Tests: `a_variable_becomes_an_input_or_an_answer`, `checks_are_added_and_removed`,
`the_author_tab_shows_roles_limits_and_checks` (the tab drawn, its controls named, Insert
options pressed). The tab was looked at as the test draws it, not in the desktop app.

## 119. Problem sheets in File › New (27 December 2026)

Stage T6. The sample sheets were files in the support repository that had to be found and
opened by hand; File › New now offers them.

- **Embedded when the app is built.** `crates/engine/build.rs` takes every .docx in
  `templates/` of the support checkout (`CRAFT_I18N_DIR`, the commit in `warkah-support.rev`)
  into `SHEET_TEMPLATES`, at most 64 files of at most 4 MiB. A build without that folder has
  none, and no section for them. Nothing is fetched while the app runs.
- **Commands** (`crates/engine/src/cmd/sheet_templates.rs`): `file.listSheets` names them,
  `file.newSheet {"name", "replaceBlank"?}` makes a new document from one, read like any
  .docx, with the values in its text written as the region writes numbers.
- **File › New** has a Problem sheets section under the built-in templates, a tile for each
  with its first page drawn; the search box covers them. A click opens the sheet and shows
  the Formula pane, which opens on Inputs for such a document.
- The pin (`warkah-support.rev`) is not moved here: it is read by CI, the release and the
  Flatpak file, so it moves in a change of its own. Until then a build from the pinned commit
  shows no sheets; a build against the support repository's `main` shows them.

Tests: `a_sheet_opens_as_a_new_document_with_its_inputs`,
`the_embedded_sheets_open_and_pass_their_checks` (every sheet the build holds has inputs and
passes its own checks), `new_lists_the_problem_sheets_and_opens_one`. Here the support
checkout was at its `main`, with two sheets; CI builds from the pin, with none, where the same
tests check that nothing is listed.

## 120. The support pin moves to the commit with the problem sheets (27 December 2026)

`warkah-support.rev` and the Flatpak file's commit move from `1cb3b7f` to `bb2f5b0`, the
support repository's `main` after its `templates/` folder came in. Between the two only that
folder and its row in `ATTRIBUTION.md` were added: the translations, the language data and the
fonts are the same files. With it a build from the pin embeds the two sample sheets (section
119), and CI runs the tests of that section with sheets to open. A third sheet, with multiple
choice, waits in a pull request there; taking it in is another move of the pin.

## 121. The support pin takes in the multiple-choice sheet (27 December 2026)

`warkah-support.rev` and the Flatpak file's commit move from `bb2f5b0` to `9f5811f`, which
adds `templates/Latihan TKA Matematika Pilihan Ganda.docx` (section 117) and its lines in the
templates' README and `ATTRIBUTION.md`; nothing else changed between the two. File › New now
offers three problem sheets.

## 122. The Format Painter reads letters, and a click paints a paragraph (28 December 2026)

The owner's recording, on a report with a table of contents: a black heading selected, the
Format Painter, another heading selected, and that one turned blue, the colour of its style.

- **The cause.** A heading a table of contents points at starts with a bookmark, a marker
  that takes a place in the paragraph's text and has no formatting. A heading selected whole
  starts at that place. The painter read the formatting of the selection's first place, got
  none, and painting cleared the target's own formatting and put nothing in its place.
  `painter_source` reads the first place in the selection that is text, passing over markers
  and objects.
- **The caret alone.** With nothing selected the painter reads the character before the
  caret (else the one after; an empty paragraph gives what would be typed in it) and
  remembers that it was picked that way (`Painter::paragraph`): what it holds is that
  paragraph's look.
- **A click.** The canvas only painted when the release left a selection, so a click did
  nothing and a paragraph had to be selected to be painted. A click paints now: picked from
  the caret, all of the clicked paragraph's text, what is typed at its end, and its paragraph
  formatting and style; picked from selected text, the word clicked and the paragraph
  formatting, as in Word.
- **Painting selected text** gives the paragraph formatting too when the selection starts at
  the start of the paragraph's text, markers before the first letter not counting (it had to
  start at the paragraph's very first place).
- The painter's state is a struct (`warkah_engine::Painter`) in place of a tuple; a link
  painted over stays a link, as before, and being a link is not picked up.

Tests: `format_painter_reads_the_first_letter_not_a_bookmark_before_it`,
`format_painter_from_the_caret_paints_the_whole_paragraph_clicked`,
`format_painter_from_a_selection_paints_the_word_clicked`, and in the canvas
`one_click_with_the_format_painter_paints_the_paragraph_clicked`. The owner's document was
run through the commands before and after: before, the painted heading lost its colour;
after, it is black like its source. Update to Match Selection reads the selection the same
wrong way; that is the next change.

## 123. The Format Painter and a list number (28 December 2026)

The owner, of section 122: painting "I PENDAHULUAN" onto "II DATA PROYEK" made the words black
and left the "II" blue.

A list number is written in the formatting of its paragraph's mark, and painting selected text
formatted the selection's characters only. A paragraph whose text is selected whole, from its
first letter to its last (markers before and after not counting), now has its mark painted
too, so its number, and what is typed at its end, follow. Part of a paragraph leaves the mark
alone. A click after picking with the caret alone already painted the mark.

Test: the first of section 122's holds the mark for both cases. On the owner's document the
page was drawn before and after: the "II" is blue before, black after.

## 124. Modify Style: a side menu of pages and a preview (28 December 2026)

The owner asked for Modify Style to cover a style's whole formatting, as Word's does through
its Format menu, in a dialog of Warkah's own design: a side menu down the left with the
background of the File menu's, a page of settings for each entry, a preview filling the room
beside them, and palettes for colours. The design was reviewed first as a mock-up at 900 × 620.

- **The dialog** (`crates/ui-egui/src/dialogs/modify_style.rs`, its `pages.rs` and
  `preview.rs`): Styles (name, type, base style, next paragraph style, quick formatting, shown
  in the gallery), Fonts (font, style, size, the colour grid of the document's theme, underline
  and its colour, effects, character spacing), Paragraph (alignment, outline level, indents,
  spacing, line spacing, breaks), Tabs (stops with alignment and leader), Border (the Borders
  and Shading dialog's lines editor, and shading), Frame, Numbering (a library and the style's
  list level: format, number style, start, alignment and indents, what follows the number) and
  Text Effect (fill, outline, shadow, glow, reflection). A character style shows Styles, Fonts
  and Text Effect only. The bottom bar sums the style up. It opens 880 × 540 inside the dialog
  frame and smaller in a small window, where the page scrolls.
- **The preview** lays out paragraphs in the style as edited between grey paragraphs in Normal,
  through the document's own layout and renderer: the font, numbering (two headings, so I and
  II show), tab leaders, borders and text effects as they print.
- **Fields and OK.** The fields show the style as it resolves, with what it inherits; a change
  is written into the style's own formatting. OK sends one `styles.modify` with only what
  changed since the dialog opened: one undo step, and another window that changed the same
  style meanwhile keeps its change.
- **`styles.modify`** takes `clear` (properties the style stops setting, so it inherits them
  again), `basedOn` (not itself or a style based on it, and of its kind), `quick`, and
  `numbering` (`null`, or levels as `list.define` takes them and the style's level: a new list,
  its level linked to the style; a list that linked a level to the style no longer does).
- **Windows.** Each document window has its own dialog, on its own document's style; the
  dialog's page and edits are kept in the window's state while another window is drawn.
- `ui.dialog` `modifyStyle` opens it on the caret paragraph's style.
- **Frames.** Layout places a paragraph's frame in headers, footers, table cells and text
  boxes, not yet in the body text; the Frame page says so, and the setting is kept in the style
  and in saved files.

Tests: engine `modify_style_clear_unsets_only_the_named_properties`,
`modify_style_changes_base_and_gallery`, `modify_style_gives_the_style_its_own_numbering`; in
`crates/ui-egui/src/dialogs/modify_style/tests.rs` OK sending only what changed, pages and OK,
Cancel, Numbering, a character style's pages, own tab stops, and every page drawn in a large
and a small window; in `windows/tests.rs` two windows on one document and a third on another.
The desktop app was not run.

## 125. Text frames in the body text (28 December 2026)

Section 124 left frames in the body text unplaced: layout placed a paragraph's text frame
(`w:framePr`, its own or its style's) in headers, footers, table cells and text boxes only, and
ran a framed body paragraph with the text.

- **Placed apart** (`crates/layout/src/flow.rs`, `place_framed`), the way a header or cell
  places one: as wide as the frame (its widest line when the frame gives no width), as tall as
  it says or as its text, where its position, alignment and anchors put it on the page
  (`boxes::frame_float`, `floats::float_rect`), taking no room in the flow. Its wrap area joins
  the page's, so the text after it wraps around it, or goes under it for text above and below
  (`notBeside`).
- A frame anchored to the paragraph that would run past the bottom of the column goes to the
  next page; Page break before still applies.
- Not in Web Layout (no pages), and not a paragraph that ends a section.
- The Frame page of Modify Style no longer says frames aren't placed in the body.
- Not yet: Word stacks consecutive paragraphs with the same frame in one frame; here each is
  placed by itself.

Tests: layout `a_text_frame_in_the_body_floats_beside_the_text` (own frame and style's frame
beside the text, `notBeside` under it; fails without the change), engine
`layouts_with_body_text_frames_are_the_layouts_from_scratch` (random edits on a document with
framed paragraphs, the layout checked against the document laid out from scratch, and once with
pagination resumed before every block). Layout, engine, render, PDF, DOCX and formats test
suites pass. Not compared with Word on a real document.

## 126. Update to Match Selection reads letters and takes the list number (28 December 2026)

The owner's recording, on the report of section 122: Update to Match Selection on a black
heading did nothing, and Heading 1 applied to a heading numbered "II" made it "1" and blue.

- **The first letter.** Update to Match read the formatting of the selection's first place,
  the bookmark a table of contents points at, which has none, so the style didn't change. It
  reads the first letter now, past markers, as the Format Painter does (section 122,
  `painter_source`). New Style from the selection read the place before the caret the same
  way and reads the first letter too.
- **The list number.** The report's headings are numbered I, II by a list of their own, while
  Heading 1 is tied to another list (1, 2). Update to Match left the style's list as it was on
  purpose, so applying Heading 1 again took the heading's own list away and gave it the
  style's. Now, as in Word, a numbered paragraph's list goes into the style, and the selected
  paragraphs no longer keep it as their own; a paragraph with no list of its own leaves the
  style's numbering alone. The style's outline level is still kept.

Tests: `update_to_match_reads_the_first_letter_not_a_bookmark_before_it` (and New Style from
the selection) and `update_to_match_takes_a_numbered_paragraphs_list_into_the_style`; both fail
without the change. On the owner's report, Update to Match from "I PENDAHULUAN" selected whole,
then Heading 1 applied to "II DATA PROYEK": the heading stays "II", black, as before it.

## 127. Update to Match and the Format Painter: every kind of formatting (28 December 2026)

The owner asked whether Update to Match Selection and the Format Painter take all of a
paragraph's formatting (tab stops, frame and the rest), not only the font.

They do: Update to Match compares every paragraph and character property of the model (all but
the style, its outline level, links and revision marks), and the painter copies the paragraph
properties whole and every character property. A test now holds this for tab stops, a frame,
borders and shading, indents, spacing, keep lines, small caps, character spacing and scale,
underline and text effects: the paragraph made to match, and the one painted, resolve to what
the source does.

One gap it found: a paragraph's own tab stops add to its style's, and Update to Match took the
paragraph's own stops in place of both, so a style not based on the paragraph's style lost the
stops the paragraph had from its own style. They are merged as they resolve now.

Test: `update_to_match_and_the_painter_take_every_kind_of_formatting` (its tab-stop part fails
without the change).

## 128. Format Painter and style changes: other documents and protection (28 December 2026)

The owner asked for the Format Painter and Modify Style to be audited on a cover page, a table
of contents, the document's pages and per window. Painting works into and out of a cover's text
boxes, headers, footers and table cells, in one undo step; a table of contents' style changed in
Modify Style stays after an update; each window has its own Modify Style. The audit found:

- **Painting in another document.** The painter is shared by every window, as the clipboard
  is, so formatting picked in one document can be painted in another, as in Word. The paragraph
  took the first document's style and list ids, which the other doesn't have or means something
  else by: it showed as Normal, its number from another list. The painter now keeps the styles
  the formatting names (with their base styles) and their lists' levels; painting in another
  document uses a style it has by name, brings in one it hasn't, brings the lists in, and
  changes the ids to that document's, once per document (again after an undo took them away).
- **Protection.** Modify Style and Update Style to Match Selection change a style's definition,
  which isn't tracked: under Restrict Editing they were allowed in tracked-changes mode and
  reformatted every paragraph in the style with no revision. They wait for Stop Protection in
  every mode now, as the document's properties do (`protect::greyed_out`), and their buttons
  (the Styles gallery's and pane's menus, Manage Styles, Table of Contents › Modify) are greyed
  out with the reason, where OK used to close the dialog and lose its settings.
- Not a fault, after a closer look: painting under Track Changes records character formatting
  as a revision, as Bold does. The audit's case had no character formatting of its own to
  paint.

Tests: `the_format_painter_brings_styles_and_lists_into_another_document` (fails without the
change), `protect::tests::a_style_change_is_refused_under_protection` (tracked-changes mode
fails without it), `style_buttons_are_off_while_the_document_is_protected`.

## 129. Deleting, renaming and copying in a style under protection (28 December 2026)

After §128 the owner asked for the rest of the style sheet's commands to follow Modify Style.
Delete Style, Rename Style and copying styles in through the Organizer change the style sheet,
which isn't tracked: under Restrict Editing in tracked-changes mode they still went through and
reformatted every paragraph in the style with no revision to show for it. They now wait for Stop
Protection in every editing mode, as Modify Style and Update to Match Selection do. Formatting
limited to styles alone (no editing restriction) keeps its own check, which already refuses
copying in a locked style. The Styles pane's and Manage Styles' Delete, and the Organizer's
Copy, Delete and Rename, are greyed out while the document is protected, with the reason on
hover.

Tests: `protect::tests::a_style_change_is_refused_under_protection` now covers the three
commands (it fails without the change), `style_buttons_are_off_while_the_document_is_protected`
covers their buttons.

## 130. Automatically update (28 December 2026)

Word's Modify Style has Automatically update (`w:autoRedefine`): formatting a paragraph in the
style directly redefines the style, and every paragraph in it follows. Warkah didn't have it:
a document using it lost the setting when opened and saved here. Now:

- `Style::auto_update`, read from and written to `w:autoRedefine` (after `w:link`, as CT_Style
  orders it; only on paragraph styles); `styles.modify` takes `autoUpdate`, and the Modify
  Style dialog's Styles page has the check box (greyed out for Normal and character styles).
- After a command that formats paragraphs directly (the `format.*` and `para.*` commands that
  set formatting, not Clear Formatting, Change Case or style commands), a paragraph in such a
  style hands the formatting to its style, as Update to Match Selection does (§126, the same
  code): paragraph formatting always, character formatting only when the whole paragraph was
  formatted, so a bold word stays a bold word. It is part of the command's undo step.
- Not while changes are tracked or the document is protected, as §129: a style's definition
  isn't tracked. The formatting then stays direct, and tracked.

ODT (`style:auto-update`) and RTF (`\sautoupd`) don't read or write it yet.

Tests: `a_style_that_updates_automatically_takes_paragraph_formatting` and
`a_style_that_updates_automatically_takes_formatting_of_the_whole_paragraph_only` (both fail
without the change), `a_style_doesnt_update_automatically_while_changes_are_tracked`,
`only_a_paragraph_style_updates_automatically`, the docx round trip
`a_style_that_updates_automatically_round_trips`, and the dialog's
`automatically_update_is_sent_and_normal_cant_have_it`.

## 131. Units in Modify Style (28 December 2026)

The owner asked for the Modify Style dialog's lengths, shown in inches, to be offered in
millimetres or centimetres. The dialog already showed lengths (indents, tab stops, frame size
and position, list positions) in File › Options › Advanced › Measurement units, which follows
the region when not set (inches in the United States), and took another unit typed in
(`2 cm`), but said nothing about it. Its bottom bar now has a Units box: Centimeters,
Millimeters or Inches. It sets that same option, so the ruler and the other dialogs follow, and
it is remembered. Spacing, font sizes and border widths stay in points, as in Word.

Test: `the_units_box_shows_lengths_in_centimetres` (an indent of half an inch reads `0.50"`,
then `1.27 cm`).



## 132. New documents in Arial (28 December 2026)

New documents used Word 365's fonts, Aptos for the body and Aptos Display for headings. They
are Microsoft's, come with Office and can't be bundled (font files aren't kept here, and these
aren't open), so on most computers the font box said "not installed" and a substitute was
drawn. The owner chose Arial: new documents' Normal, headings, Title and theme fonts
(`BODY_FONT`, `HEADING_FONT`) are now Arial, installed on Windows and macOS and drawn with a
metric-compatible open face (Liberation Sans, Arimo) where it isn't. The Craft theme and a new
watermark follow.

Files from elsewhere don't change: text whose document names no font at all still resolves to
Aptos (`UNNAMED_FONT`, also what RTF and ODT export write then), and a .docx with no theme part
keeps Aptos and Aptos Display as its theme fonts.

Tests: `new_documents_are_in_arial_and_files_without_a_theme_keep_aptos` (the part about a file
without a theme fails without the reader's change); `modify_style_font_box_finds_the_family`
now types a bundled family, since Aptos Display is no longer listed.

## 133. Font › Set As Default (28 December 2026)

After §132 the owner asked for Word's Set As Default in the Font dialog, so a person can
choose the default font themselves. The dialog's Set As Default button offers **This document
only** and **This document and all new documents**, as Word asks; the font and size in the
dialog become the default for Normal text (the document defaults, and Normal's own where it
names a font or size). Headings keep their style's font, and text with its own font keeps it.

- `format.setDefault {"font"?, "size"?, "scope"?: "document" | "all"}`: one undo step in the
  document. With `all` it is also saved (`Prefs::default_font`): every new blank document
  (`file.new`) starts with it, and so does the blank document a session starts with, while
  nobody has touched it (`Session::apply_default_font`, not an edit). A damaged saved value
  reads as none.
- Refused under Restrict Editing (as §129) and when formatting is limited to styles.
- Without a saved default, new documents are Arial 12 pt (§132).

Tests: `set_as_default_font_changes_this_documents_normal_text`,
`set_as_default_font_for_new_documents`, the protection test with `format.setDefault`, and the
dialog's `font_dialog_set_as_default_changes_normal_text`.

## 134. OpenType number forms, spacing, stylistic sets and contextual alternates (28 December 2026)

For the redesigned Font dialog's OpenType page the owner asked for every setting Word's Font ›
Advanced has, not only Ligatures. The model gains `CharProps::num_form` (`w14:numForm`:
default, lining, old-style), `num_spacing` (`w14:numSpacing`: default, proportional, tabular),
`stylistic_sets` (`w14:stylisticSets`, a mask of sets 1 to 20) and `contextual_alternates`
(`w14:cntxtAlts`). They are read and written in .docx after `w14:ligatures`, in [MS-DOCX]'s
order, inherit through styles like any run property, and reach the shaper as `lnum`/`onum`,
`pnum`/`tnum`, `ss01`–`ss20` and `calt` (`layout::para::chars::opentype_features`). Left unset,
or Default, they leave the font's own, so documents that don't use them lay out as before.
ODT, RTF and HTML don't carry them yet.

Tests: `layout::tests::opentype::*` (the figures and Cyrillic alternates of the bundled Source
Serif 4 change; they fail without passing the features), the docx
`opentype_features_are_read_and_written_in_order` and `every_char_prop_round_trips`.

## 135. Theme fonts as references: +Body and +Headings (28 December 2026)

Word's Font list starts with +Body and +Headings, the document theme's minor and major fonts;
text in them follows when the theme's fonts change (Design › Fonts). Warkah turned them into
plain font names as a file was read. The owner asked for real references:

- `CharProps::font_theme` (`ThemeFont::Minor` for +Body, `Major` for +Headings) beside
  `font`, which keeps the name it is now, so layout, export and everything else that reads the
  font are unchanged. `ResolvedChar::font_theme` says which theme font resolved text is in.
- .docx: read from `w:asciiTheme`/`w:hAnsiTheme` (`minorHAnsi`, `majorHAnsi`…), written back
  beside `w:ascii`/`w:hAnsi`. A font named directly drops the reference (`CharProps::overlay`).
- New documents: Normal text is +Body; Heading 1, Heading 2 and Title are +Headings, the
  other headings +Body, as in Word.
- `Document::refresh_theme_fonts` gives text in a theme font the theme's fonts as they are now,
  in the defaults, the styles and every run of every story; Design › Fonts and Themes run it.
  Styles that name a font of their own keep Design › Fonts' earlier guess.
- `format.font {"name": "+Body"}` (or `"+Headings"`) and `format.set {"props": {"fontTheme":
  "minor"}}` set a theme font; `format.state` reports `fontTheme`.

Tests: `theme_fonts_follow_design_fonts` (fails without the refresh), the docx
`theme_fonts_round_trip`.


## 136. The Font dialog laid out as Modify Style (28 December 2026)

The owner approved a design for the Font dialog in the shape of Modify Style (§124): a side
menu (Font, Effects, Character Spacing, OpenType, Text Effects), the page's fields, a preview
and a bottom bar with Set As Default, a summary, OK and Cancel, with Word's Font dialog's
settings all there (`dialogs/font_dialog.rs`).

- Font: the font list with +Body and +Headings first (§135), font style, size, the Asian
  text font where Asian text is in use, the complex-script font, the colour palette, and the
  underline style and colour.
- Effects: tiles for strikethrough and double strikethrough, superscript and subscript, small
  caps and all caps, hidden, outline, shadow, emboss and engrave (pairs turn each other off,
  as in Word), the emphasis mark and the highlight.
- Character Spacing: scale; spacing (Normal, Expanded, Condensed) and position (Normal,
  Raised, Lowered) by points; kerning.
- OpenType: ligatures, number spacing, number forms, stylistic sets and contextual
  alternates (§134).
- Text Effects: Modify Style's page, shared (`modify_style::pages::text_effects`).
- The preview draws the selected text as edited, large and in a sentence of grey text, with
  a pangram, by the document's renderer, and says which font the theme's is or what a missing
  font is shown as.

OK still sends only what changed (#505): the fields the dialog always had as before, the
pages' others (`FontMore::chr`) as edited, in one step. Set As Default with a font named
directly drops the theme reference; with +Body it keeps it; Design › Fonts leaves a default
font named directly alone.

Tests: `every_font_dialog_page_draws` (each page in a large and a small window;
`WARKAH_FONT_DIALOG_SHOTS` saves pictures), `font_dialog_pages_send_what_they_change`,
`font_dialog_shows_and_sets_the_theme_fonts`, `set_as_default_font_names_or_follows_the_theme`,
and the Font dialog's earlier tests, unchanged.

## 137. The Font dialog matched to its approved design (28 December 2026)

The owner compared §136 with the approved design and found the Font page and others
different. This change follows the design (`dialogs/font_dialog.rs`):

- Font: three framed lists side by side as in the design, font, font style and size, each
  with its box above; +Body and +Headings first with the theme's font beside them, the
  current font listed even when it is missing ("not installed"), and the list narrowed only
  while part of a name is typed. The styles are shown in their own style. The colour palette
  is the theme row, two tints, a shade and the standard colours.
- Effects: the design's nine tiles (shadow and engrave are on Text Effects; emboss turns
  engrave off).
- Character Spacing: scale is a list of values; the preview shows "AVA To" on a dashed
  baseline.
- OpenType: the preview shows two amounts in rupiah and "office · fluff · Th", with a line on
  whether ligatures are on.
- Text Effects: the page of the design (fill colours, outline, glow size, reflection, and
  shadows as tiles). The design's inner and perspective shadows are not in the model; the
  tiles are None, Outer, Below, Left and Soft, from the model's presets.
- The preview: "Your selected text", the selection in a sentence between grey lines, then the
  page's sample and the font's line. The side menu names the paragraph style under the
  selection. Set As Default's menu says what becomes the default, with a line under each
  choice. The summary leaves out "Font:".

Not done from the design: the shaded band for each letter on Character Spacing (the preview
is a picture, without the letters' positions), the arrow on Set As Default, and "(Use Latin
font)" in the Asian and complex-script boxes.

## 138. The Font dialog drawn as its design, edge to edge (28 December 2026)

After §137 the owner asked for the look of the approved design itself: its layout, frames,
arrangement, text and button sizes, and the colours of what is selected or in focus. The
dialog now follows the design's measurements (`dialogs/font_dialog.rs`, `Look`):

- The window adds no margin for this dialog (`dialogs/chrome.rs`): the side menu (180
  points), the page (padding 12 by 18) and the preview column meet its edges, over a
  56-point bottom bar, in a body of 900 by 584 points where the window allows.
- Side menu: the design's icons, 34-point items, the selected one in the dark green.
- Page: 16-point titles; 12-point labels without Word's colon; boxes 26 points tall with
  13-point text and a light border; a 128-point label column with the boxes to the page's
  right edge (Asian and complex-script fonts, emphasis, highlight, OpenType); the underline
  boxes fill their column; the font and size lists scroll and show their scroll bar.
- Character Spacing in the design's grid (label, box, By, amount) and the kerning row as
  designed; notes after a light rule.
- Effects and shadow tiles with the design's borders and the light green when on; Text
  Effects' fill is the theme colours (the chosen one again returns to the text's own colour).
- The preview column tinted, with a white page and a soft shadow.
- The bottom bar: Set As Default with its chevron, the summary, OK (filled) and Cancel at the
  right, 30 points tall; Set As Default's menu opens above it, as designed.
- In dark mode the theme's nearest colours stand in for the design's light ones.

Tests: `font_dialog_font_and_size_lists_scroll`, `font_dialog_boxes_reach_the_pages_right_edge`.

Still different from the design: the Asian and complex-script boxes are the font box used
elsewhere (type to find a font), drawn as that box is.

## 139. The Font dialog's drop-downs and lists finished as designed (29 December 2026)

The owner's review of §138:

- Every drop-down in the dialog has the design's arrow, a "V" drawn as a line
  (`font_dialog::chevron`), in place of the filled triangle.
- The Asian and complex-script font boxes are drawn as the design's boxes
  (`widgets::font_combo_designed`): one outline round field and arrow, 13-point text, and
  exactly the width asked for. Elsewhere the font box is as before.
- The boxes under the font lists end where the size list ends: their width is measured from
  the lists' row as drawn, not from the width offered before it.
- The font and size lists show their scroll bar, thin and grey as designed; the page's white
  widget fill had hidden the bar's handle. A list that fits (font style) shows none.

Test: `font_dialog_boxes_reach_the_pages_right_edge` now compares the right edges to within
three points, the script font boxes included.

## 140. The Font dialog is the window's own (29 December 2026)

The owner asked for an audit of the Font dialog: one dialog and its settings belong to one
window, and are not shared with another Warkah window. What was found:

- The dialog itself (its fields, page, pending changes) is kept per window (`WindowUi::dialog`),
  and OK sends only what was changed in it, to the document and selection of its own window
  (`dialogs::font::apply_font`). Two windows on one document each keep their changes.
- Shared: egui keeps a list's scrolling, a text box's state, the "scrolled to the selection
  once" mark and the like by id, in one store for the whole app, and every window's Font
  dialog had the same id. Opened in two windows, the second dialog's lists used the first's
  scrolling and marks. The Font dialog's window id now carries its window
  (`dialogs/chrome.rs`), and the preview's measured baseline is kept per window too.
- What is meant to be shared: Set As Default › "This document only" changes the document, so
  every window on that document shows it; "This document and all new documents" saves the
  default for new blank documents, for the whole app (as Word's Normal template).
- The preview pictures and the missing-font notes were already per window (`WindowUi`), and
  the Colors dialog's open mark per window (`colors::open_flag_id`).

Other dialogs are drawn with the same kind of id and may share their egui state the same way;
they are not changed here.

Test: `windows::tests::the_font_dialog_in_two_windows_keeps_its_own_state_and_document`
(failed before: the second window's dialog added none of its own scroll states).

## 141. Every dialog is its window's own (29 December 2026)

§140 made the Font dialog's egui id its window's own. The owner asked for the rest: every
dialog drawn by `dialogs::show` now has an id that carries its window
(`dialogs::chrome::dialog_id`), and so do the built-in file browser, the Colors dialog and the
Read Aloud player. Their state was already the window's (`WindowUi`); only egui's store of a
box's or list's state by id was shared, so two windows showing the same dialog used one
dialog's scrolling and box state.

Not changed: the windows that are the app's, not a window's (Check for Updates, the Zotero
alert, Add a language).

Test: `windows::tests::every_dialog_is_its_windows_own` (Modify Style and Bookmark in two
windows at once; it failed before for Modify Style, `11 -> 11`).

## 142. Modify Style laid out as the Font dialog (29 December 2026)

The owner asked for Modify Style to take the Font dialog's layout (§138): its side menu's and
preview's frames, edge to edge with no bezel, and its buttons' size. Its pages are as before.

- The window adds no margin for it (`dialogs/chrome.rs`); the body is the Font dialog's 900
  by 584 points where the window allows.
- The side menu: 180 points, flush with the window's edge, items 34 points tall, the selected
  one in the dark green (`font_dialog::nav_item`, shared with the Font dialog).
- The page: padding 12 by 18, a 16-point title.
- The preview: the Font dialog's column (`font_dialog::preview_column`): tinted, a rule on its
  left and a white page with a soft shadow, no frame round it.
- The bottom bar (`font_dialog::bottom_bar`): the units with the design's arrow, the summary,
  and OK (filled) and Cancel, 30 points tall and at least 80 wide (`font_dialog::bar_buttons`).

## 143. Modify Style's Fonts page as the Font dialog's (29 December 2026)

The owner asked for Modify Style's font settings to look and work as the Font dialog's. Its
Fonts page (`modify_style/pages.rs`, `fonts`) is now built from the Font dialog's pieces
(`font_dialog`: `list_box`, `palette`, `form_style`, `form_grid`, `combo`, `effect_tile`,
`shift_row`):

- the font, font style and size lists side by side, each with its box above; +Body and
  +Headings first with the theme's family beside them; picking +Body or +Headings makes the
  style follow the theme's font (`font_theme`), not the family it is now;
- the Asian and complex-script font boxes, to the lists' right edge;
- Font colour (Automatic and the palette) and Underline (style and colour);
- the Font dialog's nine effect tiles, and its Character Spacing grid and kerning row.

What is typed in the font and size boxes is kept while it is typed (egui's store, under the
window's own dialog id, §141); a whole family name or a size from 1 to 1638 points sets the
style's.

Also fixed in both dialogs' lists: a selected row out of sight stopped before asking to be
scrolled to, so a size of 20 stayed below the size list's end; and the scroll is asked for on
a frame that is drawn, not the window's first, unseen one.

Test: `modify_style::tests::the_fonts_page_is_the_font_dialogs`.

## 144. Support by QRIS alone; suggestions by WhatsApp (29 December 2026)

At the owner's request Warkah no longer asks for support by GoPay or DANA. About › Dukungan
(`crates/ui-egui/src/support.rs`), the Windows installer's last page
(`packaging/windows/warkah.wxs`), the README and `docs/laporan-dukungan.md` keep the QRIS code
a.n. DeveloperWarkah only, and say instead that suggestions and feedback go to WhatsApp
`085110534589` (`support::FEEDBACK_WHATSAPP`, with a button that copies it in the app). The
wallets and the name they were in (`WALLETS`, `ACCOUNT_NAME`) are gone; the pinned values in
`where_a_contribution_goes_is_pinned` are the WhatsApp number and the QRIS code. The Microsoft
Store's copy still shows no Dukungan page.

The installer page was not built or seen here: its new lines are laid out in dialog units like
the ones they replace and need a look on Windows.

## 145. Change Cover; the caret stays in the text (29 December 2026)

The owner saw the caret stuck in the top left corner of a cover page just inserted, and asked
that a document with a cover can change it rather than have the button greyed out.

- The caret: `insert.coverPage` put it at the start of the body, in front of the cover's mark
  and before any shape anchored there, which shows in the page's corner. It now leaves the
  selection where it was in the document's text (moved down past the cover's paragraphs); a
  selection on a cover being replaced goes to the start of the text after the cover and blank
  pages (`cmd/insert/cover.rs`).
- Change Cover: the command is no longer off when the document has a cover. The cover there
  (its paragraphs, up to the one that ends its section) is taken out and the template's put in
  its place, as Word replaces a cover; blank pages after it and the text stay, and one undo
  brings the old cover back. The ribbon's button reads Change Cover while there is a cover,
  the dialog's title too, and its Insert button reads Change (`ribbon/insert.rs`,
  `dialogs/cover_page.rs`, `dialogs/chrome.rs`).

Tests: `the_caret_stays_in_the_text_and_change_cover_replaces_the_cover` (engine), and the
ribbon's cover test and the cover-export test updated for the new behaviour.

## 146. Notulen: a recording written out and drafted into minutes (29 December 2026)

The owner asked for minutes of a meeting from a recording, by two ways that ship together:
in the AI Agent pane with Whisper and Claude, and offline with a model on the computer. The
plan, the trials behind it and the approved design are the owner's (roadmap "Rencana kerja
Notulen"; design "Dialog Notulen Offline Warkah").

- **Tidying by rule** (`warkah-transcribe::clean`): the user's glossary of mishearings (one
  list for every window, in `UiState::speech`), Indonesian figures in words written as digits
  where the words can mean one figure only, the instructions a speech model leaks removed, and
  the places of figures for the interface to mark.
- **AI Agent pane › Transcribe Audio** (`agent/speech.rs`): a recording is written out with
  Whisper on the computer (heavy by default; medium and light to choose), in Indonesian by
  default; the model is fetched only after a yes. The transcript goes into the document as it
  is or under the headings of minutes, and out as .docx or PDF. Attaching a recording in the
  pane puts it there, since Claude Code reads no sound.
- **AI Agent › Notulen Offline** (`crates/minutes`, `agent/offline.rs`,
  `dialogs/minutes_dialog.rs`): the ribbon's button looks for the engine. Without it a dialog
  says what installing takes (sizes, free space, memory), installs on a yes, shows how far it
  is, and goes on to the pages. The engine is Ollama's own standalone release file, fetched to
  Warkah's data folder (`offline/` beside `models/`) and checked against the SHA-256 its
  release publishes; the model is SEA-LION v4.5 E2B, fetched by the engine and accepted only
  when its fingerprint is the one tried (`pins.rs`). Nothing is updated on its own: a later
  Warkah brings later pins and the user presses Update. The engine is started on a free port
  of 127.0.0.1 when there is work and ended when the last work ends.
  The recording goes to the model half a minute at a time, cut where it is quiet; pieces with
  next to no sound are not sent (a model asked about silence makes words up). Notes are
  drafted for a stretch of transcript at a time under fixed headings and put together by code
  (`notes.rs`): in the trial of 29 December the model, asked to merge its own summaries,
  dropped what mattered.
- **Each window's own.** The recording, transcript and work are the window's (`Agent::speech`,
  `Agent::offline`); a result lands in the window that asked. Heavy work takes turns across
  the windows (`speech::turns`), installing is one for the computer (`offline::Shared`), and a
  window that closes while it works asks first and gives up its own work only
  (`Dialog::StopWork`); Warkah does not quit over work under way.

The owner's decision of 29 December on the engine's file: it is fetched as Ollama publishes
it, which includes NVIDIA's libraries for computers that have such a card; they are not in
this repository or in Warkah's installer, and computers without the card use the processor.
Ollama is MIT, SEA-LION v4.5 MIT, its base Gemma 4 E2B Apache-2.0.

Not done here, and said in the interface: recording from the microphone (the Recording page
says so and points to Upload Audio), and drafting minutes through Claude in the pane beyond
handing the transcript over. The Indonesian wording of the new interface text is not in
`warkah-support` yet.

Tests: `clean` (8, transcribe), `speech::tests` (5), `offline::tests` (3, with a stand-in
engine: install, write out, tidy, draft, insert, export, stop, remove),
`three_windows_write_out_recordings_of_their_own` (windows), and `warkah-minutes` (5: WAV and
where to cut, pins, stretches, the question, reading and joining notes). The real engine was
not run here: no Windows machine, and the download is 1.8 GB and 4.8 GB. The Windows-only
code of `warkah-minutes` was type-checked for `x86_64-pc-windows-msvc`. The dialog was looked
at with `ui_shot` and a stand-in engine (`{"demoMinutes": …}`).

## 147. Notulen: recording from the microphone; summary and minutes with Claude (29 December 2026)

What section 146 left open, after the owner merged it and asked to go on.

- **Recording** (`warkah-minutes::mic`, `agent/record.rs`): the system's default microphone is
  recorded into a 16 kHz, one-channel WAV in Documents › Warkah › Rekaman, written as the sound
  comes and made whole when the recording ends. It is started, paused and finished on Notulen
  Offline's Recording page (the finished file goes straight into Upload Audio) and from the
  pane's Transcribe Audio (it goes there). One recording at a time on the computer; a window
  closing over one asks first, and what was recorded is kept. The microphone library is `cpal`
  (Apache-2.0), a dependency on Windows only: on Linux it needs ALSA's headers, which the
  builds do not have, so there the page says recording is not available yet. macOS is the same
  until someone builds it there.
- **With Claude** (`speech::ask`): under the pane's transcript, Summary with Claude and Minutes
  with Claude attach the transcript as a text file and send a request in the recording's
  language, naming the kind of event and who chaired. The agent writes the draft into the
  document, asking first as for any change. The buttons say that this sends the transcript to
  Claude and that Notulen Offline does not.

Tests: `sound_from_a_microphone_becomes_a_16_khz_file` (minutes),
`a_meeting_is_recorded_and_handed_on` and `names_and_the_clock` (record, with a stand-in
microphone), `the_request_to_claude_says_what_was_recorded` (speech). The real microphone was
not tried: the capture code is Windows-only and was type-checked for `x86_64-pc-windows-msvc`,
not run.

## 148. Notulen Offline: what the owner found on Windows (29 December 2026)

The owner tried the ARM64 build: installing (with the connection cut and brought back),
transcribing and drafting worked with the real engine. Four things did not.

- **Continue stayed on installing, and a finished recording stayed on Recording.** A dialog
  being drawn is not in `app.dialog`, so the commands that changed it there changed nothing.
  The dialog now changes its own page and stage where it is drawn (`minutes_dialog.rs`).
- **The note over the buttons.** "The dialog may be closed…" was in the buttons' row and ran
  under Create Summary and Create Minutes; it is a line of its own above the transcript.
- **Drafting showed nothing.** The dialog closed at once. It now stays, with a spinner, which
  part is being drafted and how long it has been at it, and makes way when the draft lands in
  the document; the status line says the part too, for whoever closed the dialog.
- **A recording that could not be found.** The page did not move on (above), and the file was
  in `Documents`, which OneDrive synchronised on the owner's computer: it did not show at
  once, and a recording of a meeting went to the cloud unasked. As the owner agreed,
  recordings are kept in Warkah › Rekaman in the user's own folder, outside Documents; the
  Recording page shows the folder's address, takes another (typed or pasted: the host has no
  folder dialog; it is made and tried at once, and kept in `UiState::speech`), opens it in
  the file manager, and lists the recordings in it, the newest first, each with Use to take
  it to Upload Audio. A microphone that gave no sound is said, and no empty file is kept.

Test: `the_dialogs_buttons_move_it_on` presses Install, Continue, Recording, Record and
Finish as a user does (it fails with the first fix taken out); the recorder's test covers the
silent microphone, the list and Use, and `the_folder_is_the_users_to_choose` the folder. Not
seen on Windows here: the real microphone, and Open Folder (it starts `explorer.exe` with the
folder as its one argument).

## 149. A double-click on an empty part of the cover types there (29 December 2026)

The owner double-clicked an empty part of the cover page and what he typed showed in the
page's top left corner, wherever he had clicked. A cover from the installed templates is one
paragraph with the cover's text boxes anchored to it; that paragraph sits in the corner (the
cover's section has the template's margins, often none), and every click outside a box is a
click on it.

- A double-click on an empty part of the cover page, in Print Layout, puts a text box where it
  was clicked, with no fill and no outline as the cover's own boxes, and the caret in it
  (`canvas/input.rs`, `type_on_the_cover`). On or beside the cover's own text a double-click
  selects the word as before; pages after the cover are as before.
- `insert.textBox` takes `x`, `y` and `page` (floating at that page point, as `insert.shape`
  does) and `plain` (nothing drawn around the text).

A single click there still puts the caret in the cover's paragraph: there is nowhere else
for it to go without making something. Tests:
`double_click_on_an_empty_part_of_the_cover_types_there` (canvas, with real pointer events)
and `a_text_box_is_put_at_a_point_of_the_cover` (engine).

## 150. Version 3.0.0 (29 December 2026)

The version is 3.0.0 (`cargo xtask version set 3.0.0`), as the owner set for the release that
brings Notulen (sections 146 to 148), beside Canvas, Formula and the AI Agent. Nothing else
changes in this step. The release itself is built and drafted in andriyanto/warkah-release.

## 151. Interface colours are the theme's tokens (30 December 2026)

Stage 1 of the themes roadmap (`docs/theme-roadmap.md`): before a fourth theme and themes of a
person's own, a theme has to reach all of the interface.

- The Font and Modify Style dialogs took their colours from numbers written in the dialog
  (`font_dialog::Look`), with a second set for the dark theme. They are tokens now, eleven new
  ones in `theme::Tokens` (`nav_selected`, `nav_dim`, `label`, `text_faint`, `heading`,
  `field_border`, `tile_border`, `preview_bg`, `rule_light`, `placeholder`, `menu_hover`), and
  `Look::of` reads tokens only. The colours are the same, light and dark
  (`the_dialogs_colours_are_as_they_were`).
- `interface_colours_are_tokens` counts the colours written out in every other file of the
  interface and fails when one is added. The 49 that remain are not a theme's: samples of the
  white page, shadows and veils, the icons' artwork, and the always-dark screens.

## 152. Muted Teal, a fourth interface theme (30 December 2026)

Stage 2 of the themes roadmap (`docs/theme-roadmap.md`), after the owner's design.

- `theme::Appearance::Teal` (`teal` in `ui.json` and in `ui.theme` / `view.interfaceTheme`;
  "Muted Teal" in View › Interface Theme and Options › General, after System, Light and Dark).
  It is a light theme: the system's dark appearance does not change it.
- `Tokens::teal()`: the Light palette with a muted teal accent (`#457679`), its darker ink,
  and the window's greys tinted toward it (title bar, ribbon, canvas, panels, borders, hover),
  a teal selection and window header. The page stays white; reviewers' colours, the Find
  highlight and the status colours are Light's. A box's outline is a little darker than
  Light's, to keep 3:1 on the tinted title bar.
- A light theme's palette is no longer fixed: `theme::apply` keeps the light palette in use
  and `Tokens::get` reads it, so every part of the interface changes on the next frame, in
  every window. This is what custom themes will use.
- What is drawn on a window header had its colours written in `Tokens::on_header` for the
  sage header; they are the palette's now (`Tokens::header_ink`), with Light's as they were.
- The theme tests that held of Light and Dark (contrast of text, headers, outlines, the File
  side bar…) hold of all built-in palettes (`Tokens::builtin`).

Tests: `muted_teal_is_a_light_theme_of_its_own`,
`muted_teal_is_picked_from_the_interface_theme_menu`.

Not changed: the icons' own artwork keeps its colours (the green tick of Editor, for one).

## 153. Themes of the user's own, and the theme file (30 December 2026)

Stage 3 of the themes roadmap (`docs/theme-roadmap.md`).

- **The theme file** (`crates/ui-egui/src/theme_file.rs`): `*.warkah-theme`, a small JSON text
  with a format version (`"warkahTheme": 1`), a name, a base (`light` or `dark`) and the
  colours it changes, by name, as `#RRGGBB` or `#RRGGBBAA`. A colour it doesn't name is the
  base's; a name this build doesn't know is skipped. The 63 colours a theme can set are
  `theme::COLOR_FIELDS`; the reviewers' colours and the Find highlight are not among them.
- **Read as hostile input**: at most 64 KB, a wrong shape, version, name or colour is an error
  that says which, and a theme's name is never used as a path (the file name is made from
  its letters and digits).
- **The themes folder**: `Themes` in the settings folder (`Services::themes_dir`), one file a
  theme. An import never replaces a theme: a name that is taken gets a number. At most 200
  files are read; one that doesn't read is skipped and logged.
- **In use**: `theme::Appearance::Custom` (`custom` in `ui.json`) with the theme's name beside
  it (`customTheme`). `theme::apply_custom` puts the palette in the place of the light or the
  dark one, as it is based, and pins the interface to that side. A setting that names a theme
  no longer there leaves the system's appearance.
- **Commands**: `ui.themes` (the built-in and the user's themes), `ui.theme` with
  `{"value": "custom", "name"}`, `ui.themeImport {"file"?, "use"?}`, `ui.themeExport
  {"name"?, "file"?}` and `ui.themeDelete {"name"}`; without a file, import and export ask
  with the file dialog. They are interface commands: they reach a running app (the control
  channel, MCP connected to it), not the headless CLI.
- **Menus**: View › Interface Theme lists the user's themes by name after the built-in ones,
  then Import Theme…; Options › General lists them in the Interface theme box.

Tests: `theme_file::tests` (four), `a_custom_theme_is_imported_picked_exported_and_deleted`.

Not yet: making or changing a theme in the app (the Theme Editor, stage 4); until then a
theme is written by hand or by exporting one and editing the file.

## 154. The Theme Editor (30 December 2026)

Stage 4 of the themes roadmap (`docs/theme-roadmap.md`): a theme of the user's own is made and
changed in the app.

- **The draft** (`crates/ui-egui/src/theme_edit.rs`): a theme being made holds only the
  colours picked by hand. Every other colour is worked out: a follower of the accent from the
  accent (`followers`: the accent's hue at the lightness and strength the built-in theme of
  that base has each of them at; 17 colours on a light base, 7 on a dark one), the rest from
  the base. So one picked accent gives a whole theme, and a colour picked by hand stays when
  the accent changes. `GROUPS` puts the 63 colours of a theme in the editor's six groups, each
  once (a test holds it to `theme::COLOR_FIELDS`).
- **The dialog** (`dialogs/theme_editor.rs`, `ui.dialog` with `themeEditor`), laid out as the
  Font dialog and as its approved design: the side menu of groups, the group's colours (a
  swatch with the colour menu and More Colors…, the value to type as `#RRGGBB` or
  `#RRGGBBAA`, where it is seen, and Auto, "From Light" or Reset), the theme's name and base,
  five starting colours, and a small window drawn in the draft's colours. The bar has My
  themes (edit one, a new one, delete), Import…, Export… (the draft as it is, kept or not),
  Reset, Save and Cancel.
- **Opened** from View › Interface Theme › Customize Theme… and File › Options › General ›
  Customize…: on the user's theme when one is in use, else on a new theme that starts as the
  built-in one shown.
- **Save** runs the new `ui.themeSave`: the theme is kept as a theme file and switched to. A
  name another theme has is refused unless `replaces` names it, so a theme is never replaced
  by accident; a theme saved under a new name is renamed (its old file goes). Until Save
  nothing outside the dialog changes; Cancel keeps nothing.
- **Keys**: Enter doesn't save (it enters a value typed in a box), and Escape that closes a
  colour menu doesn't also cancel the dialog.

Tests: `theme_edit::tests` (three), `the_theme_editor_makes_and_changes_a_theme`.

Not yet (stage 5): the open windows don't take the draft's colours while it is edited (the
dialog's own preview does), and there is no readability check.

## 155. The Theme Editor: live in every window, and the readability check (30 December 2026)

Stage 5 of the themes roadmap (`docs/theme-roadmap.md`).

- **Live**: while the Theme Editor is open, every window is drawn in the draft's colours
  (`WordApp::preview_theme`, `theme_preview`): the app applies the draft in place of the theme
  in use. Nothing is kept by it: the setting and the theme files change only on Save. The
  draft is dropped when no window has the editor open, however it closed (Cancel, the close
  box, another dialog in its place, `ui.closeDialog`), and the theme in use is back.
- **A way out that can be read**: a draft can be unreadable, and the dialog is drawn in it
  too. So the dialog's bar (My themes, Import…, Export…, Reset, Save, Cancel) and the
  readability check are drawn in the base theme's colours (`Look::from_tokens`), never the
  draft's.
- **Readability check** (`theme_edit::checks`, `contrast`, `Draft::readability`): 21 pairs of
  a theme's colours (text on the ribbon, on a box, on the accent; white on the side menu;
  icons and outlines…) with their WCAG 2 contrast, 4.5 for text and 3 for icons and outlines.
  A colour that lets what is under it show is judged as it looks there. The page shows every
  pair that is too faint, whatever its group, then its own group's pairs. Such a theme can
  still be saved (roadmap, decision 2).
- **Fix** (`Draft::fix`): picks, for what is drawn, the nearest lighter or darker colour of
  its hue that passes; where the text is always white (the side menus), the colour under it.
- Every built-in theme passes the check (a test), so a warning is about what the user changed.
  One pair is held to 3 instead of 4.5 for that: the side menu's second line, which the
  built-in Light theme has at 4.2. Light is not changed here.

Tests: `the_built_in_themes_are_readable`, `a_faint_pair_is_found_and_fixed`,
`the_theme_editors_draft_is_every_windows_until_it_closes`, and
`the_theme_editor_makes_and_changes_a_theme` (the draft live, Fix, Cancel and closing).

## 156. The theme file's page (30 December 2026)

Stage 6 of the themes roadmap, its documentation part: `docs/theme-file.md` describes the
`.warkah-theme` format for someone who writes or shares a theme: the file's four keys, how a
colour is written, what a missing or unknown colour means, where themes are kept on each
system, import, export and delete, and a table of all 63 colours by group, with the name in the
file, the Theme Editor's label, where the colour is seen, and whether it follows the Accent in
the editor.

The page can't drift from the code: `the_theme_file_page_matches_the_format` reads its example
as a theme file and checks every row of its tables against `theme_edit::GROUPS` and
`followers`.

Still open in stage 6: the themes' wording is English only. Warkah offers 28 interface
languages, and Indonesian is not one of them, though a catalogue for it exists in
warkah-support; which languages the wording is translated into, and whether Indonesian is
offered, is the owner's choice.

## 157. Indonesian is an interface language (30 December 2026)

Warkah offered 28 interface languages, and Indonesian was not one of them, though a catalogue
for it had come with the copy. It is the 29th.

- `i18n::LANGUAGES` has an `id` row. A system set to Indonesian (`id`, `id-ID`,
  `id_ID.UTF-8`) gets the Indonesian interface while the language setting follows the
  system; File › Options › Language lists it as Bahasa Indonesia. New documents keep Warkah's
  default language (no `editing_lang`): the Indonesian Language pack is installed apart.
- The catalogue (`locales/id/warkah.tsv` in warkah-support) gets 975 rows: the interface
  themes and the Theme Editor (171), and the wording Warkah added since the copy that had no
  Indonesian (804). `warkah-support.rev` pins the commit that has them. The
  missing-translation report (`cargo xtask i18n-report`) went from 365 strings to 21 for
  Indonesian, and those 21 are Indonesian already (the support page) or the same in both
  languages. The rows are AI-translated and not yet reviewed line by line by a native
  speaker; the catalogue's 68 older rows that read as their English are left as they were.
- Menus named inside a sentence are worded as the Indonesian interface shows them
  ("Sisipkan › Kanvas").
- The Theme Editor's column that says where a colour comes from (Auto, From Light, Reset) was
  60 points wide, which cut "Otomatis" and "Atur ulang". It is now as wide as the longest of
  its three wordings needs, between 60 and 96 points; in English it is as it was.

Tests: `indonesian_locales_and_saved_preference_work_without_changing_the_document`,
`bundled_interface_fonts_cover_the_indonesian_catalogue`, `the_theme_editor_is_in_indonesian`.

Not done: the other 27 languages have none of the themes' wording, or of the rest Warkah added,
and show it in English.

## 158. Version 3.0.1 (30 December 2026)

The version is 3.0.1 (`cargo xtask version set 3.0.1`), as the owner set for the release that
brings the interface themes (sections 151 to 156: Muted Teal, themes of the user's own, the
theme file and the Theme Editor) and Indonesian as an interface language (section 157), with
the zbus update of RUSTSEC-2026-0724. Nothing else changes in this step. The release itself is
built and drafted in andriyanto/warkah-release.

## 159. The system's caption follows the theme in use (30 December 2026)

On Windows 11 the caption the system draws above a window was coloured for "light" or "dark"
only, and always with the built-in Light theme's header (`apps/warkah/src/caption.rs`): under
Muted Teal, a theme of the user's own or the Theme Editor's draft it stayed sage green, and it
was recoloured only when the interface went from light to dark or back. The owner saw it with a
theme of his own.

- The colours are the palette's in use: `Tokens::caption_colors` gives the header and the
  text drawn on it. The built-in dark theme still leaves the system's own caption; a dark
  theme whose header was changed gets its header.
- The caption is recoloured whenever those colours change, so it follows the Theme Editor
  while a theme is edited, and goes back on Cancel.
- Every window is recoloured, not only the first. A second document window kept the caption
  it was made with (section 42), because eframe hands out only the first window. The vendored
  eframe's `ViewportHooks` has a new call, `window_frame`, made once a frame for each
  immediate viewport with its native window; `caption.rs` keeps what each window was last
  given and colours those that differ.

Tested here: `the_system_caption_is_the_themes_header` (the colours). The Windows code is not
built on the Linux machine the work was done on: its logic was type-checked and linted there in
a copy without the two winit calls, and the Windows build and tests are CI's. Not seen on
Windows by the author; the glow renderer's call of the new hook is in no build of Warkah.

## 160. A problem sheet opens from the Start screen (30 December 2026)

The owner's report: in the first window a problem sheet picked in File › New showed nothing,
not even a page; with a .docx open first and the sheet picked in a second window, it showed.

Warkah starts on the Start screen with no document open (#1129), and only the commands listed
in `works_without_document` run then. `file.new` and `file.newFromTemplate` are listed;
`file.newSheet`, added with the sheets (section 119), was not. So it was refused ("No document
is open"), the tile closed File anyway, and the window was left empty. With a document already
open the command ran, which is the second case of the report. The tests of section 119 start in
the editor, where a document is open, so they did not see it.

- `file.newSheet` and `file.listSheets` are listed.
- A sheet that doesn't open leaves File open, with the reason in the status bar.

Test: `a_problem_sheet_opens_from_the_start_screen`, which fails without the first change.

## 161. Icons on the rows of the Home tab's drop-downs (30 December 2026)

The owner's design, approved before this was written: a 16-point icon before each row of
Paste, Text Effects (and its Shadow submenu), Borders, Paragraph Tools, Find and Select. The
commands, their order and their shortcuts are as they were.

- **The icons** (`crates/ui-egui/src/icons/menu_rows.rs`, names `mi.…`): 53, original, drawn
  in code like the rest of the set, from the design's 16-unit grid. Line work is the theme's
  icon colour and the mark that tells a row from its neighbours the accent, so they follow
  every theme. A border row shows the lines it draws solid and the others dotted; a shadow row
  shows the letter with its shadow towards the side it names; the three "in the Whole Document"
  rows show a page.
- **The rows**: `mi_icon` for a command; a submenu's row takes the icon as an `egui::Atom`
  (`icon_atom`, `submenu_icon`), sized so both kinds of row start their label at the same
  place. `wordart_menus::effects_menu` is shared, so the Shape Format tab's Text Effects gets
  the Shadow, Glow and Reflection icons too.
- **A menu's width**: `icon_menu_item` asked for all the room there was even while egui
  measured the menu, so a menu of icon rows came out as wide as a menu may be (about 590
  points for Paste). It now asks only for what the row needs during the sizing pass. The
  Insert tab's Shapes and Canvas menus, which already used it, get the same.

Tests: `every_menu_row_icon_is_drawn_and_its_own` (each name is drawn, and no two are the same
picture: it found the centre shadow and Glow drawn alike), and
`the_home_drop_downs_have_an_icon_on_every_row`, which opens each menu on the whole window.
The open menus were looked at in pictures from that test.

Not in this change: the Bullets library of the same design, which is its own change; the
Glow and Reflection submenus' rows and the Table tab's Borders menu have no icons.

## 162. Icons on the rows of the Insert tab's drop-downs, and the Shapes gallery's headings (30 December 2026)

The owner's design, approved before this was written, continuing §161 on the Insert tab.

- **The icons** (`crates/ui-egui/src/icons/menu_rows/insert.rs`, 26 more `mi.…` names): Table's
  four rows and the three of its Quick Tables submenu, Header's and Footer's five each, Page
  Number's five and Drop Cap's four. A header or footer row is a small page whose tinted band
  says where it is and whose band's content says which one the row makes; a page number row
  shows `#` where the number goes; a drop cap row shows the letter where the choice puts it.
  The Header & Footer tab shows the same group, so it has them too.
- **The row in force** (`icon_menu_item_on`, `mi_icon_check`): Draw Table while it is on, and
  the paragraph's drop cap position, are marked by a tile behind the row's icon instead of a
  check mark before the label. A check mark needs a column of its own, which set "Draw Table"
  further in than the rows around it. The row still reports itself as toggled to assistive
  technology.
- **The Shapes gallery's headings** (`gallery_heading`): each group's name in the semibold face
  and the text colour (it was small and dim), with a rule from the name to the gallery's right
  edge. The heading is half a point larger than before, so the gallery is about five points
  taller over its seven groups. A menu's rows are as wide as the menu, a label's too, so the
  rule starts where the text ends, measured, not at the label's right edge.

The gallery's width needed nothing: §161's change to a menu's sizing pass already made the
Shapes menu as wide as its eight tiles (the owner's picture of a wide menu was of a build before
it). The test below now holds it there.

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_insert_drop_downs_have_an_icon_on_every_row` opens the six menus on the whole window:
their rows and headings, the Shapes menu's width, None as the drop cap row in force, then
Dropped after a click on it. The open menus were looked at in pictures from that test.

Not in this change: the symbol galleries of the Canvas tabs keep their small headings.

## 163. The Canvas tab: Civil Engineering's own icon, and the symbol galleries' headings (30 December 2026)

- **The icon.** Civil Engineering's Symbols button asked for the icon `support` and showed a
  heart: `icons::paint` has two arms of that name, Help's Dukungan (a heart) and, further down,
  the pin support under a beam, and the first arm of a name is the one that draws. The pin
  support is now `pinSupport`. The compiler says nothing of the second arm, so
  `the_civil_symbols_icon_is_not_the_support_heart` holds the two apart.
- **The headings.** The groups of the two symbol galleries (Supports, Members, …; Sources,
  Passive Components, …) are under §162's `gallery_heading`, as the Shapes gallery's are. Their
  rule runs to the menu's right edge.

Test: `the_canvas_tabs_symbol_galleries_open_under_their_own_buttons` opens both galleries on
the whole window and finds each group's heading and first symbol; the two were looked at in
pictures from it.

## 164. Icons on the rows of the Layout tab's drop-downs (30 December 2026)

The owner asked for icons on every ribbon drop-down whose rows can carry one; this is the
Layout tab's part, in the manner of §161 and §162.

- **The icons** (`crates/ui-egui/src/icons/menu_rows/layout.rs`, 34 more `mi.…` names): Text
  Direction's three rows, Margins' seven, Orientation's two, Columns' six, Breaks' seven, Line
  Numbers' five and Hyphenation's four. A margins row is a page with the text's area in the
  accent, as far in as the preset puts it; a columns row is the text's lines in its columns;
  a break row shows the text before and after it.
- **The setting in force** is marked on its icon (`mi_icon_check`), where a check mark was:
  Text Direction, Margins, Orientation and Columns. Hyphenation's Automatic and None had the
  check mark typed into their labels (`✓ Automatic`); they are now rows like the others, and
  report themselves as toggled. Line Numbers marks nothing, as before.

Size's rows are paper names and sizes and keep no icon.

An icon with a letter or a figure in it asked for the semibold family outright, which panics in
a context that has no fonts installed (a menu's rows drawn alone, as
`page_setup_menus_mark_the_current_setting` draws them). `theme::semibold_or_regular` gives the
regular face there; the icons' pen and §162's gallery heading use it.

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_layout_drop_downs_have_an_icon_on_every_row` opens the seven menus on the whole window:
their rows, the setting in force, and Automatic after a click on it. The open menus were looked
at in pictures from that test.

## 165. Notulen Offline lets the engine go before it says the work is done (31 December 2026)

`a_recording_becomes_minutes_on_this_computer` failed now and then on a busy machine (once in a
local run, and in CI on a pull request that touched nothing near it): "the engine is let go
when the work is done" found one session still open. The worker told the window `Heard` (and
`Notes`) while it still held the engine's session, and let it go a moment later, as the
function returned; the test, and anything the user started at once, could see the engine in
use. `hear` and `draft` now drop the session first and tell after.

The test's stand-in session takes 40 ms to let go, as a real engine takes a moment to stop, so
the old order fails every time, not one time in many.

## 166. The Printing workflow's failures on Windows and macOS (31 December 2026)

Printing has failed on every run for some days; it is not a required check, so nothing stopped
on it. Its Linux job passes. The other two fail on three things, none of them about printing:

- **Windows, two tests that read the source as text.** The runner's checkout ends lines with
  CR LF. `interface_colours_are_tokens` cuts each file at `#[cfg(test)]\nmod tests {` to leave
  the tests' own colours out; with CR LF it found no such line and counted them (`icons.rs`
  18 for 17, and `ink.rs`, `theme_edit.rs`, `theme_file.rs` that have none outside tests).
  `the_theme_file_page_matches_the_format` looks for `### title\n\nhint.` in
  `docs/theme-file.md` and did not find it. Both now read the text with CR LF made LF.
- **macOS, Clippy.** `timed_frame` in the KeyTips tests is used by one test, which is not built
  on macOS; there it was dead code, an error under `-D warnings`. It carries the same `cfg`.

Not run here: neither Windows nor macOS. The Windows job runs on the pull request; the macOS
job only on `main`, where Clippy stopped at this first error, so it may have more to say once
this one is gone.

## 167. Icons on more of the Home tab's drop-down rows (31 December 2026)

The Home tab's part of the owner's request for icons on every drop-down whose rows can carry
one, after §161 (`crates/ui-egui/src/icons/menu_rows/home_more.rs`, 16 more `mi.…` names):

- **Change Case**: the row's own effect on a pair of letters.
- **Line and Paragraph Spacing**: each value's three lines as far apart as the value makes
  them, least to most, so the six rows differ and every label of the menu starts at one place;
  room made above a paragraph; the room below one taken away; the options' sliders.
- **Automatic** above Font Color's swatches (a swatch in the icon colour) and **No Color**
  above Shading's (an empty swatch, struck through).

Left as they are: Numbering's and Multilevel List's rows, whose labels are the formats
themselves; Underline's, which are drawn samples of each line; Bullets, which is its own change.

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`change_case_and_line_spacing_have_an_icon_on_every_row` opens the two menus on the whole
window and changes the case through one. The open menus were looked at in pictures from it; the
two colour rows were not opened.

## 168. Tests of heavy work wait for the shared queue (31 December 2026)

`three_windows_write_out_recordings_of_their_own` failed once on the Windows runner ("the
windows did not get there in time") and passed on the next run of the same code. Heavy work
(a transcription, Notulen Offline) takes turns in one queue for the whole computer, which in
the tests is the whole process: a test that asks for a turn while another test's work holds it
waits behind that work, and three tests gave up after three to five seconds. Their waits are
now a minute at most; each still ends as soon as what it waits for has happened, so nothing is
slower when the queue is free.

## 169. Icons on the rows of the References, Mailings and Review tabs' drop-downs (31 December 2026)

More of the owner's request for icons on every drop-down whose rows can carry one
(`crates/ui-egui/src/icons/menu_rows/refs_mail_review.rs`, 32 more `mi.…` names):

- **References**: Table of Contents' four rows (entries at their levels, each with its page
  number) and Add Text's four (the paragraph's line at the level it is given).
- **Mailings**: Start Mail Merge's six kinds, Select Recipients' two, Rules' four and Finish &
  Merge's two. The kind of merge in force is marked on its icon, where a check mark was.
- **Review**: Display for Review's two, now marking the one in force (they marked nothing),
  and Accept's and Reject's four each: a check mark or a cross, once, with an arrow on to the
  next, twice for all, and with a stop for the rows that end tracking.

Left as they are: Insert Citation's rows (the document's sources), Citation Style's and
Language's (names).

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_references_mailings_and_review_drop_downs_have_an_icon_on_every_row` opens eight of the
nine menus on the whole window (Finish & Merge opens only with recipients), finds their rows
and the setting in force, and turns the markup off through its row. The open menus were looked
at in pictures from that test.

## 170. Icons on the rows of the Design and Draw tabs' drop-downs (31 December 2026)

More of the owner's request for icons on every drop-down whose rows can carry one
(`crates/ui-egui/src/icons/menu_rows/design_draw.rs`, 19 more `mi.…` names):

- **Design**: Paragraph Spacing's seven sets, each as two paragraphs as far apart, and their
  lines as far apart, as the set makes them; Watermark's ready-made words (one icon for the
  six, which differ only in the word), Custom Watermark… and Remove Watermark; No Color above
  Page Color's swatches (§167's).
- **Draw**: Add Pen's three kinds, and Thickness's values as a stroke of that thickness, the
  pen's own marked on its icon where a check mark was.

Left as they are: Themes', Theme Colors' and Theme Fonts' rows, which are names.

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_design_and_draw_drop_downs_have_an_icon_on_every_row` opens the five menus on the whole
window, finds their rows and the one thickness in force, and sets a watermark through its row.
The open menus were looked at in pictures from that test.

## 171. Icons on the rows of the Arrange group's drop-downs (31 December 2026)

More of the owner's request for icons on every drop-down whose rows can carry one: the Arrange
group, which the Picture Format, Shape Format and other object tabs share, and whose Wrap Text
rows the canvas's context menu shows too
(`crates/ui-egui/src/icons/menu_rows/arrange.rs`, 30 more `mi.…` names):

- **Wrap Text**: the seven styles as an object among lines of text (in the line, the text
  around its box, along its outline, into it, above and below only, over it, under it), Move
  with Text and Fix Position on Page, and Wrap Text Sides with its four rows. The style and
  side in force are marked on their icons, where a check mark was.
- **Rotate**: a quarter turn either way, and the two flips across a dotted line.
- **Group**: two objects in one frame, and apart.
- **Align**: the line the objects are brought to, in the accent, with two objects on it; the
  two submenus (to the page, to the margin) and their rows; the two ways to distribute; Select
  Objects (§161's).

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_arrange_drop_downs_have_an_icon_on_every_row` opens Wrap Text, Rotate and Align on the
whole window with a picture selected, finds their rows and the wrapping in force, and wraps the
picture square through its row. The three were looked at in pictures from that test; Group
(off with one object selected) and the submenus were not opened.

## 172. Design › Watermark is a gallery of previews (31 December 2026)

The owner's design, approved before this was written. The six ready-made watermarks were six
rows of words (§170 gave them one icon between them); they are now a gallery, three to a row,
as the Shapes menu has one (`watermark_gallery` in `crates/ui-egui/src/ribbon/design.rs`):

- **A tile** is a small page with the word across it as the document gets it: the ready-made
  watermark's colour, from the lower left to the upper right, behind the text's lines, as large
  as the word's length lets it be. The page is white in every theme, as the document's is. The
  word's name is below the page, for the long ones whose letters come out small.
- **The document's own watermark** is marked, as a ribbon button in force is. A watermark of
  the user's making (other words, or not across the page) marks none.
- **Custom Watermark… and Remove Watermark** are rows below the gallery, as before. §170's
  icon for the six rows (`mi.watermark.text`) has no row left and is gone.

A tile reports itself as a button, toggled or not, with the word as its name, so it is found
and read as its row was.

Test: `the_watermark_menu_is_a_gallery_of_previews`: the tiles are pages, three to a row, with
the two rows below; none is marked without a watermark, the one clicked is set and then
marked, and words of the user's own mark none. The menu was looked at in pictures from it,
without a watermark and with one.

## 173. Icons on the rows of the Table, Chart and Shape Format tabs' drop-downs (31 December 2026)

More of the owner's request for icons on every drop-down whose rows can carry one
(`crates/ui-egui/src/icons/menu_rows/objects.rs`, 30 more `mi.…` names):

- **Table Layout**: Select's and Delete's four rows each (the cell, column, row or table the
  row is about, outlined or struck out on a small table) and AutoFit's three.
- **Table Design**: Borders' six rows take the Home tab's border icons, and No Color above
  Shading's swatches §167's.
- **Chart Design**: Chart Title's two rows, Legend's five (the plot, and the legend's keys on
  the side the row names) and Data Labels' two. The setting in force is marked on its icon,
  where a check mark was.
- **Shape Format**: Text Direction's four rows (three are Layout's, and Stacked) and Align
  Text's three, the one in force marked on its icon; Drawing Canvas's Fit, Expand and Scale
  Drawing; No Color above Shape Fill's and Shape Outline's swatches, and their Gradient and
  Weight submenus; Shape Effects' Shadow, Glow and Soft Edges, and the Shadow submenu's rows
  (the Home tab's shadow icons).

Left as they are: the rows that are values (a weight, a glow's or soft edge's size, a scale)
with the "No …" row above them, so that a menu's labels start at one place; the Table Styles
menu's two rows, one of which is a plain button; and the Picture Format tab, which is its own
change.

Tests: `every_menu_row_icon_is_drawn_and_its_own` draws the new names too, and
`the_table_chart_and_shape_drop_downs_have_an_icon_on_every_row` opens ten menus on the whole
window, with a table, a chart and a shape selected in turn, and finds their rows and the
setting in force. The ten were looked at in pictures from that test; the submenus and the
Drawing Canvas menu were not opened.

## 174. Picture Format's menus are galleries of previews (31 December 2026)

The owner asked for the Picture Format tab's drop-downs as galleries, as Watermark's is (§172).
Corrections, Color, Transparency, Styles and Border were rows of words; each choice is now a
tile (`crates/ui-egui/src/ribbon/picture_gallery.rs`): a small white page with a sample picture
on it as the choice makes it, and the choice's name below.

- **The sample** is a picture of the owner's (a robot writing on a bench in a park, which he
  had Gemini make and gave under CC0-1.0), cut to the robot and its bench and built in at 168 ×
  136 pixels, twice a tile's size (`crates/ui-egui/assets/picture-sample.jpg`, with its row in
  `ATTRIBUTION.md`). It is the same in every tile, so the tiles differ only by what the choice
  changes. It is not the selected picture: that one's pixels are not at hand in the menu, and a
  correction is worked into them when it is made, so a tile could not show "this picture,
  brighter" without doing the work for every tile. (The first sample was drawn in code, a sun
  over two mountains; the owner found it too like another product's picture icon.)
- **What a tile shows** is worked on the sample's own pixels, once for each choice and kept as a
  texture: brightness, contrast and saturation, grayscale, sepia and washout colour by colour;
  Soften as a blur and Sharpen as what a blur takes away, given back; transparency as the
  pixels' own, with lines of text behind the picture. The styles and borders are drawn on the
  page around it (a mat and a line, a heavy frame, round corners, an edge that fades into the
  page, a shadow, a border of three widths).
- **Rows**: three tiles to a row, four for Color and Transparency. Transparency keeps its box
  for an exact value below the tiles. Icon Color is a colour menu and stays one.
No tile is marked as in force: what was done to a picture is not kept apart from its pixels.

Test: `the_picture_menus_are_galleries_of_previews` opens the five menus on the whole window
with a picture selected: every choice is a tile, so many to a row, and one clicked changes the
picture. The five were looked at in pictures from it.

## 175. Photographs are kept at the size they are shown (31 December 2026)

The owner found a document with many photographs (camera and drone pictures) slow to scroll,
and unlike Word in that. Read in the code, the cause was how a picture is made ready to draw,
not the size of the file:

- a picture was decoded at its full size whatever size it has on the page: a 12-megapixel
  photograph is 48 MB decoded and is shown some 900 pixels wide;
- the cache of decoded pictures holds 128 MB, so two such photographs filled it, and when it was
  full it was emptied whole;
- so every page of such a document decoded its pictures again each time it was drawn, on the
  interface's thread.

Two changes, both in `crates/render/src/media.rs`, neither touching the document or what is
written to a file:

- **A picture is kept at about the size it is drawn** (`pixmap_at`, `step_for`). The frame's
  size in device pixels decides a step (1, 2, 4, 8 or 16 source pixels a side for one kept
  pixel), the largest that still leaves a kept pixel for every pixel shown; the decoded picture
  is averaged down by it (`shrink_by`) and that copy is cached. A larger need (a zoom, a print)
  decodes a finer copy, kept beside the coarser one, and a finer copy already there serves a
  coarser need. A picture drawn at its own size or larger is step 1: the same pixmap and the
  same pixels as before.
- **A full cache lets go of the entries used longest ago**, one at a time, instead of all of
  them (`MediaCache::insert`).

**What changes on the page, on purpose.** A picture shown at less than half its size was
sampled straight from the full pixmap; it is now averaged down first and sampled from that.
Its pixels are therefore not the same as before (rule 6): the averaged picture has less
shimmer in fine detail. Text, shapes, and pictures at step 1 are drawn as before; PDF export
takes the picture's own bytes and is not touched.

**Measured** with `photo_scroll_timing` (ignored; run by name): twelve 4000 × 3000 JPEGs, one a
page, each page drawn at scale 2, release build, this workspace's two cores.

| | Before | After |
| --- | --- | --- |
| First time down | 1.68 s (slowest page 157 ms) | 1.79 s (171 ms) |
| Back up | 1.73 s (168 ms) | 0.089 s (9.6 ms) |
| Down again | 1.86 s (189 ms) | 0.091 s (9.5 ms) |

The first time a photograph is shown it is still decoded whole, which is most of those 150 ms:
the JPEG decoder in use (`zune-jpeg`, through `image`) cannot decode at a reduced size, and the
decode still runs on the interface's thread. Both belong to the next stage (decoding off that
thread).

Tests (`crates/render/src/tests/photo_scroll.rs`): the step for a size, with sizes that are not
numbers; a photograph shown small is kept small, draws the same page twice, and gets a finer
copy when zoomed; a reduced copy lands where the whole picture does, cropped or not; a full
cache keeps what was used last; a step averages whole blocks. Not run: the desktop app, and no
real document of the owner's photographs.

## 176. Photographs are decoded off the interface's thread (1 January 2027)

After §175 a page of photographs is drawn in a few milliseconds once its photographs are kept,
but the first time one is shown it was still decoded where it is drawn: some 150 ms for twelve
megapixels, on the interface's thread, in the middle of a scroll. Now the pages on screen don't
wait for it.

- **In the renderer** (`crates/render/src/media.rs`): `RenderOptions::pictures` says what a
  raster does about a large picture (more than two megapixels) that is not kept yet.
  `PictureLoad::Now`, the default, decodes it there, as before: exports, prints, previews,
  thumbnails, screenshots and the command line always have their pictures. `PictureLoad::Later`
  hands it to decoding threads (`decode_later`: at most three, one fewer than the machine's
  cores; the picture asked for last is decoded first, being the one on screen; at most 64 wait),
  draws a coarser copy of it if one is kept (a zoom) or a pale box, and sets the flag it
  carries. `pictures_decoded()` is a count that moves when a picture is ready, and
  `pictures_waiting()` says whether any is still on its way. A decoder that panicked on a broken
  file leaves the picture remembered as one that does not decode, not waiting for ever.
- **In the window** (`crates/ui-egui/src/canvas.rs`): the whole-page rasters of the document
  view ask for `Later`. A page drawn with a picture missing is remembered
  (`awaiting_pictures`) and drawn again when the count has moved; while pictures are on their
  way the window looks again every 40 ms, since a decoding thread can't wake it. The tiled
  rasters of very tall Web and Draft pages still wait for their pictures.
- **Two documents, one picture name** (found by the tests): the cache was keyed by the media
  name alone, so two documents open at once, each with an `image1.jpg`, pushed each other's
  picture out every time one was drawn. The key now carries the source's allocation as well.

There is no decoding at a reduced size: the JPEG decoder in use cannot do it. A photograph is
still decoded whole once, but not where the page is drawn.

**Measured** (`photo_scroll_timing`, as in §175): twelve 4000 × 3000 JPEGs never shown before,
drawn without waiting, took 49 ms for the twelve pages (slowest page 6 ms, against 170 ms
waiting); the last photograph was there 1.6 s after the first page was asked for, on this
workspace's two cores, which leave one decoding thread.

Tests: in `crates/render/src/tests/photo_scroll.rs`, a page that does not wait shows a box,
then the picture, the same pixels as a page that waits, and a coarser copy while zoomed; small
pictures and rasters that wait are drawn at once; two documents' pictures of one name are kept
side by side. In `crates/ui-egui/src/canvas/tests.rs`,
`a_page_is_drawn_again_when_its_photograph_has_been_decoded`: nothing is clicked or typed, and
the page is drawn again once, not on every frame (it fails with the redraw taken out). Not
run: the desktop app, a machine with more cores, and the owner's own photographs.

## 177. A WebP picture is written as a JPEG or a PNG for other programs (1 January 2027)

Warkah keeps a pasted or inserted WebP picture as it is, and wrote it into a `.docx` as it is
(`word/media/image1.webp`, `image/webp`). Word reads WebP only in its newest versions; older
ones and other word processors show a broken picture. The owner chose to convert on the way
out only: the document, and Warkah's own `.json`, keep the WebP.

- **The rule** (`warkah_geom::picture::webp_for_export`): a picture with transparency, or one
  stored without loss (`VP8L`: a screenshot, a drawing), becomes a PNG, so nothing of it is
  lost; any other (a photograph) becomes a JPEG at quality 92 (`EXPORT_JPEG_QUALITY`), because
  as a PNG it would be several times the size; of an animation, the first frame. An alpha
  channel with nothing transparent in it is not transparency. A WebP that does not decode
  within the picture budget is left as it is.
- **`.docx`** (`Writer::assign_media`, `crates/docx/src/write.rs`): the converted bytes go
  into the package under the new extension, so the relationship, the content type and the part
  agree. Word 2003 XML is written from that package and now carries the picture too (it left a
  WebP out).
- **RTF** (`crates/formats/src/rtf/export.rs`): a WebP was already re-encoded, always as a PNG;
  it now follows the rule, so a photograph is a `\jpegblip`.
- **PDF**: nothing to change. A picture that is not a JPEG is decoded and its pixels embedded
  (`load_image`); a test now says so for WebP.

Not changed: ODT and HTML, which carry WebP and whose readers show it. A `.docx` saved and
opened again has the JPEG or PNG, not the WebP: converting back would lose more.

Tests: the rule in `crates/geom/src/picture.rs` (photograph, lossless, transparency, opaque
alpha, animation, not WebP, broken, past the budget); `a_webp_picture_is_written_as_a_jpeg_or_a_png`
for `.docx` (the parts, content types and relationships, the document untouched, read back) and
for RTF; `a_webp_picture_is_embedded_as_pixels` for PDF. The lossy and animated WebP in the
tests are a few dozen bytes each, made for them. Not run: the file in Word, in WPS or in any
other program.

## 178. A corrected picture keeps its original in the file (1 January 2027)

A correction (brightness, recolouring, a style, a border…) draws a new bitmap and shows that.
The picture it was made from was remembered by the session only: after a save and an open the
original was gone, and Reset Picture could not go back to it. The owner chose to keep it in
the file, with a corrected photograph stored as a JPEG so that the file does not grow by a PNG
of every photograph, and with Compress Pictures able to throw the originals away (next stage).

- **In the document**: `Document::media_originals` maps a corrected picture's media key to its
  original's. It counts as content (`same_content`) and is written to Warkah's own JSON, whose
  media store already held both pictures. The session's own map stays as it was; the engine
  asks both (`original_of`), and not for an original that is no longer in the document.
- **In `.docx`**: the original is written to `word/media/` beside the corrected picture and
  named in an extension of the picture's `a:blip`, after its effects:
  `<a:ext uri="urn:warkah:picture-original"><wk:original xmlns:wk="urn:warkah:picture"
  r:embed="rId…"/></a:ext>`. The reader takes it back into `media_originals`. A program that
  does not know the extension shows the corrected picture, which is all the standard markup
  says; saved from there, the extension and the original are most likely dropped, and the file
  is then as Warkah's were before this. An original that was WebP is written as a JPEG or PNG
  like any other picture (§177).
- **The corrected picture's format** (`stored`, `crates/engine/src/cmd/objects/picture.rs`): a
  JPEG at quality 92 when the original is a photograph (a JPEG, or a WebP stored with loss) and
  the result has nothing transparent in it; otherwise a PNG as before. Corrections are made
  from the original each time, so a photograph is encoded once, not once per correction.

RTF and ODT do not carry the original: a file saved as either resets to what it was saved as.

**For someone who shares a file**: the original is in it. A picture whitened or blurred by a
correction can be had back by Reset Picture, or taken out of the package, until Compress
Pictures is told to throw the originals away. That option is the next stage, and until it is
there this is a thing the file did not do before.

Tests: `reset_picture_goes_back_to_the_original_after_save_and_open` (as `.docx` and as JSON,
to the very bytes, also after a further correction; a picture never corrected gets no
extension), `a_corrected_photograph_is_stored_as_a_jpeg` (and a PNG for transparency and for a
picture that was not a photograph), `a_corrected_pictures_original_is_kept_in_the_package`
(the parts, the extension's place in the blip, read back, and an original no longer there).
Not run: the file in Word or any other program, in particular what Word does with the
extension when it saves.

## 179. Compress Pictures: a dialog, a resolution, cropped areas, originals (1 January 2027)

`picture.compress` brought the selected picture's longer side down to a number of pixels, and
nothing in the interface ran it. It is now what the owner's design (Rancangan dialog Compress
Pictures) lays out, and the way to throw away the originals that §178 began to keep.

- **The engine** (`crates/engine/src/cmd/objects/compress.rs`). `CompressOptions`: every
  picture or the selected one, a resolution in pixels per inch (0 keeps the pixels), whether
  to cut out what a crop hides, whether to throw the originals away. `compress_plan` says what
  they would do, picture by picture, and changes nothing; `compress` does it; both decide by
  `decide`. A bitmap shown several times is brought down to the largest size any of them
  needs, and a crop is cut out only when every showing crops it alike. Nothing is enlarged; a
  picture within a tenth of the size asked for, or whose re-encoding came out larger, is left;
  a picture that can't be decoded (a metafile, an SVG) is left. The result is stored by §178's
  rule, so a photograph stays a JPEG. A kept original is handed on to the compressed picture,
  so Reset Picture still goes back to it. What nothing names any more leaves the document's
  media store (`named`: the document without its bytes, as text, searched for the key, so a
  fill or a page background that names a picture keeps it). `picture.compress` takes `scope`,
  `ppi`, `deleteCropped`, `discardOriginals` (default: all, 220, true, false); `maxPixels`
  still does what it did. `Document::each_object` walks every story's objects as they stand.
- **The dialog** (`crates/ui-egui/src/dialogs/compress_pictures.rs`), opened by a new Compress
  button in Picture Format › Adjust (`ui.dialog` `compressPictures`): the Font dialog's side
  menu with two pages. Compress has Apply to, Resolution (Keep as it is, Print 220, Screen
  150, E-mail 96), Options, and beside them the plan's Result: the pictures' bytes now and
  afterwards, and how many each part touches. The warning under "Discard original pictures"
  shows only while it is ticked. Pictures lists the document's pictures, largest first, with
  page, pixels, shown size, resolution now, size, and what the options would do; a row of a
  picture in the body goes to it. Nothing changes until Compress; the status bar then says
  what the pictures came to.

Sizes in the plan are estimates by pixel count; the command answers with the real ones. The
page in the list is the page of the picture's paragraph, and a picture only in a header,
footer or note has none.

Tests: in the engine, `compress_brings_pictures_down_to_the_size_they_are_shown` (the plan,
the command, a second run, undo, keeping the pixels), `compress_deletes_what_a_crop_hides`,
`compress_keeps_or_discards_the_originals` (Reset Picture after each, the file written, an
original thrown away from a picture that needs no compressing),
`compress_can_be_kept_to_the_selected_picture`; in the interface,
`the_compress_pictures_dialog_chooses_and_then_compresses` (opened from its button, defaults,
the warning, a resolution, the list, Compress, Cancel) and
`compress_pictures_without_a_selected_picture_is_about_all_of_them`. Looked at: pictures of
both pages in the Light theme. Not run: the desktop app, other themes, the Indonesian
interface (the new text has no translation yet), real photographs.

## 180. The picture icons are a house in a frame (1 January 2027)

The picture icon was a sun over two mountains in a frame, which the owner found too like
Word's; and every button of Picture Format that had an icon (Corrections, Color,
Transparency, Styles, Border, Change, Reset, Compress) showed that same one. The owner's
design ("Rancangan ikon Picture"), after a building that read as a table at small sizes: a
house with a pitched roof.

`crates/ui-egui/src/icons/picture.rs`, drawn in code like the rest of the set. The frame, the
house's lines and its door take the theme's line colour; the roof (brick red), the wall
(cream) and the window (pale blue) are the picture's own colours.

| Name | Where | Its mark |
| --- | --- | --- |
| `picture` | Insert › Pictures, and inside Online Pictures | none |
| `pic.corrections` | Corrections | a sun |
| `pic.color` | Color | three dots of colour |
| `pic.transparency` | Transparency | the far half fades |
| `pic.styles` | Styles | a frame around the frame |
| `pic.border` | Border | a heavy frame in the accent |
| `pic.change` | Change | two arrows passing |
| `pic.reset` | Reset | an arrow turning round |
| `pic.compress` | Compress | two arrows meeting |

Alt Text's small picture shows the house's outline in place of a mountain line. The previews
in the picture menus keep the photograph (§174): at the size of a menu tile a photograph
reads; at 16 or 28 pixels it does not, which is why the icons are drawn.

Test: `every_picture_icon_is_drawn_and_its_own` (each name drawn by the set, no two alike).
The colour guard counts the new file's seven colours as the icons' own artwork. Looked at:
Picture Format and Insert in the Light theme, from the headless tests. Not run: the desktop
app, other themes, 150% scale.

## 181. Compress Pictures and the Picture Format menus in Indonesian (1 January 2027)

The Compress Pictures dialog (§179) came without Indonesian: in that interface it showed in
English. `warkah-support.rev` now pins the commit of andriyanto/warkah-support that adds its
39 rows to `locales/id/warkah.tsv`, and 17 more for the Picture Format menus that had none
(the buttons' descriptions and the gallery tiles' names). The words follow the catalogue's
own: Gambar, Krop, Atur Ulang Gambar, Batas, Resolusi, Opsi, Hasil, Urungkan.

One change here: the first column of the dialog's list of pictures is wider (a tenth of the
list, from seven hundredths), because "Halaman" broke over two lines where "Page" fitted.

The flatpak manifest pins the same commit (a test holds the two together).

Looked at: both pages of the dialog in Indonesian, from a headless run, in the Light theme.
Not looked at: each Picture Format menu in Indonesian.

## 182. The Bullet Library (1 January 2027)

The Bullets menu offered seven bullets as a row of buttons showing the characters themselves,
one of them (➢) painted by hand because the interface font has no such glyph. It is now the
library of the owner's design: twenty-one bullets, and a way to take any character.

- **The bullets** (`warkah_doc::numbering::BULLET_LIBRARY`): the seven there were (• ○ ▪ ◆ ➢ ✓ –)
  and fourteen more (● ◇ □ ■ ► → ★ ☑ ✗ + ◉ » ☆ ›). The rule of the design was that a bullet
  comes in only if the bundled fonts have its glyph and it survives Word. Every one is in
  Noto Sans Symbols or Noto Sans Symbols 2 (checked against the fonts' character maps), and a
  page of all twenty-one was drawn by `warkah-cli render --strict` with none refused. In a
  `.docx` each goes as itself: the three first in Arial, the text characters (– + » ›) in the
  paragraph's own font (`bullet_level`, which had only the dash), the rest in Segoe UI Symbol.
  ► is the pointer and not ▶, which some programs draw as a coloured emoji.
- **The menu** (`bullet_library`, `crates/ui-egui/src/ribbon/home.rs`): a heading as the other
  galleries have, three rows of seven tiles, each bullet drawn as a shape
  (`crates/ui-egui/src/icons/bullets.rs`) so that a tile shows its bullet whatever the
  interface font has; the tile of the bullet the paragraph has is turned on. Under them None
  and Define New Bullet…, each with an icon (`mi.bullet.none`, `mi.bullet.define`).
- **Define New Bullet** (`Dialog::DefineBullet`): a box for one character, typed or pasted; the
  first that is not a space is kept and becomes the bullet (`para.defineBullet`, which had no
  dialog). The engine already took any single character.

The Indonesian rows for the new text are in andriyanto/warkah-support, which
`warkah-support.rev` and the flatpak manifest now pin; the catalogue's word for a bullet is
"Poin".

Tests: `every_bullet_of_the_library_is_a_bullet_and_survives_a_docx` (each becomes the
bullet, in the font the rule gives, comes back from a `.docx`, and picked again takes the list
off) and `the_bullets_menu_is_the_bullet_library` (the tiles, the one in force, a tile picked,
Define New Bullet… and None). Looked at: the open menu in the Light theme, and a page of the
twenty-one bullets as Warkah draws them. Not run: the file in Word, so "survives Word" rests
on the fonts Word has, not on having opened it there; the desktop app; other themes.

## 183. No Color takes off a shading a file gave the text (1 January 2027)

The owner opened a `.doc` from Word in which some text has a colour behind it, and found the
colour could be changed but not removed. The file colours that text with a character shading,
not a highlight, and the two look alike on the page:

- the highlighter's **No Color** took off the highlight only, so a highlight put over the
  shading hid it and taking the highlight off showed it again;
- Shading › **No Color** took the shading off text selected inside one paragraph (§ "shades
  text"), but over several paragraphs it cleared the paragraphs' own shading and left the text's.

Now the highlighter's No Color clears the selected text's shading as well
(`format.highlight`), and Shading › No Color over several paragraphs clears their text's too
(`para.shading`; not when it is told to shade the paragraphs themselves). A colour from the
highlighter still leaves a shading alone. This is not Word's behaviour for the highlighter,
which leaves a shading where it is; it is what someone asking for no colour behind the text
means.

Test: `no_color_takes_off_a_shading_a_file_gave_the_text`. Seen on the owner's file through
`warkah-cli` before the fix (the three cases above) and not committed. Not run: the desktop
app.

The older test `shading_selected_text_shades_the_text_and_no_color_clears_it` (the original
project's #4685) pinned Word's behaviour, that the highlighter's No Color leaves a shading; it
now says a highlight colour leaves it and either No Color takes it off. Run for this change:
the engine's whole suite and clippy on the engine.

## 184. A double-click on an empty part of a page types there (1 January 2027)

The owner's second finding: on the first page, and on any other, typing could only start at
the left; a double-click anywhere else on the page did not put the caret there. A click goes
to the nearest text, and below the last line that is the end of the last line. Only a cover
page made by Insert › Cover Page had an answer (§ "type on the cover": a text box at the
click), and a first page that is ordinary text is not one.

`text.clickAndType` is Word's Click and Type, and the canvas runs it for a double-click in
the body in Print Layout, after the cover's own rule. Below the document's last line it adds
empty paragraphs down to the line clicked (as many as fit above the foot of that page, at most
200), and it sets the paragraph by where across the text area the click was: at the left
margin aligned left, in the middle centred, at the right aligned right, and anywhere else
aligned left with a left tab stop under the click and a tab, so that typing starts under the
pointer. On an empty paragraph's own line it only aligns it. On text, inside a table or a text
box, in a margin and in the other views it answers `{"typed": false}` and the double-click
selects the word as before. The commands it runs are made one undo step.

The zones' widths are this repository's; Word's were not measured, and its first-line indent
zone is not done. The paragraphs added take the last paragraph's style, as Enter gives it, so
under a heading they are what follows a heading. `docs/typing-parity.md` has the table.

Tests: `a_double_click_on_an_empty_part_of_the_page_types_there` (engine: the line, the three
alignments, the tab stop and where the caret is, one undo, an empty line, the refusals, the
foot of the page), `the_zone_is_where_across_the_text_the_click_was`, and
`double_click_on_an_empty_part_of_a_page_types_there` (through the mouse, then typing). Not
run: the desktop app; pages with columns, a floating picture or a footnote under the click.
Run: the whole engine and ui-egui suites, and clippy on both.

## 185. The Microsoft Store's copy shows the Dukungan page (1 January 2027)

The owner's third finding, and his decision: the copy uploaded to the Store keeps the support
page, in Help and in About. It had been hidden there since 29 December 2026 (§ "the Store's
copy"), because the Store's policy 10.8.2 takes voluntary donations through Microsoft's payment
request API or a secure third-party purchase API, and a QRIS code is neither: it is scanned
with the person's own payment app. The policy was read again for this change (version 7.20,
effective 22 October 2026) and says the same.

Now every copy has the Help › Dukungan button and the About › Dukungan tab, and `ui.dialog`
`support` opens that tab. `WordApp::is_store_copy` had no other use and is removed; the update
buttons still open the Store's page (`set_store_page`). `packaging/msix/README.md` says what to write in the notes for
certification and where the page is, should the Store refuse a submission over it. That risk
is the owner's to take and is not removed by this change.

Test: `the_store_copy_has_the_support_page_too` (it was
`the_store_copy_does_not_ask_for_support`). Not run: an MSIX package; the Store's certification.

## 186. Picture Format › Size in columns, and the Size dialog with a side menu (2 January 2027)

The owner's two revisions after trying the build of 1 January.

**The ribbon group.** Picture Format › Size had three rows of different makes: W, H and
Rotation; Crop with four percentages and Reset; and Alt. Nothing stood under anything. It is
now three rows in two columns of name and box: Width and Height, Crop and Rotation, and the
alternative text across both. The names are whole words in a column of one width
(`field_label`), the boxes one width (`boxed`), so the boxes stand under one another. The four
crop percentages and their Reset left the ribbon for the dialog's Crop page; the Crop button
and the handles on the page are as before. Shape Format › Size has the same names and columns.

**The dialog.** The Size dialog (the group's launcher, `picture.size` without a size) has the
Font dialog's form: the side menu, a page, and the bottom bar with OK and Cancel
(`dialogs_layout/size.rs`). Its pages are Size (height, width, rotation, scale, Lock aspect
ratio, Relative to original picture size, and the original size with Reset in a card), Crop
(the four percentages and Reset Crop) and Alt Text (a box of several lines). A shape has the
Size page alone. Nothing changes until OK, and OK is one undo step for the crop, the angle,
the size and the text (`SizeForm::apply`, each only if changed here; the size always, as
before). Enter ends the typing in a box and is not OK, as in this dialog before. A crop set
here changes what Reset and the scale count from, as the engine's own rule does.

`warkah-support.rev` moves to the commit with the six Indonesian rows for the pages' lines
(warkah-support #11), in the Flatpak manifest too.

Tests: `size_dialog_has_a_side_menu_and_ok_is_one_undo_step` and
`picture_size_group_is_laid_out_in_columns`; the older Size dialog and ribbon tests look for
the new names. Looked at: the three pages and the ribbon group, Light theme, English. Not run:
the desktop app; the pages in Indonesian or another theme.

## 187. The Size dialog's bottom bar has Units (2 January 2027)

The owner asked for a choice of unit in the Size dialog. Its lengths were already shown in the
interface unit (File › Options › Advanced › Measurement units) and take any unit typed (`5 cm`,
`300 px`), but nothing in the dialog said so or changed it. The bottom bar now has the Modify
Style dialog's Units picker (centimetres, millimetres, inches): it sets that same option, so
the ribbon's boxes and the ruler follow, and it changes nothing in the document.

Test: in `size_dialog_has_a_side_menu_and_ok_is_one_undo_step`. Looked at: the dialog in
centimetres. Not run: the desktop app.

## 188. A trial build for Windows 7 (2 January 2027)

The owner tried Warkah on computers for hire in Padang: most run Windows 7 (Ultimate, 64-bit),
and Warkah does not start there. The cause is not Warkah's code: since Rust 1.78 the Windows
target a release is built for needs Windows 10. The installer has no such condition, so it
installs and then the program fails to start.

`windows7-trial.yml` (by hand only) builds `warkah` and `warkah-cli` for Rust's Windows 7
target, `x86_64-win7-windows-msvc`. The target is tier 3, with no prebuilt standard library,
so the job uses the nightly compiler and `-Zbuild-std=std,panic_abort`. It runs the CLI on the
runner (version, a sample to `.docx`, that to PDF), lists the system libraries each program
names (what Windows 7 would refuse to start over), and uploads a ZIP with the programs, the
notices, the cover pages and `docs/windows-7-trial.md`, which says what to try and what to
send back.

Nothing in the programs changed. The graphics need no change to try: `apps/warkah/src/graphics.rs`
already falls back to OpenGL where there is no Direct3D 12 adapter, which is every Windows 7.
Whether an old driver's OpenGL is enough is one of the things the trial is for.

Not run: the workflow itself has not run yet when this is written, and nothing has run on
Windows 7. Not done: 32-bit, an installer, a release. Whether Windows 7 becomes a supported
platform is the owner's decision after the trial.

The first run (3 January 2027) stopped before the compiler: PowerShell read the comma in
`-Zbuild-std=std,panic_abort` as a list. The argument is quoted now.

## 189. Table guides stop under a picture in front of the text (3 January 2027)

The owner's finding: a picture set In Front of Text, over a table, showed the table's lines
through it on screen; the printed page did not. The lines were the table guides (View
Gridlines, and the guides of a header or footer being edited), which are not part of the
document: the canvas draws them over the page's picture, so over everything on the page.

The guides are now drawn as line segments (`gridline_segments`): each cell's edges, less the
stretches under a picture, or a filled shape, that the page draws after the cell, which is
what "in front" is. A picture behind the text is drawn before the cells and hides nothing, as
on paper. A turned picture hides nothing either (its frame is not what it covers), and charts
and unfilled shapes do not hide, as they can be seen through. Printing and PDF are unchanged:
the guides were never in them.

Test: `table_gridlines_stop_under_a_picture_in_front_of_the_text` (a real table and picture,
in front and behind). Not run: the desktop app.

## 190. Windows 7: the trial's result, and the decision (3 January 2027)

The trial build of § 188 was made and read. `warkah-cli.exe` names only libraries Windows 7
has. `warkah.exe` names four it does not (`combase.dll`, the two `api-ms-win-core-winrt`
libraries and `windows.data.pdf.dll`), through the `windows` crate, the printing in
`vendor/winprint.rs` and one WinRT question in `apps/warkah/src/animations.rs`, so Windows 7
would refuse to start it. A port would mean loading those late, a patched copy of the
`windows` crate kept up with each update, the WinRT calls skipped, and printing left out or
written anew, with only the owner able to test any of it.

The owner decided not to go on: Windows 7 is not supported, and Warkah needs Windows 10 or
later. `docs/windows-7-trial.md` records the result and what a port would take; the workflow
stays, by hand only. Nothing in the programs changed, and nothing was run on Windows 7.

The installer: § 188 said it installs on Windows 7 and the program then fails to start. That
was a guess and it was wrong. The owner tried it on a hired computer: Windows 7 refuses the
installation itself, as "not a valid Win32 application". So nothing is left half-installed
there, and the installer needs no check of its own.

`README.md` now says so where the downloads are listed: Windows 10 (64-bit) or later, and
that Warkah does not run on Windows 7, 8 or 8.1 (the refused installer was seen on Windows 7
alone).

## 191. Version 3.1.0 (3 January 2027)

The version is 3.1.0 (`cargo xtask version set 3.1.0`), as the owner set for the release he
names "Kado Tahun Baru 2027 dari Warkah". It brings what sections 159 to 190 describe: icons
on the rows of the ribbon's menus and the preview galleries (Watermark, Picture Format), the
work on documents full of photographs (sections 175 to 179: pictures kept at the size shown,
decoded off the interface's thread, WebP written as JPEG or PNG, originals kept, Compress
Pictures), the bullet library, Click and Type, No Color over a shading, the Size group and
dialog, and the Dukungan page in the Microsoft Store's copy. Nothing else changes in this
step. The release itself is built and drafted in andriyanto/warkah-release, and the Store's
packages are made from its portable zips (`packaging/msix/README.md`).
