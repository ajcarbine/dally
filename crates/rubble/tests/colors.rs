//! Reads the bricks' colors from the stylesheets, and checks that they can be
//! told from the board, from their numbers, and from the power-ups and bursts.

use dally_rubble::paint::Paint;

const RUBBLE: &str = include_str!("../../../web/src/games/rubble.css");
const THEMES: [(&str, &str); 5] = [
    ("dalliance", include_str!("../../../web/src/themes/dalliance.css")),
    ("amethyst", include_str!("../../../web/src/themes/amethyst.css")),
    ("ember", include_str!("../../../web/src/themes/ember.css")),
    ("ocean", include_str!("../../../web/src/themes/ocean.css")),
    ("sage", include_str!("../../../web/src/themes/sage.css")),
];

/// Red, green, and blue, in linear light.
type Color = [f64; 3];

fn hex(s: &str) -> Color {
    let part = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).expect("a hex color") as f64 / 255.0;
    [1, 3, 5].map(part).map(linear)
}
fn linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
fn encoded(v: f64) -> f64 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// What a name is set to, the first time after `from`.
fn value<'a>(css: &'a str, from: &str, name: &str) -> &'a str {
    let after = &css[css.find(from).unwrap_or_else(|| panic!("no {from}")) + from.len()..];
    let set = format!("{name}:");
    let at = after.find(&set).unwrap_or_else(|| panic!("no {name} after {from}")) + set.len();
    after[at..].split(';').next().unwrap_or("").trim()
}

fn contrast(a: Color, b: Color) -> f64 {
    let light = |[r, g, b]: Color| 0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05;
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// How different two colors look, in Oklab. Black and white are 1 apart.
fn apart(a: Color, b: Color) -> f64 {
    let lab = |[r, g, b]: Color| {
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        [
            0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
        ]
    };
    let (a, b) = (lab(a), lab(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn bricks_stand_out_in_every_theme() {
    for (theme, css) in THEMES {
        for dark in [false, true] {
            let palette = if dark { "[data-mode=\"dark\"]" } else { ":root" };
            let palette = if css.contains(palette) { palette } else { "[data-theme" };
            let color = |name: &str| hex(value(css, palette, name));
            // `--open` and `--danger`, as style.css makes them.
            let open = color(if dark { "--color-paper-warm" } else { "--color-paper" });
            let (error, red) = (color("--color-error"), hex("#e0533d"));
            let danger = [0, 1, 2].map(|i| linear((encoded(error[i]) + encoded(red[i])) / 2.0));
            let from = if dark { "[data-mode=\"dark\"] {" } else { "" };
            for paint in 1..=Paint::COUNT {
                let what = format!("color {paint} in {theme}, {}", if dark { "dark" } else { "light" });
                let rule = &RUBBLE[RUBBLE.find(from).expect("the dark colors")..];
                let rule = &rule[rule.find(&format!(".p{paint} {{")).expect("a rule")..];
                let rule = &rule[..rule.find('}').expect("its end")];
                let brick = hex(value(rule, "", "--paint"));
                let number = if rule.contains("--number: #") { hex(value(rule, "", "--number")) } else { open };
                assert!(contrast(brick, open) >= 3.0, "{what}: {:.2} on the board", contrast(brick, open));
                assert!(contrast(number, brick) >= 4.5, "{what}: {:.2} for its number", contrast(number, brick));
                assert!(apart(brick, danger) > 0.1, "{what}: {:.2} from a burst", apart(brick, danger));
                for power in 1..=5 {
                    let gem = hex(value(RUBBLE, &format!(".g{power} {{"), "--gem"));
                    assert!(apart(brick, gem) > 0.08, "{what}: {:.2} from power-up {power}", apart(brick, gem));
                }
            }
        }
    }
}
