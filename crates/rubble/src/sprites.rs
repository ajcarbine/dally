//! Small hand-drawn pictures that boards can be built around.
//!
//! A letter is a brick, and which letter says which of the picture's colors it
//! gets. `*` bursts. A brick is wider than it is tall, and so is everything here.

use crate::paint::Paint::{self, *};

pub struct Sprite {
    pub rows: &'static [&'static str],
    /// For `a`, `b`, and so on. One set is picked.
    pub paints: &'static [&'static [Paint]],
}

/// These fill a board.
pub const PICTURES: &[Sprite] = &[
    // Heart
    Sprite {
        rows: &[".aaa..aaa.", "aabbaaaaaa", "abbaaaaaaa", "aaaaaaaaaa", ".aaaaaaaa.", "..aaaaaa..", "...aaaa...", "....aa...."],
        paints: &[&[Berry, Gold], &[Plum, Berry], &[Berry, Plum]],
    },
    // Heart in a heart
    Sprite {
        rows: &[".aaa..aaa.", "aa.aaaa.aa", "a...aa...a", "a.bb..bb.a", "aa.bbbb.aa", ".aa.bb.aa.", "..aa..aa..", "....aa...."],
        paints: &[&[Berry, Gold], &[Plum, Teal], &[Indigo, Berry]],
    },
    // Flower
    Sprite {
        rows: &["...aaaa...", ".aaabbaaa.", "aaabbbbaaa", ".aaabbaaa.", "...aaaa...", "cc..cc..cc", ".cccccccc.", "....cc...."],
        paints: &[&[Berry, Gold, Moss], &[Azure, Gold, Pine], &[Plum, Gold, Moss], &[Gold, Rust, Pine]],
    },
    // Mushroom
    Sprite {
        rows: &["...aaaa...", ".aabbaaaa.", "aaaaaabbaa", "abbaaaaaaa", "aaaabbaaba", "...cccc...", "...cccc...", "..cccccc.."],
        paints: &[&[Berry, Gold, Slate], &[Plum, Teal, Slate], &[Rust, Gold, Moss]],
    },
    // Butterfly
    Sprite {
        rows: &["aaa....aaa", "abba..abba", "abbbccbbba", ".aaaccaaa.", "..bbccbb..", ".bbb..bbb.", ".bb....bb."],
        paints: &[&[Azure, Gold, Slate], &[Plum, Berry, Indigo], &[Teal, Moss, Slate], &[Rust, Gold, Slate]],
    },
    // House
    Sprite {
        rows: &["....bb..c.", "..bbbbbbc.", ".bbbbbbbb.", "bbbbbbbbbb", ".a..aa..a.", ".aaaaaaaa.", ".aaa..aaa.", ".aaa..aaa."],
        paints: &[&[Gold, Rust, Slate], &[Azure, Indigo, Rust], &[Teal, Berry, Slate]],
    },
    // Cat
    Sprite {
        rows: &["aa......aa", "aba....aba", "aaaaaaaaaa", "aa..aa..aa", "aaaaaaaaaa", ".aabbbbaa.", ".aaabbaaa.", "..aaaaaa.."],
        paints: &[&[Slate, Berry], &[Rust, Gold], &[Indigo, Teal]],
    },
    // Crown
    Sprite {
        rows: &["b...bb...b", "a...aa...a", "aa.aaaa.aa", "aaaaaaaaaa", "aabaaaabaa", "aaaaaaaaaa", "..........", "cccccccccc"],
        paints: &[&[Gold, Berry, Plum], &[Gold, Azure, Indigo]],
    },
    // Umbrella
    Sprite {
        rows: &["....cc....", "..aabbaa..", ".aabbbbaa.", "aaabbbbaaa", "a..b..b..a", "....cc....", "....cc.c..", "....cccc.."],
        paints: &[&[Berry, Gold, Slate], &[Teal, Azure, Rust], &[Plum, Teal, Slate]],
    },
    // Whale
    Sprite {
        rows: &[".b.b......", "..b....a.a", ".aaaa..aaa", "aaaaaa..a.", "a.aaaaaaa.", "aaaaaaaaa.", "cccccaaa..", ".ccccc...."],
        paints: &[&[Azure, Teal, Slate], &[Indigo, Azure, Teal]],
    },
    // Rocket
    Sprite {
        rows: &["....aa....", "...aaaa...", "...abba...", "...abba...", "..caaaac..", ".ccaaaacc.", ".c..dd..c.", "....dd...."],
        paints: &[&[Slate, Azure, Berry, Gold], &[Teal, Gold, Indigo, Rust]],
    },
    // Balloon
    Sprite {
        rows: &["..aabbaa..", ".aaabbaaa.", ".aaabbaaa.", ".aaabbaaa.", "..aabbaa..", "...a..a...", "....cc....", "....cc...."],
        paints: &[&[Berry, Gold, Rust], &[Azure, Plum, Rust], &[Moss, Gold, Rust]],
    },
    // Duck
    Sprite {
        rows: &["...aaa....", "..aa.aabb.", "..aaaaabb.", "a..aaa....", "aaaaaaaaa.", "aaaccccaa.", ".aaaaaaa..", "dd.ddd.ddd"],
        paints: &[&[Gold, Rust, Moss, Azure], &[Slate, Gold, Teal, Azure]],
    },
    // Fish
    Sprite {
        rows: &["...bbb....", "b.aaaaaa..", "bbacaaa.aa", "bbacaaaaaa", "b.aaaaaa..", "...bbb....", "..........", "dd.dd.dd.d"],
        paints: &[&[Teal, Gold, Indigo, Azure], &[Rust, Gold, Berry, Teal], &[Plum, Berry, Gold, Azure]],
    },
    // Anchor
    Sprite {
        rows: &["....bb....", "...b..b...", "....bb....", "..aaaaaa..", "....aa....", "a...aa...a", "aa..aa..aa", ".aaaaaaaa."],
        paints: &[&[Indigo, Gold], &[Slate, Teal], &[Azure, Rust]],
    },
    // Sun
    Sprite {
        rows: &["a..aaaa..a", ".a.bbbb.a.", "..bbbbbb..", "aabbccbbaa", "aabbccbbaa", "..bbbbbb..", ".a.bbbb.a.", "a..aaaa..a"],
        paints: &[&[Rust, Gold, Berry], &[Gold, Rust, Plum], &[Berry, Gold, Rust]],
    },
];

/// 6 wide.
pub const BOATS: &[&[&str]] = &[
    &["..a...", "..ab..", ".aabb.", "aaabbb", "..c...", "cccccc", ".cccc."],
    &["...b..", "...bb.", "...bbb", "...c..", "cccccc", ".cccc."],
    &["..b...", "..bb..", ".aaaa.", "cccccc", ".cccc."],
];

/// The sun or the moon.
pub const SKY: &[&[&str]] = &[&[".aa.", "aaaa", ".aa."], &["aaa", "aaa"], &["aa.", ".aa", ".aa", "aa."]];
pub const CLOUDS: &[&[&str]] = &[&[".aa.", "aaaa"], &["aa.", "aaa"]];
