use super::*;

#[test]
#[ignore = "Read a local desktop with Frame Rust running, without modifying wallpaper"]
fn local_desktop() {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap(); }
    let mut panel = Panel::default();
    panel.load();
    assert!(panel.controls);
    assert_eq!(panel.displays.len(), util::monitors().len());
    for display in &panel.displays {
        assert!(Path::new(&display.file).is_file());
        assert!(unchanged(display, &displays().unwrap()));
    }
    unsafe { CoUninitialize(); }
}

fn screen(id: &str, file: &str) -> Display {
    Display { id: id.into(), name: id.into(), file: file.into() }
}

#[test]
fn disconnected_display_does_not_redirect_a_change() {
    let a = screen("a", "one.jpg");
    let b = screen("b", "two.jpg");
    assert!(!unchanged(&a, std::slice::from_ref(&b)));
    assert!(unchanged(&a, &[b, a.clone()]));
    assert!(!unchanged(&a, &[screen("a", "new.jpg")]));
}

#[test]
fn selecting_another_screen_clears_the_preview() {
    let mut panel = Panel { displays: vec![screen("a","one.jpg"), screen("b","two.jpg")], ..Default::default() };
    panel.preview = Some("new.jpg".into());
    panel.select(1);
    assert_eq!(panel.current().unwrap().file, "two.jpg");
    assert!(panel.preview.is_none());
    panel.select(9);
    assert_eq!(panel.current().unwrap().id, "b");
}

#[test]
fn restore_only_on_the_original_display_with_the_applied_picture() {
    let mut panel = Panel { displays: vec![screen("a","new.jpg"), screen("b","new.jpg")], ..Default::default() };
    panel.undo = Some((screen("a", "new.jpg"), "old.jpg".into()));
    assert_eq!(panel.previous(), Some("old.jpg"));
    panel.select(1);
    assert_eq!(panel.previous(), None);
    panel.select(0);
    panel.displays[0].file = "external.jpg".into();
    assert_eq!(panel.previous(), None);
}

#[test]
fn frame_controls_are_scoped_to_the_expected_executable() {
    assert!(same_frame(r"C:\Apps\Frame-Rust.exe", r"c:\apps\frame-rust.exe"));
    assert!(!same_frame(r"C:\Other\frame-rust.exe", r"C:\Apps\frame-rust.exe"));
    assert!(!same_frame("", ""));
}
