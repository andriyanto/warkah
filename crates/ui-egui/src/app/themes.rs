//! The interface theme's commands: the setting, and the user's own themes (`theme_file`).

use serde_json::{Value, json};

use super::{WordApp, theme};
use crate::theme_file;

impl WordApp {
    /// `ui.theme`, `ui.themes`, `ui.themeSave`, `ui.themeImport`, `ui.themeExport`,
    /// `ui.themeDelete`.
    pub(crate) fn theme_command(&mut self, id: &str, p: &Value) -> Option<Result<Value, String>> {
        let s = |k: &str| p.get(k).and_then(Value::as_str);
        Some(Ok(match id {
            "ui.theme" => {
                // `light`, `dark`, `teal` (Muted Teal), `system` (follow the OS appearance), or
                // `custom` with the `name` of one of the user's themes; no value reads it.
                if let Some(v) = s("value") {
                    match theme::Appearance::from_code(v) {
                        Some(theme::Appearance::Custom) => {
                            let wanted = s("name").unwrap_or_default().trim().to_lowercase();
                            let Some(name) = self.custom_themes().iter().map(|t| t.name.clone()).find(|n| n.to_lowercase() == wanted) else {
                                return Some(Err(format!(
                                    "there is no custom theme named {:?}; ui.themes lists them",
                                    s("name").unwrap_or_default()
                                )));
                            };
                            self.ui.custom_theme = name;
                            self.ui.theme = theme::Appearance::Custom;
                            self.themes_changed();
                        }
                        Some(a) => self.ui.theme = a,
                        None => return Some(Err(format!("unknown theme {v:?}; use light, dark, teal, system or custom"))),
                    }
                }
                let mut out = json!({"theme": self.ui.theme.code(), "dark": self.ui_is_dark()});
                if self.ui.theme == theme::Appearance::Custom {
                    out["name"] = json!(self.ui.custom_theme);
                }
                out
            }
            "ui.themes" => {
                // The built-in themes and the user's own, and which is in use.
                let custom: Vec<Value> =
                    self.custom_themes().iter().map(|t| json!({"name": t.name, "base": if t.palette.dark { "dark" } else { "light" }})).collect();
                let builtin: Vec<&str> = theme::Appearance::ALL.iter().map(|a| a.code()).collect();
                json!({"builtin": builtin, "custom": custom, "theme": self.ui.theme.code(), "name": self.ui.custom_theme,
                    "folder": self.services.themes_dir.as_ref().map(|d| d.to_string_lossy().into_owned())})
            }
            "ui.themeSave" => match self.save_theme(p) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            },
            "ui.themeImport" => {
                // `{"file": path}` adds that theme file to the user's themes (under its own name,
                // numbered if a theme has it) and, unless `"use": false`, switches to it. Without
                // a file, asks for one.
                match s("file") {
                    Some(file) => match self.import_theme(file, p.get("use").and_then(Value::as_bool).unwrap_or(true)) {
                        Ok(name) => json!({"imported": name}),
                        Err(e) => return Some(Err(e)),
                    },
                    None => {
                        let req = crate::FileDialogRequest::Open { purpose: "theme".into() };
                        let _ = self.ask_file(req, crate::file_dialogs::AfterPick::ThemeImport);
                        json!({"asked": true})
                    }
                }
            }
            "ui.themeExport" => {
                // `{"name"?, "file"?}`: write that theme (the one in use without a name) as a
                // theme file to share; without a file, asks where.
                let wanted = s("name").map_or_else(|| self.ui.custom_theme.to_lowercase(), |n| n.trim().to_lowercase());
                let Some(found) = self.custom_themes().iter().find(|t| t.name.to_lowercase() == wanted).cloned() else {
                    return Some(Err("name one of your themes to export (ui.themes lists them)".into()));
                };
                match s("file") {
                    Some(file) => match theme_file::export(&found, std::path::Path::new(file)) {
                        Ok(()) => json!({"exported": found.name, "file": file}),
                        Err(e) => return Some(Err(e)),
                    },
                    None => {
                        let req = crate::FileDialogRequest::Save { name: format!("{}.{}", found.name, theme_file::EXTENSION), dir: None };
                        let _ = self.ask_file(req, crate::file_dialogs::AfterPick::ThemeExport { name: found.name.clone(), draft: None });
                        json!({"asked": true})
                    }
                }
            }
            "ui.themeDelete" => {
                // `{"name"}`: take one of the user's themes away. In use, the interface goes back
                // to the built-in theme it was based on.
                let Some(dir) = self.services.themes_dir.clone() else { return Some(Err("there is no themes folder".into())) };
                let Some(name) = s("name") else { return Some(Err("ui.themeDelete needs the theme's name".into())) };
                let wanted = name.trim().to_lowercase();
                let Some(found) = self.custom_themes().iter().find(|t| t.name.to_lowercase() == wanted).cloned() else {
                    return Some(Err(format!("there is no custom theme named {name:?}")));
                };
                if let Err(e) = theme_file::delete(&dir, &found.name) {
                    return Some(Err(e));
                }
                if self.ui.theme == theme::Appearance::Custom && self.ui.custom_theme == found.name {
                    self.ui.theme = if found.palette.dark { theme::Appearance::Dark } else { theme::Appearance::Light };
                    self.ui.custom_theme.clear();
                }
                self.themes_changed();
                json!({"deleted": found.name, "theme": self.ui.theme.code()})
            }
            _ => return None,
        }))
    }

    /// `ui.themeSave`: keep a theme of the user's own. `{"name", "base": "light"|"dark",
    /// "colors": {name: "#RRGGBB"}}` as in a theme file; a colour not given is the base's.
    /// `"replaces"` names the kept theme this one takes the place of (itself, or under its old
    /// name): without it a name another theme has is refused, so a theme is never replaced by
    /// accident. Unless `"use": false`, the interface switches to the theme.
    fn save_theme(&mut self, p: &Value) -> Result<Value, String> {
        let dir = self.services.themes_dir.clone().ok_or("there is no themes folder to keep a theme in")?;
        let file = json!({
            "warkahTheme": theme_file::FORMAT,
            "name": p.get("name").cloned().unwrap_or(Value::Null),
            "base": p.get("base").cloned().unwrap_or_else(|| json!("light")),
            "colors": p.get("colors").cloned().unwrap_or_else(|| json!({})),
        });
        let theme = theme_file::parse(&file.to_string())?;
        let replaces = p.get("replaces").and_then(Value::as_str).map(str::to_string);
        let existing: Vec<String> = self.custom_themes().iter().map(|t| t.name.clone()).collect();
        let old = replaces.as_deref().and_then(|r| existing.iter().find(|n| theme_file::same_name(n, r)).cloned());
        if existing.iter().any(|n| theme_file::same_name(n, &theme.name) && old.as_deref() != Some(n.as_str())) {
            return Err(crate::i18n::fmt(tl!("There is already a theme named {name}. Give this one another name."), &[("name", &theme.name)]));
        }
        theme_file::save(&dir, &theme)?;
        // Renamed: the theme under its old name goes.
        if let Some(old) = old.as_deref().filter(|o| !theme_file::same_name(o, &theme.name)) {
            theme_file::delete(&dir, old)?;
        }
        let was_used = self.ui.theme == theme::Appearance::Custom && old.as_deref() == Some(self.ui.custom_theme.as_str());
        if p.get("use").and_then(Value::as_bool).unwrap_or(true) || was_used {
            self.ui.custom_theme = theme.name.clone();
            self.ui.theme = theme::Appearance::Custom;
        }
        self.themes_changed();
        Ok(json!({"saved": theme.name, "theme": self.ui.theme.code()}))
    }
}
