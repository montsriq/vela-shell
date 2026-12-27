//! Where the cards of the overview and their parts are.

use super::*;

pub(super) struct Layout {
    pub(super) cards: Vec<RECT>,
    pub(super) parts: Vec<(Part, RECT)>,
    pub(super) height: i32,
}

/// Places everything for a column `w` wide (logical px, from its top left corner): two columns of cards, one when narrow.
pub(super) fn layout(w: i32, rates: usize, bright: bool) -> Layout {
    let two = w >= 600;
    let half = if two { (w - GAP) / 2 } else { w };
    let at = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
    let (mut cards, mut parts) = (vec![], vec![]);
    // Display
    let iw = half - 2 * PAD;
    let display_h = 156 + GAP + 100;
    cards.push(at(0, 0, half, display_h));
    parts.push((Part::Title(0), at(PAD, 8, iw, 28)));
    parts.push(if bright { (Part::Bright, at(PAD, 60, iw, 28)) } else { (Part::Scale, at(PAD + iw / 2, 50, iw - iw / 2, 30)) });
    for k in 0..rates {
        let n = rates as i32;
        let (l, r) = (iw * k as i32 / n, iw * (k as i32 + 1) / n);
        parts.push((Part::Hz(k), at(PAD + l, 116, r - l, 30)));
    }
    parts.push((Part::Night, at(PAD, 164, iw, 34)));
    parts.push((Part::Res, at(PAD, display_h - 50, iw, 34)));
    // Sound, Power & storage
    let (x, y) = if two { (w - half, 0) } else { (0, display_h + GAP) };
    cards.push(at(x, y, half, 156));
    parts.push((Part::Title(1), at(x + PAD, y + 8, iw, 28)));
    parts.push((Part::Vol, at(x + PAD, y + 60, iw, 28)));
    parts.push((Part::Out, at(x + PAD, y + 112, iw, 30)));
    let y = y + 156 + GAP;
    cards.push(at(x, y, half, 100));
    parts.push((Part::Title(2), at(x + PAD, y + 8, iw, 28)));
    parts.push((Part::Disk, at(x + PAD, y + 36, iw, 28)));
    parts.push((Part::Power, at(x + PAD, y + 64, iw, 28)));
    // Network & devices
    let (y, iw) = (y + 100 + GAP, w - 2 * PAD);
    let (cols, extra) = if iw >= 410 { (2, 0) } else { (1, 38) };
    let tw = (iw - 10 * (cols - 1)) / cols;
    cards.push(at(0, y, w, 80 + extra));
    parts.push((Part::Title(NET_PAGE), at(PAD, y + 8, iw, 28)));
    parts.push((Part::Net, at(PAD, y + 38, tw, 32)));
    parts.push((Part::Bt, at(w - PAD - tw, y + 38 + extra, tw, 32)));
    // Windows Update
    let y = y + 80 + extra + GAP;
    let status = if extra == 0 { iw - 160 } else { iw };
    cards.push(at(0, y, w, 64 + extra));
    parts.push((Part::Title(WU_PAGE), at(PAD, y + 6, status, 28)));
    parts.push((Part::Update, at(PAD, y + 34, status, 24)));
    parts.push((Part::Check, at(w - PAD - 144, y + if extra == 0 { 16 } else { 60 }, 144, 32)));
    // Security & settings
    let y = y + 64 + extra + GAP;
    let lines = TILES.len() as i32 / cols;
    let height = 40 + lines * 52;
    cards.push(at(0, y, w, height));
    for k in 0..TILES.len() as i32 {
        parts.push((Part::Tile(k as usize), at(PAD + (k % cols) * (tw + 10), y + 34 + (k / cols) * 52, tw, 48)));
    }
    Layout { cards, parts, height: y + height }
}

/// Which of `rates` (lowest first) become buttons, as indices: all of up to four, else the current one, the lowest from
/// 60 Hz up and the highest ones. 59 beside 60 and the like count once.
pub(super) fn segments(rates: &[u32], cur: u32) -> Vec<usize> {
    let twin = |i: usize| rates.get(i + 1).is_some_and(|&n| n - rates[i] <= 1 && rates[i] != cur);
    let all: Vec<usize> = (0..rates.len()).filter(|&i| !twin(i) && (i == 0 || rates[i] - rates[i - 1] > 1 || rates[i - 1] != cur)).collect();
    if all.len() <= 4 {
        return all;
    }
    let low = all.iter().copied().find(|&i| rates[i] >= 60);
    let mut out: Vec<usize> = all.iter().copied().filter(|&i| rates[i] == cur).chain(low).chain(all.iter().rev().copied()).collect();
    let mut seen = vec![];
    out.retain(|i| !seen.contains(i) && { seen.push(*i); true });
    out.truncate(4);
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_links_have_room_for_their_icon_and_status() {
        for w in 330..=860 {
            let l = layout(w, 4, true);
            for (part, r) in l.parts {
                match part {
                    Part::Net | Part::Bt | Part::Tile(_) => assert!(r.right - r.left >= 200, "{part:?} at {w}"),
                    Part::Check => assert!((120..=160).contains(&(r.right - r.left)), "check at {w}"),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn a_wheel_target_does_not_move_hit_boxes_before_paint() {
        for dpi in [96, 120, 144, 192] {
            let p = |v| v * dpi / 96;
            let a = App { dpi, scroll: 100, home: true, ..App::default() };
            let cw = p(1000);
            let x = col(cw, dpi).0 + p(PAD + 10);
            assert_eq!(at(&a, cw, x, p(TOP + 18)).map(|(_, pt, _)| pt), Some(Part::Title(0)));
        }
    }

    #[test]
    fn parts_stay_inside_one_card_and_never_overlap_at_any_width() {
        for w in (330..=900).step_by(10) {
            for (rates, bright) in [(0, false), (1, true), (4, true)] {
                let l = layout(w, rates, bright);
                for (i, (pt, r)) in l.parts.iter().enumerate() {
                    assert!(r.right > r.left && r.bottom > r.top, "{pt:?} is empty at {w}");
                    assert_eq!(l.cards.iter().filter(|c| r.left >= c.left && r.right <= c.right && r.top >= c.top && r.bottom <= c.bottom).count(), 1, "{pt:?} at {w}");
                    for (other, o) in &l.parts[i + 1..] {
                        assert!(o.left >= r.right || o.right <= r.left || o.top >= r.bottom || o.bottom <= r.top, "{pt:?} over {other:?} at {w}");
                    }
                }
                assert!(l.cards.iter().all(|c| c.left >= 0 && c.right <= w && c.bottom <= l.height));
            }
        }
    }

    #[test]
    fn rate_buttons_keep_the_current_rate_and_the_highest() {
        let picked = |r: &[u32], cur| segments(r, cur).into_iter().map(|i| r[i]).collect::<Vec<_>>();
        assert_eq!(picked(&[60, 165], 165), [60, 165]);
        assert_eq!(picked(&[59, 60, 119, 120, 144], 144), [60, 120, 144]);
        assert_eq!(picked(&[59, 60, 120], 59), [59, 120]); // the rate in use is never hidden by its twin
        assert_eq!(picked(&[24, 50, 60, 75, 100, 120, 144, 240], 75), [60, 75, 144, 240]);
        assert_eq!(picked(&[24, 50, 60, 75, 100, 120, 144, 240], 240), [60, 120, 144, 240]);
        assert!(picked(&[], 0).is_empty());
    }
}
