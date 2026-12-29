//! The interface theme's commands: the setting, and the user's own themes (`theme_file`).

use serde_json::{Value, json};

use super::{WordApp, theme};
use crate::theme_file;

impl WordApp {
    /// `ui.theme`, `ui.themes`, `ui.themeImport`, `ui.themeExport`, `ui.themeDelete`.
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
                        let _ = self.ask_file(req, crate::file_dialogs::AfterPick::ThemeExport { name: found.name.clone() });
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
}
