//! How long a document full of large photographs takes to draw, the way scrolling asks for it:
//! every page once on the way down, then every page again on the way back.
//!
//! The timing is a measurement, not a pass mark, so the test that prints it is ignored:
//! `cargo test -p warkah-render --release photo_scroll -- --ignored --nocapture`.

use super::*;

/// A `w` × `h` JPEG that is not flat (a flat one decodes far faster than a photograph), different
/// for each `seed` so the document keeps every one.
pub(super) fn photo(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let n = (state >> 27) as u8;
        image::Rgb([(x / 16) as u8 ^ n, (y / 16) as u8 ^ (n >> 1), ((x + y + seed) / 24) as u8])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&img).unwrap();
    out
}

/// A document of `n` photographs, each `w` × `h` pixels and shown 450 points wide, two a page.
pub(super) fn album(n: u32, w: u32, h: u32) -> Document {
    let mut d = Document::from_text("");
    for i in 0..n {
        let media = d.add_media(photo(w, h, i), "jpg");
        let obj = warkah_doc::para::InlineObject::Image {
            media,
            w: 450.0,
            h: 450.0 * h as f32 / w as f32,
            alt: String::new(),
            float: Default::default(),
            crop: [0.0; 4],
            fx: Default::default(),
            ole: None,
        };
        let mut p = warkah_doc::Paragraph::new();
        p.insert_object(0, obj, &Default::default()).unwrap();
        d.body.push(warkah_doc::para_block(p));
    }
    d
}

#[test]
#[ignore = "a measurement: run it by name with --ignored --nocapture"]
fn photo_scroll_timing() {
    let d = album(12, 4000, 3000);
    let l = layout(&d, &mut LayoutCache::new(), &LayoutOptions::default());
    let opts = RenderOptions::default();
    for pass in ["down", "back up", "down again"] {
        let t = std::time::Instant::now();
        let mut slowest = std::time::Duration::ZERO;
        for page in &l.pages {
            let p = std::time::Instant::now();
            let img = render_page(&d, page, 2.0, &opts);
            assert!(img.width > 0);
            slowest = slowest.max(p.elapsed());
        }
        println!("{pass}: {} pages in {:?}, slowest page {:?}", l.pages.len(), t.elapsed(), slowest);
    }
}

/// A document with one picture of `bytes`, shown `w` × `h` points and cropped by `crop`.
fn one_picture(bytes: Vec<u8>, ext: &str, w: f32, h: f32, crop: [f32; 4]) -> (Document, String) {
    let mut d = Document::from_text("");
    let media = d.add_media(bytes, ext);
    let obj = warkah_doc::para::InlineObject::Image {
        media: media.clone(),
        w,
        h,
        alt: String::new(),
        float: Default::default(),
        crop,
        fx: Default::default(),
        ole: None,
    };
    let mut p = warkah_doc::Paragraph::new();
    p.insert_object(0, obj, &Default::default()).unwrap();
    d.body.push(warkah_doc::para_block(p));
    (d, media)
}

#[test]
fn the_step_is_the_largest_that_keeps_a_pixel_for_every_pixel_shown() {
    use super::media::step_for;
    assert_eq!(step_for((4000, 3000), (900.0, 675.0)), 4);
    assert_eq!(step_for((4000, 3000), (1001.0, 750.0)), 2, "a quarter would be 1000 wide, fewer than shown");
    assert_eq!(step_for((4000, 3000), (4000.0, 3000.0)), 1);
    assert_eq!(step_for((4000, 3000), (9000.0, 6750.0)), 1, "a picture shown larger than it is stays whole");
    assert_eq!(step_for((4000, 3000), (10.0, 10.0)), 16, "and the step has a limit");
    assert_eq!(step_for((4000, 300), (500.0, 290.0)), 1, "the tighter side decides");
    for bad in [(f64::NAN, 10.0), (10.0, f64::INFINITY), (0.0, 10.0), (-4.0, 10.0)] {
        assert_eq!(step_for((4000, 3000), bad), 1);
    }
}

#[test]
fn a_photograph_shown_small_is_kept_small_and_decoded_once() {
    let (d, media) = one_picture(photo(1600, 1200, 77), "jpg", 200.0, 150.0, [0.0; 4]);
    let l = layout(&d, &mut LayoutCache::new(), &LayoutOptions::default());
    let opts = RenderOptions::default();
    // 200 points at scale 2 are 400 pixels: a quarter of the picture's 1600.
    let first = render_page(&d, &l.pages[0], 2.0, &opts);
    assert_eq!(super::media::kept_widths(&d, &media), [400], "kept at the size shown, not at 1600");
    let again = render_page(&d, &l.pages[0], 2.0, &opts);
    assert_eq!(first.pixels, again.pixels, "and the kept copy draws the same page");
    // Zoomed in, a finer copy is decoded and kept beside it; zoomed back out, the finer one serves.
    render_page(&d, &l.pages[0], 3.0, &opts);
    assert_eq!(super::media::kept_widths(&d, &media), [800, 400]);
    render_page(&d, &l.pages[0], 16.0, &opts);
    assert_eq!(super::media::kept_widths(&d, &media), [1600, 800, 400], "past its own size the picture is kept whole");
}

/// The red left half and blue right half of a picture meet at the same place on the page whether
/// it is drawn from the whole picture or from a reduced copy, cropped or not.
#[test]
fn a_reduced_copy_lands_where_the_whole_picture_does() {
    let mut png = Vec::new();
    image::RgbaImage::from_fn(1600, 400, |x, _| if x < 800 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) })
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    for crop in [[0.0; 4], [0.25, 0.0, 0.0, 0.0]] {
        let (d, media) = one_picture(png.clone(), "png", 200.0, 50.0, crop);
        let l = layout(&d, &mut LayoutCache::new(), &LayoutOptions::default());
        let img = render_page(&d, &l.pages[0], 2.0, &RenderOptions::default());
        assert!(super::media::kept_widths(&d, &media).iter().all(|w| *w < 1600), "drawn from a reduced copy");
        let row = img.pixels.chunks(img.width as usize * 4).find(|r| r.as_chunks::<4>().0.iter().any(|p| p[0] > 200 && p[2] < 50)).unwrap();
        let px = row.as_chunks::<4>().0;
        let red = px.iter().filter(|p| p[0] > 200 && p[2] < 50).count() as f32;
        let blue = px.iter().filter(|p| p[2] > 200 && p[0] < 50).count() as f32;
        // Uncropped the halves are equal; with the left quarter cropped away, red is a third.
        let share = if crop[0] > 0.0 { 1.0 / 3.0 } else { 0.5 };
        assert!((red + blue - 400.0).abs() <= 2.0, "{red} + {blue}");
        assert!((red / (red + blue) - share).abs() < 0.01, "{red} of {}", red + blue);
    }
}

#[test]
fn a_full_cache_lets_go_of_what_was_used_longest_ago() {
    let mut c: super::MediaCache<u32> = super::MediaCache { map: HashMap::new(), bytes: 0 };
    let src = Arc::new(vec![0u8]);
    let third = super::CACHE_BYTES / 3;
    c.insert("a", &src, 1, third);
    c.insert("b", &src, 2, third);
    c.insert("c", &src, 3, third);
    assert_eq!(c.get("a", &src), Some(1), "asked for again, so no longer the oldest");
    c.insert("d", &src, 4, third);
    assert_eq!(c.get("b", &src), None, "the one used longest ago made room");
    assert_eq!((c.get("a", &src), c.get("c", &src), c.get("d", &src)), (Some(1), Some(3), Some(4)), "and the others stayed");
    assert!(c.bytes <= super::CACHE_BYTES);
}

#[test]
fn shrinking_by_a_step_averages_whole_blocks() {
    let p = |v: u8| vello_cpu::color::PremulRgba8 { r: v, g: v, b: v, a: 255 };
    let pm = Pixmap::from_parts(vec![p(0), p(100), p(200), p(40), p(90)], 5, 1);
    let out = super::media::shrink_by(&pm, 2).unwrap();
    assert_eq!(out.data().iter().map(|q| q.r).collect::<Vec<_>>(), [50, 120, 90], "the last block is what is left");
    assert!(super::media::shrink_by(&pm, 1).is_none());
}
