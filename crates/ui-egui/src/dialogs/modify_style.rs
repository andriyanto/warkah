//! Modify Style: one style's whole formatting, a page at a time.
//!
//! A side menu down the left picks the page (Styles, Fonts, Paragraph, Tabs, Border, Frame,
//! Numbering, Text Effect), the page's fields fill the middle, and a preview on the right lays
//! out paragraphs in the style as edited, through the document's own layout and renderer. The
//! bottom bar sums the style up beside OK and Cancel.
//!
//! The dialog edits a copy of the style's own formatting ([`StyleForm`]); its fields show the
//! style as it resolves, with what it inherits from the style it is based on. OK sends one
//! `styles.modify` with only what changed since the dialog opened (one undo step), so another
//! window that changed the same style meanwhile keeps its own changes. Each document window has
//! its own dialog (see [`crate::window_ui`]), on its own document.

use super::font_dialog::{Look, bar_buttons, bottom_bar, nav_item};
use egui::{Rect, Sense, Ui, Vec2, pos2, vec2};
use serde::Serialize;
use serde_json::{Map, Value, json};
use warkah_doc::numbering::Level;
use warkah_doc::props::{TabAlign, TabLeader};
use warkah_doc::resolve::{ResolvedChar, ResolvedPara};
use warkah_doc::{CharProps, Document, ParaProps, Style, StyleKind, TextColor};

use super::{Dialog, Tokens, WordApp, semibold};
use crate::dialogs_para::LineForm;

pub(crate) mod pages;
mod preview;
#[cfg(test)]
mod tests;

/// The pages of Modify Style, in the side menu's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StylePage {
    Styles,
    Fonts,
    Paragraph,
    Tabs,
    Border,
    Frame,
    Numbering,
    Effects,
}

/// Each page: its label and the ribbon icon drawn beside it.
pub const PAGES: [(StylePage, &str, &str); 8] = [
    (StylePage::Styles, "Styles", "styles"),
    (StylePage::Fonts, "Fonts", "fonts"),
    (StylePage::Paragraph, "Paragraph", "pilcrow"),
    (StylePage::Tabs, "Tabs", "ruler"),
    (StylePage::Border, "Border", "borders"),
    (StylePage::Frame, "Frame", "textBox"),
    (StylePage::Numbering, "Numbering", "numbering"),
    (StylePage::Effects, "Text Effect", "effects"),
];

impl StylePage {
    /// The page's heading and the line under it.
    fn title(self) -> (&'static str, &'static str) {
        match self {
            StylePage::Styles => ("Styles", "Name, base style and where the style shows"),
            StylePage::Fonts => ("Fonts", "Font, size, colour, effects and character spacing"),
            StylePage::Paragraph => ("Paragraph", "Alignment, indents, spacing and breaks"),
            StylePage::Tabs => ("Tabs", "Tab stops, their alignment and leader"),
            StylePage::Border => ("Border", "Lines around the paragraph and its shading"),
            StylePage::Frame => ("Frame", "The paragraph in a box the text flows around"),
            StylePage::Numbering => ("Numbering", "The list number the style gives its paragraphs"),
            StylePage::Effects => ("Text Effect", "Fill, outline, shadow, glow and reflection"),
        }
    }

    /// Whether a style of `kind` has this page: a character style has no paragraph formatting.
    pub fn applies_to(self, kind: StyleKind) -> bool {
        match self {
            StylePage::Styles | StylePage::Fonts | StylePage::Effects => true,
            _ => kind == StyleKind::Paragraph,
        }
    }
}

/// The Modify Style dialog's state: the style's own formatting as edited, the page shown, and
/// what the style was when the dialog opened.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleForm {
    pub id: String,
    pub kind: StyleKind,
    pub page: StylePage,
    pub name: String,
    pub based_on: Option<String>,
    pub next: Option<String>,
    /// Shown in the Styles gallery.
    pub quick: bool,
    /// Formatting a paragraph in the style updates the style (`Style::auto_update`).
    pub auto_update: bool,
    /// The style's own formatting (what it sets over its base style).
    pub chr: CharProps,
    pub para: ParaProps,
    /// The list levels the style numbers its paragraphs with (`None`: no numbering), the level
    /// the style is, and whether Numbering changed them (only then does OK send them).
    pub numbering: Option<Vec<Level>>,
    pub num_level: u8,
    pub numbering_changed: bool,
    /// Tabs page: the stop being edited (points), its alignment and leader.
    pub tab_pos: f32,
    pub tab_align: TabAlign,
    pub tab_leader: TabLeader,
    /// Border page: the lines as its editor has them.
    pub border: LineForm,
    /// The style when the dialog opened: OK sends what differs from it.
    #[serde(skip)]
    start: Box<Style>,
    /// The style as edited, resolved, for the fields and the bottom bar: (what it was resolved
    /// from, the result).
    #[serde(skip)]
    resolved: Option<(String, Box<(ResolvedPara, ResolvedChar)>)>,
}

impl StyleForm {
    /// The dialog for style `id` of the window's document.
    pub fn read(app: &WordApp, id: &str) -> Option<StyleForm> {
        let doc = &app.session.doc;
        let st = doc.styles.get(id)?.clone();
        let rp = doc.styles.resolve_para(&ParaProps { style: Some(id.into()), ..Default::default() });
        let list = if st.kind == StyleKind::Paragraph { rp.numbering.filter(|n| n.num != 0) } else { None };
        let numbering = list.and_then(|n| warkah_engine::cmd::lists::levels_of(&app.session, n.num));
        let first_tab = rp.tabs.first().copied();
        let page = StylePage::Styles;
        Some(StyleForm {
            id: id.to_string(),
            kind: st.kind,
            page,
            name: st.name.clone(),
            based_on: st.based_on.clone(),
            next: st.next.clone(),
            quick: st.quick,
            auto_update: st.auto_update,
            chr: st.chr.clone(),
            para: st.para.clone(),
            num_level: list.map(|n| n.level.min(8)).unwrap_or(0),
            numbering,
            numbering_changed: false,
            tab_pos: first_tab.map(|t| t.pos).unwrap_or(0.0),
            tab_align: first_tab.map(|t| t.align).unwrap_or_default(),
            tab_leader: first_tab.map(|t| t.leader).unwrap_or_default(),
            border: LineForm::read(rp.borders.as_ref()),
            start: Box::new(st),
            resolved: None,
        })
    }

    /// The document's style sheet with this style as edited (its numbering aside).
    pub(crate) fn sheet(&self, doc: &Document) -> warkah_doc::StyleSheet {
        let mut sheet = (*doc.styles).clone();
        if let Some(st) = sheet.get_mut(&self.id) {
            st.chr = self.chr.clone();
            st.para = self.para.clone();
            st.based_on = self.based_on.clone();
        }
        sheet
    }

    /// The style as edited, resolved: how its paragraphs and characters come out. Worked out
    /// again only when the edits change.
    pub(crate) fn resolve(&mut self, doc: &Document) -> (ResolvedPara, ResolvedChar) {
        let key = serde_json::to_string(&(&self.chr, &self.para, &self.based_on)).unwrap_or_default();
        if let Some((k, r)) = &self.resolved
            && *k == key
        {
            return (**r).clone();
        }
        let sheet = self.sheet(doc);
        let para_style = (self.kind != StyleKind::Character).then_some(self.id.as_str());
        let chr = CharProps { style: (self.kind == StyleKind::Character).then(|| self.id.clone()), ..Default::default() };
        let r = (sheet.resolve_para(&ParaProps { style: Some(self.id.clone()), ..Default::default() }), sheet.resolve_char(para_style, &chr));
        self.resolved = Some((key, Box::new(r.clone())));
        r
    }

    /// The tab stops the style inherits from the one it is based on.
    pub(crate) fn inherited_tabs(&self, doc: &Document) -> Vec<warkah_doc::props::TabStop> {
        let sheet = self.sheet(doc);
        match &self.based_on {
            Some(b) => sheet.resolve_para(&ParaProps { style: Some(b.clone()), ..Default::default() }).tabs,
            None => Vec::new(),
        }
    }

    /// `styles.modify`'s parameters for what changed since the dialog opened; `None` when
    /// nothing did.
    pub fn params(&self) -> Option<Value> {
        let st = &self.start;
        let mut v = Map::new();
        if self.name.trim() != st.name && !self.name.trim().is_empty() {
            v.insert("name".into(), json!(self.name.trim()));
        }
        if self.next != st.next
            && let Some(n) = &self.next
        {
            v.insert("next".into(), json!(n));
        }
        if self.based_on != st.based_on {
            v.insert("basedOn".into(), json!(self.based_on.clone().unwrap_or_default()));
        }
        if self.quick != st.quick {
            v.insert("quick".into(), json!(self.quick));
        }
        if self.auto_update != st.auto_update {
            v.insert("autoUpdate".into(), json!(self.auto_update));
        }
        let mut clear = Map::new();
        for (part, before, after) in [("chr", to_map(&st.chr), to_map(&self.chr)), ("para", to_map(&st.para), to_map(&self.para))] {
            let (set, gone) = changes(&before, &after, &["numbering"]);
            if !set.is_empty() {
                v.insert(part.into(), Value::Object(set));
            }
            if !gone.is_empty() {
                clear.insert(part.into(), json!(gone));
            }
        }
        if !clear.is_empty() {
            v.insert("clear".into(), Value::Object(clear));
        }
        if self.numbering_changed {
            let n = match &self.numbering {
                Some(levels) => json!({
                    "levels": levels.iter().map(warkah_engine::cmd::lists::level_json).collect::<Vec<_>>(),
                    "level": self.num_level,
                }),
                None => Value::Null,
            };
            v.insert("numbering".into(), n);
        }
        if v.is_empty() {
            return None;
        }
        v.insert("style".into(), json!(self.id));
        Some(Value::Object(v))
    }

    /// The style in a sentence or two, for the bottom bar.
    fn summary(&mut self, doc: &Document) -> String {
        let (rp, rc) = self.resolve(doc);
        let mut parts = Vec::new();
        let mut font = format!("{} {}, {}", tl!("Font:"), rc.font, crate::i18n::fmt(tl!("{n} pt"), &[("n", &trim(rc.size))]));
        if rc.bold {
            font.push_str(&format!(", {}", tl!("Bold")));
        }
        if rc.italic {
            font.push_str(&format!(", {}", tl!("Italic")));
        }
        if let TextColor::Rgb(c) = rc.color {
            font.push_str(&format!(", {} {}", tl!("Font color:"), c.hex()));
        }
        parts.push(font);
        if self.kind == StyleKind::Paragraph {
            parts.push(crate::i18n::fmt(
                tl!("Space before {before} pt, after {after} pt"),
                &[("before", &trim(rp.space_before)), ("after", &trim(rp.space_after))],
            ));
            if rp.keep_next {
                parts.push(tl!("Keep with next").to_string());
            }
            if let Some(l) = rp.outline_level.filter(|l| *l < 9) {
                parts.push(crate::i18n::fmt(tl!("Level {n}"), &[("n", &(l + 1).to_string())]));
            }
            if let Some(l) = self.numbering.as_ref().and_then(|ls| ls.get(self.num_level as usize)) {
                parts.push(format!("{} {}", tl!("Numbering:"), pages::format_label(l.format)));
            }
        }
        if let Some(b) = self.based_on.as_deref().and_then(|b| doc.styles.get(b)) {
            parts.push(format!("{} {}", tl!("Based on:"), b.name));
        }
        parts.join(" · ")
    }
}

/// Points without a needless `.0` (the Font dialog's sizes too).
pub(crate) fn trim_points(v: f32) -> String {
    trim(v)
}

/// Points without a needless `.0`.
fn trim(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

fn to_map<T: Serialize>(v: &T) -> Map<String, Value> {
    match serde_json::to_value(v) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// What changed from `before` to `after` (property maps): the properties to set, and the ones
/// to clear first. A changed property is cleared and set again, so a property the engine
/// overlays part by part (text effects) ends up exactly as edited. `skip` names properties sent
/// another way.
fn changes(before: &Map<String, Value>, after: &Map<String, Value>, skip: &[&str]) -> (Map<String, Value>, Vec<String>) {
    let mut set = Map::new();
    let mut clear = Vec::new();
    for (k, v) in after {
        if skip.contains(&k.as_str()) || before.get(k) == Some(v) {
            continue;
        }
        if before.contains_key(k) {
            clear.push(k.clone());
        }
        set.insert(k.clone(), v.clone());
    }
    for k in before.keys() {
        if !after.contains_key(k) && !skip.contains(&k.as_str()) {
            clear.push(k.clone());
        }
    }
    (set, clear)
}

/// The dialog's body: the Font dialog's 900 by 584 points under the title bar, smaller in a
/// small window (the page then scrolls).
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(560.0, 900.0), (screen.y - 100.0).clamp(340.0, 584.0))
}

/// The dialog's body. Returns true to close. Laid out as the Font dialog's design: the side
/// menu, the page and the preview edge to edge, over the bottom bar with the units, the
/// summary, OK and Cancel.
pub(super) fn modify_style_dialog(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let Dialog::ModifyStyle { back, resume, form } = d else {
        return false;
    };
    let t = Tokens::get(ui.ctx());
    let k = Look::of(ui);
    let size = body_size(ui.ctx());
    let bar_h = 56.0;
    let content_h = size.y - bar_h;
    let nav_w = 180.0;
    let preview_w = ((size.x - nav_w) * 0.42).clamp(200.0, 300.0);
    let page_w = size.x - nav_w - preview_w;
    if !form.page.applies_to(form.kind) {
        form.page = StylePage::Styles;
    }
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        side_menu(ui, form, vec2(nav_w, content_h), &k);
        ui.allocate_ui_with_layout(vec2(page_w, content_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(content_h);
            let inner_w = page_w - 36.0;
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.set_width(inner_w);
                let (title, hint) = form.page.title();
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(egui::RichText::new(tl!(title)).font(semibold(16.0)).color(k.text));
                ui.label(egui::RichText::new(tl!(hint)).font(crate::theme::regular(12.0)).color(k.dim));
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.y = 5.0;
                egui::ScrollArea::vertical().id_salt(("modify_style_page", form.page)).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(inner_w - 14.0);
                    pages::page(app, ui, form);
                });
            });
        });
        preview::panel(app, ui, form, vec2(preview_w, content_h), &t, &k);
    });
    // The bottom bar: the units, the summary, OK and Cancel, as the Font dialog's.
    let bar = bottom_bar(ui, vec2(size.x, bar_h), &k);
    let summary = form.summary(&app.session.doc);
    let (ok, cancel) = ui
        .scope_builder(egui::UiBuilder::new().max_rect(bar).layout(crate::rtl::row_layout(ui, egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.spacing_mut().interact_size.y = 30.0;
            unit_picker(app, ui);
            let rest = (ui.available_width() - 2.0 * 80.0 - 2.0 * 12.0).max(60.0);
            ui.allocate_ui_with_layout(vec2(rest, 30.0), crate::rtl::row_layout(ui, egui::Align::Center), |ui| {
                ui.set_min_width(rest);
                ui.add(egui::Label::new(egui::RichText::new(summary).font(crate::theme::regular(12.0)).color(k.dim)).wrap());
            });
            bar_buttons(ui, &k)
        })
        .inner;
    if ok && let Some(params) = form.params() {
        let _ = app.run("styles.modify", params);
    }
    if (ok || cancel) && *back {
        app.dialog = Some(Dialog::ManageStyles { alphabetical: false, selected: form.id.clone() });
    }
    if (ok || cancel)
        && let Some(r) = resume.take()
    {
        app.dialog = Some(*r);
    }
    ok || cancel
}

/// The units the dialog's lengths (indents, tab stops, frames, list positions) are shown and
/// typed in: inches, centimetres or millimetres. It is File › Options › Advanced › Measurement
/// units, so the ruler and the other dialogs follow too. Spacing and font sizes stay in points,
/// as in Word. The Size dialog's bottom bar has the same picker.
pub(super) fn unit_picker(app: &mut WordApp, ui: &mut Ui) {
    use warkah_geom::Unit;
    const OFFERED: [(Unit, &str); 3] = [(Unit::Centimeters, "Centimeters"), (Unit::Millimeters, "Millimeters"), (Unit::Inches, "Inches")];
    let now = app.session.units();
    let label = ui.label(tl!("Units:"));
    let name = crate::options::UNITS.iter().find(|(u, _)| *u == now).map_or("Inches", |(_, n)| n);
    let shown = tl!(name);
    let mut picked = None;
    let r = craft_ui::ComboBox::from_id_salt("modify_style_units").selected_text(shown).width(110.0).icon(super::font_dialog::chevron).show_ui(
        ui,
        |ui| {
            for (u, name) in OFFERED {
                if ui.selectable_label(u == now, tl!(name)).clicked() {
                    picked = Some(u);
                }
            }
        },
    );
    r.response.labelled_by(label.id).on_hover_text(tl!("Also File › Options › Advanced › Measurement units"));
    if let Some(u) = picked.filter(|u| *u != now) {
        if let Err(e) = app.run("file.options", json!({"units": u})) {
            app.status(e);
        }
        // The fields read the unit without the app: they show it from this frame on.
        crate::options::sync(app);
    }
}

/// A Modify… or Update to Match Selection button (command `cmd`): greyed out, the reason on
/// hover, while the document doesn't let a style change (Restrict Editing). `true` when clicked.
pub(crate) fn style_button(ui: &mut Ui, app: &WordApp, cmd: &str, label: &str) -> bool {
    style_button_if(ui, app, cmd, egui::Button::new(label), true).clicked()
}

/// [`style_button`] for any style command (`styles.delete`, `styles.rename`…) and button, on
/// when `enabled` too; the response, so a caller can add its own hover text.
pub(crate) fn style_button_if(ui: &mut Ui, app: &WordApp, cmd: &str, button: egui::Button<'_>, enabled: bool) -> egui::Response {
    let why = app.session.why_disabled(cmd);
    let r = ui.add_enabled(enabled && why.is_none(), button);
    match why {
        Some(w) => r.on_disabled_hover_text(tl!(w)),
        None => r,
    }
}

/// The side menu, as the Font dialog's: the style's name, its kind, then a row per page, and a
/// note at its foot; edge to edge, with no frame of its own.
fn side_menu(ui: &mut Ui, form: &mut StyleForm, size: Vec2, k: &Look) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.nav);
    let white = egui::Color32::WHITE;
    p.text(pos2(r.min.x + 16.0, r.min.y + 12.0), egui::Align2::LEFT_TOP, &form.name, semibold(15.0), white);
    let kind = match form.kind {
        StyleKind::Character => tl!("Character style"),
        StyleKind::Table => tl!("Table style"),
        StyleKind::Numbering => tl!("List style"),
        StyleKind::Paragraph => tl!("Paragraph style"),
    };
    p.text(pos2(r.min.x + 16.0, r.min.y + 33.0), egui::Align2::LEFT_TOP, kind, crate::theme::regular(12.0), k.nav_sub);
    let header = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
    let named = ui.interact(header, ui.scope_id().with("modify_style_name"), Sense::hover());
    let title = format!("{}, {kind}", form.name);
    named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &title));
    let mut y = r.min.y + 60.0;
    for (page, label, icon) in PAGES {
        if !page.applies_to(form.kind) {
            continue;
        }
        let row = Rect::from_min_size(pos2(r.min.x + 8.0, y), vec2(r.width() - 16.0, 34.0));
        let resp = nav_item(ui, &p, row, label, form.page == page, k, |p, at| crate::icons::paint(p, at, icon, white, white));
        if resp.clicked() {
            form.page = page;
        }
        y += 36.0;
    }
    let note = tl!("Changes apply to every paragraph that uses this style.");
    let galley = p.layout(note.to_string(), crate::theme::regular(11.0), k.nav_sub, r.width() - 32.0);
    let h = galley.size().y;
    if r.max.y - h - 12.0 > y + 8.0 {
        p.galley(pos2(r.min.x + 16.0, r.max.y - h - 12.0), galley, k.nav_sub);
    }
}
