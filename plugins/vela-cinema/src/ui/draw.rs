use super::*;
use smooth_compose::Gfx;
use smooth_shapes::color::rgb;
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::System::WinRT::*;

thread_local! {
    static DEVICE: RefCell<Option<Rc<Gfx>>> = const { RefCell::new(None) };
}

// Одна очередь и один кеш шрифтов на всё окно, включая время запуска WebView2.
pub fn with_device(run: impl FnOnce() -> webview2_com::Result<()>) -> webview2_com::Result<()> {
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let font = style::ui_face();
    if font != "Segoe UI Variable Text" { gfx.shared.set_family(font); }
    DEVICE.set(Some(gfx));
    let result = run();
    DEVICE.take();
    result
}

pub(super) fn color(bgr: u32) -> Color {
    rgb(bgr.swap_bytes() >> 8)
}

pub(super) fn caption(p: &Painter, area: Rect, text: &str, size: f32, weight: u16, color: Color) {
    p.text(text, area, TextStyle { size, weight, align: Align::Center, color, wrap: false });
}

pub(super) fn bounds(r: RECT, scale: f32) -> Rect {
    rect(r.left as f32 / scale, r.top as f32 / scale, (r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale)
}

// Direct2D рисует только изменившийся элемент. Win32 копирует готовые пиксели 1:1 в HDC.
pub(super) fn paint(dc: HDC, area: RECT, dpi: i32, draw: impl Fn(&Painter)) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    if w <= 0 || h <= 0 { return; }
    let Some(gfx) = DEVICE.with_borrow(Clone::clone) else { return };
    let render = || gfx.offscreen(w as u32, h as u32, dpi as f32 / 96.0, |p| draw(p));
    let pixels = match render().or_else(|e| if gfx.recover() { render() } else { Err(e) }) {
        Ok(pixels) => pixels,
        Err(e) => {
            unsafe { PostQuitMessage(e.code().0); }
            return;
        }
    };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(dc, area.left, area.top, w, h, 0, 0, w, h, pixels.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
    }
}
