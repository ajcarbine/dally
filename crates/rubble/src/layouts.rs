//! The boards drawn by hand, and the patterns that go above any board, as data. To
//! add one, add it to its list.
//!
//! Each line is a row of 10 bricks from the top down. Rows left out are empty.
//! No row past the ninth, so the bricks have room to come down.
//!
//! - `.` is a gap.
//! - `1` to `3` is a brick that takes that many hits.
//! - `*` bursts when it breaks, and hits the bricks around it.
//! - `#` is solid: it can't be broken, and doesn't have to be. Don't shut any
//!   other brick in behind these.
//! - `~` slides along its row, and `=` does too but takes two hits. Leave room.
//!
//! Which bricks hold power-ups isn't part of a layout.

pub const LAYOUTS: &[&[&str]] = &[
    // Wall
    &["", "", "2222222222", "1111111111", "1111111111", "1111111111", "1111111111"],
    // Pyramid
    &["", "....33....", "...2222...", "..111111..", ".11111111.", "1111111111"],
    // Checkers
    &["", "2.2.2.2.2.", ".1.1.1.1.1", "1.1.1.1.1.", ".1.1.1.1.1", "1.1.1.1.1.", ".1.1.1.1.1", "2.2.2.2.2."],
    // Towers
    &["", "22..22..22", "11..11..11", "11..11..11", "11..11..11", "11..11..11", "11..11..11", "22..22..22"],
    // Diamond
    &["", "....11....", "...1221...", "..123321..", ".12333321.", "..123321..", "...1221...", "....11...."],
    // Vault: the way in is through the top
    &["", "", "11......11", "2.111111.2", "2.111111.2", "2.111111.2", "2........2", "2222222222"],
    // Stairs
    &["", "11........", "1111......", "2211111...", "..2211111.", "....221111", "......2211", "........22"],
    // Arch
    &["", ".22222222.", "2211111122", "2211111122", "221....122", "221....122", "221....122"],
    // Stripes
    &["", "1111111111", "", "2222222222", "", "1111111111", "", "1111111111"],
    // Hourglass
    &["", "3111111113", ".21111112.", "..211112..", "...2112...", "..211112..", ".21111112.", "3111111113"],
    // Waves
    &["", ".11...11..", "1111.1111.", "11.111.111", "2...1...22", ".11...11..", "1111.1111.", "11.111.111"],
    // Window
    &["", "2222222222", "2..1111..2", "2..1111..2", "2222222222", "2..1111..2", "2..1111..2", "2222222222"],
    // Fuse: one burst sets off the next
    &["", "2111111112", "1*1*11*1*1", "1111**1111", "1*1*11*1*1", "2111111112"],
    // Shelves
    &["", "1111111111", "1111111111", "##......##", "1111111111", "1111111111", "...####...", "1111111111"],
    // Shuttles
    &["", "2222222222", "..~....~..", "1111111111", "....=.....", "1111111111", "..~....~.."],
    // Fort: solid corners, with something to set off inside
    &["", "#22222222#", "2........2", "2..1**1..2", "2..1**1..2", "2........2", "#22.22.22#"],
    // Gates
    &["", "1111111111", "11*1111*11", "1111111111", "#.##..##.#", "..~.......", "1111111111"],
    // Comet
    &["", ".......11.", "1.1.1.1**1", ".1.1.11**1", "1.1.1.1111", "......~...", "#...##...#"],
];

/// Patterns for the hidden rows, four at most. A letter is a part, and each part
/// has a color. `*` bursts. No row is empty, so it's clear that more are coming.
pub const FRIEZES: &[&[&str]] = &[
    // Garland
    &["aaaaaaaaaa", "bb..bb..bb", ".b..bb..b.", "....cc...."],
    // Peaks
    &["..a....a..", ".aba..aba.", "aabaaaabaa", "bbbbbbbbbb"],
    // Battlements
    &["aa..aa..aa", "aa..aa..aa", "bbbbbbbbbb", "b.b.bb.b.b"],
    // Checkers
    &["a.a.aa.a.a", ".b.b..b.b.", "a.a.aa.a.a", ".b.b..b.b."],
    // Curtains
    &["aaaa..aaaa", "bbb....bbb", "aa......aa", "b........b"],
    // Steps
    &["....aa....", "...bbbb...", "..aaaaaa..", ".bbbbbbbb."],
    // Lanterns
    &[".aa.**.aa.", "aabb..bbaa", ".aa.bb.aa.", "....bb...."],
    // Columns
    &["aaaaaaaaaa", ".b..bb..b.", ".b..bb..b.", "ccc.cc.ccc"],
    // Zigzag
    &["a...aa...a", "ba.abba.ab", ".bab..bab.", "..b....b.."],
    // Bunting
    &["cccccccccc", "aab.aa.baa", ".a..aa..a."],
    // Rings
    &["aaaa..aaaa", "a.*a..a*.a", "aaaa..aaaa"],
    // Swell
    &[".aaa..aaa.", "aa.aaaa.aa", "b...bb...b", "bb.bbbb.bb"],
];
