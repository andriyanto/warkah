//! The Bullet Library's tiles: each bullet drawn as a shape (the owner's design), so that a
//! tile shows its bullet whatever glyphs the interface font has (it has no ➢, ☑ or ◉).
//! Original artwork, drawn in code, in the line colour. `bullet.<character>`.

use super::Pen;

/// A 16-unit square's coordinates in the set's 20.
const K: f32 = 1.25;

/// A five-pointed star's ten corners, on the 16-unit square.
const STAR: [(f32, f32); 10] =
    [(8.0, 2.8), (9.5, 6.3), (13.3, 6.6), (10.4, 9.1), (11.3, 12.8), (8.0, 10.8), (4.7, 12.8), (5.6, 9.1), (2.7, 6.6), (6.5, 6.3)];

pub(super) fn paint(pen: &Pen, name: &str) -> bool {
    let Some(bullet) = name.strip_prefix("bullet.").and_then(|b| b.chars().next()) else { return false };
    let c = pen.c;
    let s = |pts: &[(f32, f32)]| pts.iter().map(|&(x, y)| (x * K, y * K)).collect::<Vec<_>>();
    let line = |pts: &[(f32, f32)]| pen.line(&s(pts));
    let fill = |pts: &[(f32, f32)]| pen.fill(&s(pts), c);
    match bullet {
        '•' => pen.fcircle(8.0 * K, 8.0 * K, 2.4 * K, c),
        '○' => pen.circle(8.0 * K, 8.0 * K, 3.2 * K, c),
        '▪' => pen.frect(6.0 * K, 6.0 * K, 10.0 * K, 10.0 * K, c),
        '◆' => fill(&[(8.0, 3.5), (12.5, 8.0), (8.0, 12.5), (3.5, 8.0)]),
        '➢' => {
            fill(&[(4.0, 4.0), (12.0, 8.0), (6.5, 8.0)]);
            fill(&[(6.5, 8.0), (12.0, 8.0), (4.0, 12.0)]);
        }
        '✓' => line(&[(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)]),
        '–' => line(&[(4.0, 8.0), (12.0, 8.0)]),
        '●' => pen.fcircle(8.0 * K, 8.0 * K, 4.2 * K, c),
        '◇' => pen.closed(&s(&[(8.0, 3.5), (12.5, 8.0), (8.0, 12.5), (3.5, 8.0)]), c),
        '□' => pen.rect(4.0 * K, 4.0 * K, 12.0 * K, 12.0 * K, c),
        '■' => pen.frect(4.0 * K, 4.0 * K, 12.0 * K, 12.0 * K, c),
        '►' => fill(&[(5.5, 4.0), (11.5, 8.0), (5.5, 12.0)]),
        '→' => {
            line(&[(3.0, 8.0), (12.5, 8.0)]);
            line(&[(9.2, 4.7), (12.5, 8.0), (9.2, 11.3)]);
        }
        // A star is not convex: it is filled as a fan of triangles from its middle.
        '★' => {
            for i in 0..STAR.len() {
                if let (Some(a), Some(b)) = (STAR.get(i), STAR.get((i + 1) % STAR.len())) {
                    fill(&[(8.0, 8.2), *a, *b]);
                }
            }
        }
        '☑' => {
            pen.rect(3.5 * K, 3.5 * K, 12.5 * K, 12.5 * K, c);
            line(&[(5.5, 8.3), (7.3, 10.0), (10.7, 6.0)]);
        }
        '✗' => {
            line(&[(4.2, 4.2), (11.8, 11.8)]);
            line(&[(11.8, 4.2), (4.2, 11.8)]);
        }
        '+' => {
            line(&[(8.0, 3.5), (8.0, 12.5)]);
            line(&[(3.5, 8.0), (12.5, 8.0)]);
        }
        '◉' => {
            pen.circle(8.0 * K, 8.0 * K, 4.6 * K, c);
            pen.fcircle(8.0 * K, 8.0 * K, 2.4 * K, c);
        }
        '»' => {
            line(&[(4.0, 4.5), (7.5, 8.0), (4.0, 11.5)]);
            line(&[(8.5, 4.5), (12.0, 8.0), (8.5, 11.5)]);
        }
        '☆' => pen.closed(&s(&STAR), c),
        '›' => line(&[(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]),
        _ => return false,
    }
    true
}
