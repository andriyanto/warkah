//! About › Dukungan (Help › Dukungan): how to support Warkah's development. Warkah is free; a
//! contribution is voluntary and goes to its developer by the QRIS code he supplied (since 29
//! December 2026 the only way: the GoPay and DANA numbers were taken off at his request). The
//! page also says where suggestions go: his WhatsApp number. The text is the owner's, in
//! Indonesian (QRIS is Indonesian); it is his to change.
//!
//! The Microsoft Store's copy shows the same page, in Help and in About, at the owner's decision
//! of 1 January 2027. It was hidden there from 29 December 2026, because the Store's policy
//! 10.8.2 (version 7.20) takes voluntary donations "through the Microsoft payment request API or
//! a secure third-party purchase API" and a QRIS code is a code to scan with one's own payment
//! app, not an API the program calls. Whether the Store accepts it is the Store's to say: if a
//! submission is refused over it, this is the page it means. Nothing is given in return for a
//! contribution, which is what keeps it out of the in-product purchase rule (10.8.1).

use egui::{RichText, Ui};

/// The WhatsApp number suggestions and feedback go to.
pub const FEEDBACK_WHATSAPP: &str = "085110534589";
/// Where the owner publishes what was contributed and what was set aside for education.
pub const REPORT_URL: &str = "https://github.com/andriyanto/warkah/blob/main/docs/laporan-dukungan.md";
/// The owner's word of thanks on the notice that a newer version is out
/// (`crate::updates_ui`).
pub const UPDATE_THANKS: &str = "Terima kasih atas kepercayaan Anda terhadap Warkah. Kami sangat mengharapkan dukungan Anda.";
/// The name the QRIS code pays to, as a payment app shows it before the person confirms.
pub const QRIS_NAME: &str = "DeveloperWarkah";
/// How many squares the QRIS code has on a side.
pub const QRIS_SIDE: usize = 53;
/// The owner's QRIS code, a row of squares in each number: the leftmost square is the highest
/// of the row's [`QRIS_SIDE`] bits, and a set bit is a dark square. Read from the code he supplied
/// on 27 December 2026; the Windows installer's last page draws the same squares
/// (`packaging/windows/art/exit.svg`), and a test in `apps/warkah` keeps the two the same.
pub const QRIS: [u64; QRIS_SIDE] = [
    0x1fcb185149b47f,
    0x105c37caa52e41,
    0x174b98726a125d,
    0x17571c146b655d,
    0x1749e6bff2ac5d,
    0x105835110e2c41,
    0x1fd5555555557f,
    0x0007a7f17a4500,
    0x1f77079fc988aa,
    0x1e0da87b780e89,
    0x0cf7892487757e,
    0x11a6aa127053a3,
    0x1660959cc3af5e,
    0x1cbc2075e1a411,
    0x16e3ecba063812,
    0x100066f37ae921,
    0x19cee7ae4949dc,
    0x103c18515aa489,
    0x09f27a2ca5805e,
    0x172e9011f89222,
    0x06da9cbd4f2f1e,
    0x11912e59c30421,
    0x07451ea603c89a,
    0x018d89907aaae3,
    0x09f70f9f09c1fe,
    0x191aa4514bbd19,
    0x135f8495a4975a,
    0x11132c11709d12,
    0x1df70cbfc7affe,
    0x1907ce7cd02411,
    0x0c44dc0b2febb2,
    0x169542407ea651,
    0x187fe781c9c0ee,
    0x0f04187f598c51,
    0x1353360184a416,
    0x078890baba5592,
    0x0eed0f8103a9ae,
    0x0a1cc47ec33491,
    0x08fc169217c9ba,
    0x16a180b87aa653,
    0x105b0c82c9cc2e,
    0x103ba67f6b0e15,
    0x1bf7c311a5d592,
    0x0c3bec92d81643,
    0x024a8f9fafa5ff,
    0x00178c71611511,
    0x1fd074350feb52,
    0x10471051fa2912,
    0x1750279f8d01fe,
    0x175054737b1fa6,
    0x175af4be85f491,
    0x105c18ab5d9683,
    0x1fd5b79667aa5e,
];

/// Whether the square in row `y`, column `x` of the QRIS code is dark. Outside the code: light.
pub fn qris_dark(x: usize, y: usize) -> bool {
    x < QRIS_SIDE && QRIS.get(y).is_some_and(|row| row >> (QRIS_SIDE - 1 - x) & 1 == 1)
}

/// The QRIS code on a white card, each square `unit` points wide, with the four light squares
/// around it a reader needs.
fn qris_ui(ui: &mut Ui, unit: f32) {
    const QUIET: usize = 4;
    let side = (QRIS_SIDE + 2 * QUIET) as f32 * unit;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, crate::i18n::fmt(tl!("Kode QRIS a.n. {name}"), &[("name", QRIS_NAME)])));
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, egui::Color32::WHITE);
    let origin = rect.min + egui::vec2(QUIET as f32 * unit, QUIET as f32 * unit);
    for y in 0..QRIS_SIDE {
        let mut x = 0;
        while x < QRIS_SIDE {
            if !qris_dark(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while qris_dark(x, y) {
                x += 1;
            }
            let min = origin + egui::vec2(start as f32 * unit, y as f32 * unit);
            painter.rect_filled(egui::Rect::from_min_size(min, egui::vec2((x - start) as f32 * unit, unit)), 0.0, egui::Color32::BLACK);
        }
    }
}

/// The page: what a contribution is for, the QRIS code with the name it pays to, what the owner
/// commits to do with what is given, a link to his account of it, and the WhatsApp number for
/// suggestions, with a button that copies it.
pub(crate) fn support_ui(ui: &mut Ui) {
    ui.label(RichText::new(tl!("Dukung pengembangan Warkah")).font(crate::theme::semibold(18.0)));
    ui.add_space(4.0);
    ui.label(tl!("Warkah gratis digunakan. Jika bermanfaat, Anda dapat mendukung pengembangnya secara sukarela."));
    ui.add_space(8.0);
    // The code is drawn whole squares wide, so a camera reads sharp edges.
    ui.label(crate::i18n::fmt(tl!("Pindai kode QRIS ini, a.n. {name}:"), &[("name", QRIS_NAME)]));
    ui.add_space(4.0);
    qris_ui(ui, 3.0);
    ui.add_space(8.0);
    ui.label(tl!("Dalam rangka memajukan pendidikan, Developer Warkah berkomitmen menyisihkan 40% dari setiap dukungan yang diterima untuk kemajuan pendidikan, berupa beasiswa, sarana pendukung pendidikan, dan lainnya. Laporan dukungan yang terkumpul dan penyalurannya diterbitkan secara berkala di halaman GitHub Warkah."));
    ui.hyperlink_to(tl!("Laporan dukungan"), REPORT_URL);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(tl!("Saran dan masukan dapat disampaikan melalui WhatsApp ke nomor"));
        ui.label(RichText::new(FEEDBACK_WHATSAPP).monospace().strong());
        let copy = ui.button(tl!("Salin")).on_hover_text(tl!("Salin nomor WhatsApp"));
        copy.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Salin nomor WhatsApp")));
        if copy.clicked() {
            ui.ctx().copy_text(FEEDBACK_WHATSAPP.to_string());
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new(tl!("Terima kasih atas dukungan Anda.")).weak());
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    /// The page says what the owner asked it to say: the QRIS code and no e-wallet, and the
    /// WhatsApp number for suggestions, which Salin puts on the clipboard.
    #[test]
    fn the_page_shows_the_qris_code_and_the_feedback_number() {
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(600.0, 640.0))
            .with_context_setup(|ctx| ctx.set_fonts(crate::theme::font_definitions(false, false)))
            .build_ui(super::support_ui);
        h.run_steps(2);
        for text in [
            "Dukung pengembangan Warkah",
            "Warkah gratis digunakan. Jika bermanfaat, Anda dapat mendukung pengembangnya secara sukarela.",
            "Pindai kode QRIS ini, a.n. DeveloperWarkah:",
            "Kode QRIS a.n. DeveloperWarkah",
            "Dalam rangka memajukan pendidikan, Developer Warkah berkomitmen menyisihkan 40% dari setiap dukungan yang diterima untuk kemajuan pendidikan, berupa beasiswa, sarana pendukung pendidikan, dan lainnya. Laporan dukungan yang terkumpul dan penyalurannya diterbitkan secara berkala di halaman GitHub Warkah.",
            "Laporan dukungan",
            "Saran dan masukan dapat disampaikan melalui WhatsApp ke nomor",
        ] {
            assert!(h.query_by_label(text).is_some(), "{text}");
        }
        for gone in ["GoPay:", "DANA:", "a.n. Andri Yanto"] {
            assert!(h.query_by_label(gone).is_none(), "{gone} is no longer asked for");
        }
        assert_eq!(h.query_all_by_label("085110534589").count(), 1);
        h.get_by_label("Salin nomor WhatsApp").click();
        let mut copied = false;
        for _ in 0..3 {
            h.step();
            copied |= h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t == "085110534589"));
        }
        assert!(copied, "the number is copied");
    }

    /// The link to the owner's account names a page this repository has, and the word of thanks
    /// on the update notice is the owner's.
    #[test]
    fn the_report_link_names_a_page_of_this_repository() {
        let path = super::REPORT_URL.strip_prefix(&format!("{}/blob/main/", crate::REPO_URL)).expect("a page of this repository");
        let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
        let text = std::fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
        assert!(text.contains("40%"), "the page states the pledge");
        assert_eq!(super::UPDATE_THANKS, "Terima kasih atas kepercayaan Anda terhadap Warkah. Kami sangat mengharapkan dukungan Anda.");
    }

    /// Where a contribution goes is the owner's alone to change. This pins every part of it: a
    /// change to the feedback number, a name or one square of the QRIS code fails here, so it cannot
    /// pass unnoticed in a pull request. Whoever changes it on purpose (the owner, with a new
    /// number or code) changes the expected values below in the same change, and says so.
    #[test]
    fn where_a_contribution_goes_is_pinned() {
        use super::{FEEDBACK_WHATSAPP, QRIS, QRIS_NAME};
        const ASK: &str = "the support address changed: only the owner changes it, on purpose, and the pull request must say so";
        assert_eq!(FEEDBACK_WHATSAPP, "085110534589", "{ASK}");
        assert_eq!(QRIS_NAME, "DeveloperWarkah", "{ASK}");
        // FNV-1a over the rows, eight bytes each, lowest first.
        let mut print = 0xcbf2_9ce4_8422_2325_u64;
        for byte in QRIS.iter().flat_map(|row| row.to_le_bytes()) {
            print = (print ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        assert_eq!(print, 0xb0bf_69d0_5769_9437, "{ASK}");
    }

    /// The QRIS code is a code a reader can find: its three corner marks are where they belong,
    /// and nothing is dark outside its squares.
    #[test]
    fn the_qris_code_has_its_corner_marks() {
        use super::{QRIS, QRIS_SIDE, qris_dark};
        let mark = |x0: usize, y0: usize| {
            (0..7).all(|i| {
                (0..7).all(|j| {
                    let ring = i == 0 || i == 6 || j == 0 || j == 6;
                    let core = (2..=4).contains(&i) && (2..=4).contains(&j);
                    qris_dark(x0 + i, y0 + j) == (ring || core)
                })
            })
        };
        assert!(mark(0, 0) && mark(QRIS_SIDE - 7, 0) && mark(0, QRIS_SIDE - 7), "the three corner marks");
        assert!(QRIS.iter().all(|row| row >> QRIS_SIDE == 0), "no row is wider than the code");
        assert!(!qris_dark(QRIS_SIDE, 0) && !qris_dark(0, QRIS_SIDE), "outside is light");
    }

    /// Help › Dukungan and `ui.dialog {"name": "support"}` open About on its Dukungan tab, the
    /// fifth; the tab is there beside the others.
    #[test]
    fn help_support_opens_the_about_dialog_on_its_tab() {
        let mut a = crate::WordApp::new(warkah_engine::Session::new(warkah_doc::Document::new()), Default::default());
        a.run("ui.dialog", serde_json::json!({"name": "support"})).unwrap();
        assert!(matches!(a.dialog, Some(crate::dialogs::Dialog::About { tab: 4 })), "{:?}", a.dialog.as_ref().map(crate::dialogs::Dialog::name));
        a.ui.language = "en".into();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Dukung pengembangan Warkah").is_some(), "the page shows");
        assert!(h.query_all_by_label("Dukungan").next().is_some(), "the tab is there");
        assert!(h.query_by_label("Contributors").is_some(), "beside the other tabs");
    }

    /// The texts drawn in the last frame (a ribbon button's label is drawn, not a widget).
    fn drawn(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(all) => all.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        out
    }

    /// Every copy, the Microsoft Store's too, has the Dukungan button in Help and the tab in
    /// About, and asking for the page by name opens it (the Store's copy had neither from 29
    /// December 2026 to 1 January 2027).
    #[test]
    fn the_store_copy_has_the_support_page_too() {
        for store in [false, true] {
            let mut a = crate::WordApp::new(warkah_engine::Session::new(warkah_doc::Document::new()), Default::default());
            if store {
                a.set_store_page("https://apps.microsoft.com/detail/9PJCKBZF2HKK");
            }
            a.ui.language = "en".into();
            a.run("ui.tab", serde_json::json!({"tab": "Help"})).unwrap();
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
                |ui, app: &mut crate::WordApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                a,
            );
            h.run_steps(4);
            let help = drawn(&h.output().shapes);
            assert!(help.iter().any(|t| t == "Tutorial"), "the Help tab shows: {help:?}");
            assert_eq!(help.iter().filter(|t| *t == "Dukungan").count(), 1, "the button, store: {store}");
            h.state_mut().run("ui.dialog", serde_json::json!({"name": "support"})).unwrap();
            h.run_steps(4);
            assert!(h.query_by_label("Contributors").is_some(), "About is open");
            assert!(h.query_by_label("Dukung pengembangan Warkah").is_some(), "the page, store: {store}");
            assert_eq!(h.query_all_by_label("Dukungan").count(), 1, "the tab, store: {store}");
            assert_eq!(h.query_all_by_label("085110534589").count(), 1, "store: {store}");
        }
    }
}
