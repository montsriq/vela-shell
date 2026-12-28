//! Баннеры MAX и распознавание главного окна без чтения переписки.
use super::*;
use crate::image::{from_hbitmap, Pixels};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

pub fn tool(name: &str) -> bool {
    name.starts_with("Qt6") && name.ends_with("QWindowToolSaveBits")
}

fn executable() -> Option<String> {
    Some(format!(r"{}\MAX\max.exe", std::env::var("ProgramFiles").ok()?))
}

fn main_class(name: &str) -> bool {
    name.starts_with("Qt6") && name.ends_with("QWindowIcon")
}

pub fn main_active() -> bool {
    let h = hwnd(foreground());
    if h.is_invalid() || !main_class(&class(h)) || !on_taskbar(h) || unsafe { IsIconic(h).as_bool() } {
        return false;
    }
    process_path(pid(h)).zip(executable()).is_some_and(|(path, exe)| path.eq_ignore_ascii_case(&exe))
}

fn matches_popup(path: &str, expected: &str, name: &str, size: (i32, i32), style: u32) -> bool {
    path.eq_ignore_ascii_case(expected) && tool(name) && (298..=302).contains(&size.0) && (64..=68).contains(&size.1)
        && WINDOW_EX_STYLE(style).contains(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW)
}

fn candidate(h: HWND) -> Option<(u32, i32, i32)> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if !IsWindowVisible(h).as_bool() || GetAncestor(h, GA_ROOT) != h || !title(id(h)).eq_ignore_ascii_case("MAX") { return None; }
        let path = process_path(pid)?;
        let exe = executable()?;
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let (w, height) = (r.right - r.left, r.bottom - r.top);
        let dpi = GetDpiForWindow(h) as i32;
        if !(96..=480).contains(&dpi) { return None; }
        let dip = |v: i32| (v * 96 + dpi / 2) / dpi;
        matches_popup(&path, &exe, &class(h), (dip(w), dip(height)), GetWindowLongW(h, GWL_EXSTYLE) as u32)
            .then_some((pid, w, height))
    }
}

fn close_button(ui: &IUIAutomation, h: HWND, pid: u32) -> Option<IUIAutomationInvokePattern> {
    unsafe {
        let root = ui.ElementFromHandle(h).ok()?;
        if root.CurrentProcessId().ok()? as u32 != pid { return None; }
        let items = root.FindAll(TreeScope_Descendants, &ui.CreateTrueCondition().ok()?).ok()?;
        let mut button = None;
        let mut image = false;
        let mut rows = 0;
        for i in 0..items.Length().ok()? {
            let el = items.GetElement(i).ok()?;
            let name = el.CurrentClassName().ok()?.to_string();
            if name.starts_with("Delegate_QMLTYPE_") { rows += 1; }
            if name.starts_with("ScaledImage_QMLTYPE_") { image = true; }
            if name.starts_with("CloseButton_QMLTYPE_") && el.CurrentControlType().ok()? == UIA_ButtonControlTypeId {
                if button.is_some() { return None; }
                button = el.GetCurrentPatternAs(UIA_InvokePatternId).ok();
            }
        }
        if rows == 1 && image { button } else { None }
    }
}

// Просим MAX нарисовать только это окно. Никакого захвата рабочего стола и временных файлов.
fn frame(h: HWND, w: i32, height: i32) -> Option<Pixels> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() { return None; }
        let bmp = CreateBitmap(w, height, 1, 32, None);
        if bmp.is_invalid() { let _ = DeleteDC(dc); return None; }
        let old = SelectObject(dc, bmp.into());
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
        SelectObject(dc, old);
        let pixels = if ok { from_hbitmap(bmp) } else { None };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        pixels
    }
}

fn recognize(p: &Pixels) -> Result<Vec<String>> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    // В макете MAX слева аватар, справа крестик. Увеличиваем мелкий текст для OCR.
    let left = p.w * 52 / 300;
    let width = p.w * 218 / 300;
    let scale = if p.w < 480 { 2 } else { 1 };
    let mut bytes = Vec::new();
    for row in p.bgra.chunks_exact(4 * p.w as usize) {
        let start = bytes.len();
        for px in row[4 * left as usize..4 * (left + width) as usize].as_chunks::<4>().0 {
            for _ in 0..scale { bytes.extend_from_slice(px); }
        }
        if scale == 2 { bytes.extend_from_within(start..); }
    }
    let bmp = SoftwareBitmap::CreateWithAlpha(BitmapPixelFormat::Bgra8, (width * scale) as i32, (p.h * scale) as i32, BitmapAlphaMode::Ignore)?;
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bytes)?;
    bmp.CopyFromBuffer(&writer.DetachBuffer()?)?;
    let result = engine.RecognizeAsync(&bmp)?.join()?;
    Ok(result.Lines()?.into_iter().filter_map(|line| line.Text().ok()).map(|s| s.to_string().trim().to_owned())
        .filter(|s| !s.is_empty()).collect())
}

pub struct Message {
    pub title: String,
    pub body: String,
}

fn read(ui: &IUIAutomation, h: HWND, size: (u32, i32, i32)) -> Option<(IUIAutomationInvokePattern, Message)> {
    let (pid, w, height) = size;
    let close = close_button(ui, h, pid)?;
    let pixels = frame(h, w, height)?;
    let lines = recognize(&pixels).ok()?;
    let (title, body) = lines.split_first()?;
    if body.is_empty() || candidate(h)? != size { return None; }
    Some((close, Message { title: title.clone(), body: body.join(" ") }))
}

pub static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn receive(window: isize, post: Post<Message>) {
    static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if !ENABLED.load(Relaxed) { return; }
    crate::util::thread("max-popup", move || {
        let h = hwnd(window);
        let Some(size) = candidate(h) else { return };
        // Одно окно Qt может несколько раз подряд сообщить о показе.
        let Ok(_busy) = BUSY.try_lock() else { return };
        let Ok(ui) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else { return };
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(350) && ENABLED.load(Relaxed) && candidate(h) == Some(size) {
            if let Some((button, message)) = read(&ui, h, size) {
                if start.elapsed() > Duration::from_millis(750) || !ENABLED.load(Relaxed) { return; }
                // Только штатный крестик уведомления, без закрытия окна приложения и воспроизведения звука.
                if unsafe { button.Invoke() }.is_err() { return; }
                for _ in 0..40 {
                    if !unsafe { IsWindowVisible(h) }.as_bool() {
                        post(message);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Требуется пакет русского OCR Windows"]
    fn local_ocr() {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let p = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let dc = CreateCompatibleDC(None);
            let bmp = CreateBitmap(300, 66, 1, 32, None);
            let old = SelectObject(dc, bmp.into());
            PatBlt(dc, 0, 0, 300, 66, WHITENESS).unwrap();
            assert!(TextOutW(dc, 56, 10, &"Алексей".encode_utf16().collect::<Vec<_>>()).as_bool());
            assert!(TextOutW(dc, 56, 34, &"Проверка уведомлений".encode_utf16().collect::<Vec<_>>()).as_bool());
            SelectObject(dc, old);
            let p = from_hbitmap(bmp).unwrap();
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
            p
        };
        assert_eq!(recognize(&p).unwrap(), ["Алексей", "Проверка уведомлений"]);
    }

    #[test]
    #[ignore = "Требуется входящий баннер MAX. Не закрывает окно и не печатает содержимое."]
    fn live_read() {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap(); }
        let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap() };
        let (tx, rx) = std::sync::mpsc::channel();
        ENABLED.store(true, Relaxed);
        watch(std::sync::Arc::new(move |ev| {
            if let Change::MaxPopup(w) = ev { let _ = tx.send(w); }
        }));
        let end = Instant::now() + Duration::from_secs(240);
        loop {
            let h = hwnd(rx.recv_timeout(end.saturating_duration_since(Instant::now())).expect("no popup"));
            let Some(size) = candidate(h) else { continue };
            let start = Instant::now();
            for _ in 0..10 {
                if candidate(h) != Some(size) { break; }
                if close_button(&ui, h, size.0).is_some() {
                    let p = frame(h, size.1, size.2).expect("no frame");
                    let lines = recognize(&p).expect("no OCR");
                    eprintln!("MAX: rows={}, elapsed={:?}, nonzero={}", lines.len(), start.elapsed(), p.bgra.iter().any(|b| *b != 0));
                    if lines.len() >= 2 { return; }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("No readable message");
        }
    }

    #[test]
    fn only_the_main_max_window_counts_as_a_visit() {
        assert!(main_class("Qt6121QWindowIcon"));
        assert!(!main_class("Qt6121QWindowToolSaveBits"));
        assert!(!main_class("Qt6121TrayIconMessageWindowClass"));
    }

    #[test]
    fn only_a_small_max_popup_is_a_candidate() {
        let exe = r"C:\Program Files\MAX\max.exe";
        let class = "Qt6121QWindowToolSaveBits";
        let ok = |path, name, size, style| matches_popup(path, exe, name, size, style);
        assert!(ok(exe, class, (300, 66), 0x80088));
        assert!(!ok(r"C:\Other\max.exe", class, (300, 66), 0x80088));
        assert!(!ok(exe, "Qt6121QWindowIcon", (300, 66), 0x80088));
        assert!(!ok(exe, class, (300, 66), 0x80080));
        assert!(!ok(exe, class, (300, 400), 0x80088));
    }
}
