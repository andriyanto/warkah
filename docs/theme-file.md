# Theme files (`.warkah-theme`)

Status: describes format 1, as Warkah reads and writes it (30 December 2026).

A theme of your own is one small text file. Warkah makes it for you in the Theme Editor (View ›
Interface Theme › Customize Theme…), and you can also write or change one by hand, keep it, and
give it to someone else. This page is the whole format.

## The file

```json
{
  "warkahTheme": 1,
  "name": "Marun Kantor",
  "base": "light",
  "colors": {
    "accent": "#8A4A4F",
    "accent_text": "#5D2A2E",
    "ribbon": "#FBF7F7",
    "selection": "#B5555D60"
  }
}
```

| Key | What it is |
|---|---|
| `warkahTheme` | The format's version. It is `1`. A file with a higher number than the Warkah reading it knows is refused, with a message that says so. |
| `name` | The theme's name, as the menus show it: 1 to 60 characters, none of them a control character (so no line break). |
| `base` | `"light"` or `"dark"`: the built-in theme the file starts from. It also decides whether the interface is drawn as a light or a dark one. |
| `colors` | The colours the theme changes, by name (the tables below). |

Rules:

- A colour is `#RRGGBB`, or `#RRGGBBAA` for one that lets what is under it show (the last two
  digits are its opacity, `FF` solid). Upper or lower case.
- **A colour the file doesn't name is the base theme's.** A file can hold one colour or all 63.
  So a file written for an older Warkah still reads in a newer one that has more colours.
- A colour name this Warkah doesn't know is skipped, so a file from a newer Warkah still reads.
- A file holds colours only. Nothing in it is run, and its name is never used as a path.
- A file is at most 64 KB (a whole theme is under 3 KB). A wrong shape, version, name or colour
  is refused with a message that says which.
- The page of a document stays white whatever the theme, each reviewer keeps their own colour,
  and the Find highlight stays yellow: those are not a theme's.

The file is the same on Windows, macOS and Linux.

## Where themes are kept

One file a theme, in the folder `Themes` of Warkah's settings folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Warkah\Themes` |
| macOS | `~/Library/Application Support/Warkah/Themes` |
| Linux | `~/.config/warkah/Themes` (or `$XDG_CONFIG_HOME/warkah/Themes`) |

You don't need to put a file there yourself:

- **Import**: View › Interface Theme › Import Theme…, or Import… in the Theme Editor. The file
  is copied into the folder and the theme is switched to. An import never replaces a theme you
  have: a name that is taken gets a number ("Marun Kantor (2)").
- **Export**: Export… in the Theme Editor writes the theme as it is in the editor to a file you
  choose, to share or to keep.
- **Delete**: My themes in the Theme Editor.

At most 200 theme files are read from the folder. A file there that doesn't read is left out of
the menus, and noted in the log.

## Writing one by hand

The quickest way is to start in the Theme Editor: pick a starting colour, Export…, and change
the file. Or write a file with only an `accent`: the rest is the base theme's.

Note that a file holds exactly the colours it names. In the Theme Editor, picking an Accent
also sets the colours that follow it (marked Auto there), and Save writes all of them into the
file. In a file written by hand nothing follows: name each colour you want changed. The colours
that follow the Accent in the editor are marked in the tables below (L on a light base, D on a
dark one).

When you import the file, open the Theme Editor to see its readability check: it lists pairs of
colours that are too faint to read together.

## The colours

### Accent & selection

The colour of what is chosen, active or in focus.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `accent` | Accent | File tab, OK, slider |  |
| `accent_text` | Accent text | Active tab, headings | L D |
| `on_accent` | On accent | Text on the accent | D |
| `checked` | Active button | Bold when on, tiles | L D |
| `selection` | Text selection | Selected words | L D |
| `hover` | Hover | Under the pointer |  |
| `pressed` | Pressed | While clicked |  |
| `nav` | Side menu | File page, dialogs | L D |
| `nav_selected` | Side menu item | The chosen page | L |
| `nav_dim` | Side menu note | Its second line | L |
| `heading` | Section heading | Small headings | L D |
| `menu_hover` | Menu hover | Item under the pointer | L |

### Window & ribbon

The window's frame, the tabs and the ribbon.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `header` | Header | Title bars | L |
| `header_text` | Header text | Titles | L |
| `header_text_dim` | Header text, dim | Second-rank text | L |
| `header_text_disabled` | Header text, off | Unavailable | L |
| `header_hover` | Header hover | Under the pointer | L |
| `header_border` | Header outline | Boxes on the header | L |
| `header_accent` | Header accent | Marks on the header | L D |
| `title_bar` | Title row | Quick access, search |  |
| `tab_strip` | Tab strip | Behind the tabs |  |
| `ribbon` | Ribbon | Behind the buttons |  |
| `group_label` | Group label | Clipboard, Font… |  |
| `status_bar` | Status bar | Foot of the window |  |
| `panel` | Panel | Side panes, bars |  |
| `border` | Border | Thin rules |  |
| `border_strong` | Strong border | Frames, menus |  |

### Text & icons

What you read on the interface.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `text` | Text | Labels, menus |  |
| `text_dim` | Dim text | Hints, notes |  |
| `text_disabled` | Disabled text | Unavailable |  |
| `text_faint` | Faint text | Smallest notes |  |
| `label` | Field label | Beside a box |  |
| `icon` | Icon | Ribbon icons |  |

### Boxes & buttons

Where you type and what you click.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `input` | Box | Text boxes, lists |  |
| `input_border` | Box outline | Around a box |  |
| `field_border` | Field outline | In dialogs |  |
| `tile_border` | Tile outline | Effect tiles |  |
| `menu` | Menu | Drop-down menus |  |
| `rule_light` | Light rule | Between sections |  |
| `placeholder` | Placeholder | Bars for text |  |
| `preview_bg` | Preview | Behind a preview | L |
| `close_hover` | Close, hover | Under the pointer |  |
| `close_pressed` | Close, pressed | While clicked |  |
| `on_close` | Close mark | The mark on it |  |

### Document area

Around the page; the page itself stays white.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `canvas` | Workspace | Behind the page |  |
| `page_shadow` | Page shadow | Around the page |  |
| `ruler` | Ruler | Inside the margins |  |
| `ruler_margin` | Ruler margin | Outside the margins |  |
| `ruler_tick` | Ruler marks | Ticks and numbers |  |
| `handle` | Handle | Picture corners |  |
| `handle_shadow` | Handle shadow | Under a handle |  |
| `guide` | Guide | Alignment lines |  |
| `equation_box` | Equation frame | Around an equation | L |
| `crop_handle` | Crop handle | While cropping |  |
| `crop_dim` | Crop shade | The part cut away |  |

### Review & markup

Comments, changes and status colours.

| Name in the file | In the Theme Editor | Where it is seen | Follows the Accent |
|---|---|---|---|
| `balloon` | Balloon | Comment cards |  |
| `markup_area` | Markup area | Beside the page |  |
| `markup_edge` | Markup edge | Its border |  |
| `resolved_text` | Resolved | On a balloon |  |
| `blue` | Blue | Links, information |  |
| `red` | Red | Errors |  |
| `green` | Green | Done |  |
| `orange` | Orange | Warnings |  |

## From a script

A running Warkah takes the same through its control channel (`docs/control-protocol.md`):
`ui.themes` lists the themes, `ui.theme` switches, `ui.themeSave` keeps one from its colours,
and `ui.themeImport`, `ui.themeExport` and `ui.themeDelete` do what their names say.

## Revision history

- 30 December 2026: first written, for format 1.
