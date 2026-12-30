# Interface themes: roadmap

Status: stages 1 to 6 done; the check on Windows ARM64 waits for the owner to ask (30 December 2026). Agreed with the owner on 30 December 2026, after the
design "Warkah – Pratinjau tema Muted Teal" (main window, theme choices, Theme Editor).

Warkah has three interface themes: System, Light and Dark. The owner asked for a fourth, Muted
Teal, and then for themes a person makes themselves: a full editor, theme files to share, and
changes applied at once to the windows that are open. Each stage is a pull request of its own.

| Stage | What | State |
|---|---|---|
| 1 | Every interface colour comes from `theme::Tokens`; a test keeps it so | done (§151) |
| 2 | Muted Teal as a built-in theme (View › Interface Theme, Options), light | done (§152) |
| 3 | Custom themes and the theme file (`.warkah-theme`, JSON): kept in `Themes` in Warkah's settings folder; import, export, pick, delete (`ui.themes`, `ui.theme`, `ui.themeImport`, `ui.themeExport`, `ui.themeDelete`); listed in View › Interface Theme and Options | done (§153) |
| 4 | The Theme Editor dialog, as designed (`ui.dialog` `themeEditor`, View › Interface Theme › Customize Theme…, Options › Customize…): six groups of colours, name, "Based on", starting colours, Auto for the colours that follow the accent, My themes, Import…, Export…, Reset; Save keeps the theme (`ui.themeSave`) | done (§154) |
| 5 | Live preview in every open window (Save keeps, Cancel restores), and the readability check with Fix | done (§155) |
| 6 | The theme file's documentation (`docs/theme-file.md`, §156). The themes' wording in Indonesian, with Indonesian offered as an interface language (§157). A check on Windows ARM64: only when the owner asks | done, but for the check |

## Decisions

1. A document's page stays white. Reviewers' colours and the Find highlight are not the theme's.
2. Poor contrast is warned about, with Fix; such a theme can still be saved.
3. All colours are shown, in six groups; there is no "Advanced" part.
4. Muted Teal is a light theme. A dark one can be made in the editor, based on Dark.
5. A theme is the whole app's: not a window's, and not a document's.

## A theme file

One theme is one small JSON file: a format version, the name, the base (Light or Dark) and the
colours by name, as hex. It holds colours only, nothing that runs. Read as hostile input: a
bad colour is refused, a colour the file lacks comes from the base (so a file from an older
Warkah still works), the size is bounded, and a broken file is an error, never a crash.

## Not part of this

Interface fonts and sizes, icons that differ by theme, and an online gallery of themes.
