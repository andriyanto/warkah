use super::{Serialize, Ui, Value, WordApp, buttons, fit_size, heading, json, run};

// ---------------------------------------------------------------------------------------------
// Size

/// The Size dialog's fields (Picture Format › Size launcher, #2573) for the selected picture or
/// shape. Lengths are in points; the fields show them in the interface unit.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeForm {
    /// Where the object sized is (the selected one when the dialog opened).
    pub at: warkah_doc::Pos,
    pub width: f32,
    pub height: f32,
    /// Changing one side changes the other in proportion (on for pictures, as in Word).
    pub lock: bool,
    /// The scale counts from the original size; otherwise from the size the dialog opened with.
    pub relative: bool,
    /// The size the dialog opened with.
    pub start: (f32, f32),
    /// What the crop leaves of the picture's original size: Reset's size. None for a shape, or a
    /// picture whose image can't be read.
    pub original: Option<(f32, f32)>,
    /// The original size before the crop, and a bitmap's pixels, as shown.
    pub uncropped: Option<(f32, f32)>,
    pub pixels: Option<(u32, u32)>,
    /// The side menu's page: `size`, `crop` or `alt`.
    pub page: &'static str,
    /// A picture (it has the Crop and Alt Text pages); a shape has the Size page alone.
    pub picture: bool,
    /// The angle in degrees, and the one the dialog opened with.
    pub rotation: f32,
    pub rotation_start: f32,
    /// What is cropped off the left, top, right and bottom, as fractions of the source; and
    /// what the dialog opened with.
    pub crop: [f32; 4],
    pub crop_start: [f32; 4],
    /// The alternative text, and what the dialog opened with.
    pub alt: String,
    pub alt_start: String,
    /// What the form was read from (see [`seen`]).
    #[serde(skip)]
    seen: Seen,
}

/// An object's picture, crop and size, bit for bit: what [`SizeForm::follow`] compares.
type Seen = (String, [u32; 4], [u32; 2]);

fn seen(o: &warkah_doc::para::InlineObject) -> Seen {
    let (w, h) = o.frame().map_or((0.0, 0.0), |(w, h, _)| (w, h));
    match o {
        warkah_doc::para::InlineObject::Image { media, crop, .. } => (media.clone(), crop.map(f32::to_bits), [w.to_bits(), h.to_bits()]),
        _ => (String::new(), [0; 4], [w.to_bits(), h.to_bits()]),
    }
}

impl SizeForm {
    /// The selected picture's or shape's size; None when nothing that has one is selected.
    pub fn read(app: &WordApp) -> Option<SizeForm> {
        use warkah_doc::para::InlineObject;
        let (at, o) = warkah_engine::cmd::objects::selected(&app.session)?;
        let (w, h, _) = o.frame()?;
        let full = match &o {
            InlineObject::Image { media, .. } => warkah_engine::cmd::objects::original_size(&app.session, media),
            _ => None,
        };
        let original = warkah_engine::cmd::objects::cropped_original_size(&app.session, &o);
        let (crop, alt) = match &o {
            InlineObject::Image { crop, alt, .. } => (*crop, alt.clone()),
            _ => ([0.0; 4], String::new()),
        };
        let rotation = o.frame().map_or(0.0, |(_, _, f)| f.spin().deg);
        Some(SizeForm {
            page: "size",
            picture: matches!(o, InlineObject::Image { .. }),
            rotation,
            rotation_start: rotation,
            crop,
            crop_start: crop,
            alt_start: alt.clone(),
            alt,
            at,
            width: w,
            height: h,
            lock: matches!(o, InlineObject::Image { .. }),
            relative: original.is_some(),
            start: (w, h),
            original,
            uncropped: full.map(|f| (f.w, f.h)),
            pixels: full.and_then(|f| f.pixels),
            seen: seen(&o),
        })
    }

    /// Follow the selection: dialogs aren't modal, so a click on the page may pick another object,
    /// and the ribbon or the handles may crop, change or resize this one. The form then starts over
    /// on what is selected, or there is nothing to size (false: close the dialog). OK and Reset
    /// never work from numbers read from another object or an older state of this one.
    pub fn follow(&mut self, app: &WordApp) -> bool {
        match warkah_engine::cmd::objects::selected(&app.session) {
            Some((at, o)) if at == self.at && seen(&o) == self.seen => true,
            Some(_) => {
                // The page stays where the user was.
                let page = self.page;
                SizeForm::read(app).map(|f| *self = SizeForm { page: if f.picture { page } else { "size" }, ..f }).is_some()
            }
            None => false,
        }
    }

    /// What the scale counts from.
    fn base(&self) -> (f32, f32) {
        match self.original {
            Some(o) if self.relative => o,
            _ => self.start,
        }
    }

    /// The width and height as percentages of [`Self::base`].
    pub fn scale(&self) -> (f32, f32) {
        let (bw, bh) = self.base();
        (self.width / bw.max(0.01) * 100.0, self.height / bh.max(0.01) * 100.0)
    }

    /// A new width; locked, the height follows in proportion, both kept within 1–4000 pt by one
    /// factor (as `picture.size` does), so the limit never changes the shape.
    pub fn set_width(&mut self, w: f32) {
        if self.lock && self.width > 0.0 {
            (self.width, self.height) = fit_size(w, self.height * w / self.width, true);
        } else {
            self.width = fit_size(w, self.height, false).0;
        }
    }

    /// A new height; locked, the width follows (see [`Self::set_width`]).
    pub fn set_height(&mut self, h: f32) {
        if self.lock && self.height > 0.0 {
            (self.width, self.height) = fit_size(self.width * h / self.height, h, true);
        } else {
            self.height = fit_size(self.width, h, false).1;
        }
    }

    /// The width as a percentage of [`Self::base`].
    pub fn set_scale_width(&mut self, percent: f32) {
        self.set_width(self.base().0 * percent / 100.0);
    }

    /// The height as a percentage of [`Self::base`].
    pub fn set_scale_height(&mut self, percent: f32) {
        self.set_height(self.base().1 * percent / 100.0);
    }

    /// Reset: the picture's original size, less what is cropped; one past 4000 pt (a large photo)
    /// shrinks as a whole.
    pub fn reset(&mut self) {
        if let Some((w, h)) = self.original {
            (self.width, self.height) = fit_size(w, h, true);
        }
    }

    /// `picture.size` parameters: both sides, as set here.
    pub fn params(&self) -> Value {
        json!({"width": self.width, "height": self.height, "lockAspect": false})
    }

    /// One side of the crop, in percent; the two sides of an axis keep 5% of the source between
    /// them, as `picture.crop` does. What Reset and the scale count from follows.
    pub fn set_crop(&mut self, side: usize, percent: f32) {
        let Some(other) = self.crop.get(if side < 2 { side + 2 } else { side.wrapping_sub(2) }).copied() else { return };
        if let Some(c) = self.crop.get_mut(side) {
            *c = (percent / 100.0).clamp(0.0, 0.95).min((0.95 - other).max(0.0));
        }
        if let Some((w, h)) = self.uncropped {
            let part = |lo: f32, hi: f32| (1.0 - lo - hi).max(0.05);
            self.original = Some((w * part(self.crop[0], self.crop[2]), h * part(self.crop[1], self.crop[3])));
        }
    }

    /// OK: the crop, the angle, the size and the alternative text, each only if it was changed
    /// here (the size always, as before), as one undo step. False when a command refused.
    pub fn apply(&self, app: &mut WordApp) -> bool {
        let mark = app.session.undo_mark();
        let mut done = true;
        if self.picture && self.crop != self.crop_start {
            let [left, top, right, bottom] = self.crop;
            done &= run(app, "picture.crop", json!({"left": left, "top": top, "right": right, "bottom": bottom}));
        }
        if self.rotation != self.rotation_start {
            done &= run(app, "arrange.rotation", json!({"degrees": self.rotation}));
        }
        done &= run(app, "picture.size", self.params());
        if self.picture && self.alt != self.alt_start {
            done &= run(app, "picture.altText", json!({"text": self.alt}));
        }
        app.session.merge_undo_since(mark);
        done
    }
}

// ---------------------------------------------------------------------------------------------
// Format Page Numbers

/// The Format Page Numbers dialog's fields (#1113): the number format, and where numbering
/// starts — `cont` numbers on from the section before (no `w:start`), else the pages start at
/// `start`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageNumbersForm {
    /// The section the fields were read from (see [`Self::follow`]).
    pub section: usize,
    /// OOXML number format (`decimal`, `upperRoman`, …).
    pub format: String,
    pub cont: bool,
    pub start: u32,
}

impl PageNumbersForm {
    /// The section's numbering as it is at the caret.
    pub fn read(app: &WordApp) -> PageNumbersForm {
        let sp = warkah_engine::cmd::page::sect(&app.session);
        PageNumbersForm {
            section: warkah_engine::cmd::page::section_index_of_focus(&app.session),
            format: sp.page_num_format.ooxml().to_string(),
            cont: sp.page_num_start.is_none(),
            start: sp.page_num_start.unwrap_or(1).clamp(1, 100_000),
        }
    }

    /// Follow the caret: dialogs aren't modal, so a click on the page may move it to another
    /// section. The form then shows that section's numbering, so OK never writes numbers read
    /// from another one (the Size dialog follows its object the same way).
    pub fn follow(&mut self, app: &WordApp) {
        if self.section != warkah_engine::cmd::page::section_index_of_focus(&app.session) {
            *self = PageNumbersForm::read(app);
        }
    }

    /// `layout.pageNumberFormat` parameters: no `start` (null) when the pages number on from the
    /// section before.
    pub fn params(&self) -> Value {
        let start = if self.cont { Value::Null } else { json!(self.start) };
        json!({"format": self.format, "start": start})
    }
}

pub(super) fn page_numbers_ui(app: &mut WordApp, ui: &mut Ui, f: &mut PageNumbersForm) -> bool {
    f.follow(app);
    ui.add_space(4.0);
    ui.label(tl!("Number format"));
    let label = crate::dialogs_notes::FORMATS.iter().find(|(v, _)| *v == f.format.as_str()).map(|(_, l)| *l).unwrap_or_default();
    craft_ui::ComboBox::from_id_salt("pnum_format").selected_text(label).width(150.0).show_ui(ui, |ui| {
        for (v, l) in crate::dialogs_notes::FORMATS {
            ui.selectable_value(&mut f.format, v.to_string(), l);
        }
    });
    heading(ui, "Page numbering");
    ui.radio_value(&mut f.cont, true, tl!("Continue from previous section"));
    ui.horizontal(|ui| {
        ui.radio_value(&mut f.cont, false, tl!("Start at:"));
        ui.add_enabled(!f.cont, egui::DragValue::new(&mut f.start).range(1..=100_000));
    });
    let (ok, cancel) = buttons(ui, "OK", true);
    if ok {
        return run(app, "layout.pageNumberFormat", f.params());
    }
    cancel
}
