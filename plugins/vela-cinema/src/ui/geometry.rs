use windows_sys::Win32::Foundation::RECT;

pub(super) struct Geometry {
    pub top: i32,
    pub back: RECT,
    pub refresh: RECT,
    pub track: RECT,
    pub tabs: [RECT; 3],
    pub shield: RECT,
    pub status: Option<RECT>,
    pub retry: RECT,
}

pub(super) fn scale(n: i32, dpi: i32) -> i32 {
    (n * dpi + 48) / 96
}

impl Geometry {
    pub fn new(width: i32, height: i32, dpi: i32) -> Self {
        let px = |n| scale(n, dpi);
        let row = |x, w| RECT { left: x, right: x + px(w), top: px(8), bottom: px(44) };
        let top = px(52);
        let track = row(((width - px(264)) / 2).max(px(92)), 264);
        // Округляем границы, а не размеры ячеек, чтобы не копить ошибку на дробном масштабе.
        let tabs = [3, 90, 177].map(|x| RECT {
            left: track.left + px(x), right: track.left + px(x + 84), top: px(11), bottom: px(41),
        });
        let status = (track.right + px(8) <= width - px(144)).then(|| row(width - px(116), 104));
        let shield = match status {
            Some(r) => row(r.left - px(28), 26),
            None => row(width - px(46), 36),
        };
        let y = (height + top) / 2;
        let retry = RECT { left: width / 2 - px(65), right: width / 2 + px(65), top: y + px(45), bottom: y + px(81) };
        Self { top, back: row(px(10), 36), refresh: row(px(48), 36), track, tabs, shield, status, retry }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_and_wide_windows_keep_all_controls_at_each_scale() {
        for dpi in [96, 120, 144, 168, 192] {
            let px = |n| (n * dpi + 48) / 96;
            // Проверяем и клиентскую область с вычетом рамки и заголовка.
            for (w, h) in [(424, 281), (440, 320), (1144, 721), (1160, 760)] {
                let g = Geometry::new(px(w), px(h), dpi);
                assert!(g.back.right < g.refresh.left && g.refresh.right < g.track.left);
                assert!(g.track.right < g.shield.left && g.shield.right <= px(w));
                assert_eq!(g.status.is_some(), w > 440);
                if let Some(status) = g.status {
                    assert!(g.shield.right <= status.left && status.right < px(w));
                    assert!((g.track.left + g.track.right - px(w)).abs() <= 1);
                }
                assert!(g.track.top > 0 && g.track.bottom < g.top);
                assert!(g.retry.top > g.top && g.retry.bottom < px(h));
                assert!((g.retry.left + g.retry.right - px(w)).abs() <= 1);
                for cell in g.tabs {
                    assert!(cell.left > g.track.left && cell.right < g.track.right);
                    assert!(cell.top > g.track.top && cell.bottom < g.track.bottom);
                    assert!((cell.right - cell.left - px(84)).abs() <= 1);
                }
                assert!(g.tabs.windows(2).all(|pair| pair[0].right < pair[1].left));
            }
        }
    }

    #[test]
    fn status_never_pushes_tabs_sideways_during_resize() {
        for width in 424..=900 {
            let g = Geometry::new(width, 320, 96);
            assert!(g.track.right + 8 <= g.shield.left);
            if width >= 448 { assert!((g.track.left + g.track.right - width).abs() <= 1); }
        }
    }
}
