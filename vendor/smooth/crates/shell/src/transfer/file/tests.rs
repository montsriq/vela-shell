use super::*;
use smooth_core::config::{Card, Hide};

#[test]
fn desktop_to_laptop_keeps_preferences_and_local_private_data() {
    let mut pc = Config::default();
    pc.general.top_pin = Some(Card::Codex);
    pc.bar.hide = Hide::Maximized;
    pc.general.top_auto_width = true;
    pc.bar.pins = Some(vec!["Chrome".into(), r"C:\Users\Anna\Apps\draw.exe".into()]);
    pc.alerts.max_popup = true;
    pc.home.ignore_videos = true;
    pc.feeds.calendars.push("private calendar".into());
    pc.ai.sources.push("private source".into());
    pc.ai.accounts.insert("private account".into(), Default::default());
    let data = encode(&pc, r"C:\Users\Anna").unwrap();
    let text = std::str::from_utf8(&data).unwrap();
    assert!(!text.contains("private") && !text.contains("Anna"));
    let mut local = Config::default();
    local.feeds.calendars.push("laptop".into());
    let laptop = decode(&data, &local, r"D:\Users\Bob").unwrap();
    assert_eq!(laptop.bar.pins.as_ref().unwrap()[1], r"D:\Users\Bob\Apps\draw.exe");
    assert_eq!(laptop.feeds.calendars, ["laptop"]);
    assert!(laptop.ai.sources.is_empty() && laptop.ai.accounts.is_empty());
    assert_eq!(decode(&data, &pc, r"C:\Users\Anna").unwrap(), pc);
}

#[test]
fn corrupt_unknown_and_unsafe_files_are_refused() {
    let cfg = Config::default();
    let mut data = encode(&cfg, "").unwrap();
    for invalid in [b"{}".as_slice(), &data[..data.len()-1], &vec![0; LIMIT+1]] {
        assert!(decode(invalid, &cfg, "").is_err());
    }
    data[0] ^= 1;
    assert!(decode(&data, &cfg, "").is_err());
    let json = b"{}";
    let mut partial = HEADER.to_vec();
    partial.extend_from_slice(format!("{:x}\n", Sha256::digest(json)).as_bytes());
    partial.extend_from_slice(json);
    assert!(decode(&partial, &cfg, "").is_err());
    let mut bad = cfg.clone();
    bad.bar.icons.insert("Browser".into(), r"\\server\icon.png".into());
    assert!(encode(&bad, "").is_err());
}

#[test]
fn restore_survives_reload_and_backup_failure_does_not_replace_config() {
    let dir = std::env::temp_dir().join(format!("vela-profile-check-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let live = dir.join("config.toml");
    let from = Config::default();
    let mut to = from.clone();
    to.home.ignore_videos = !to.home.ignore_videos;
    from.save(&live).unwrap();
    let copy = dir.join("Для ноутбука.vela");
    export(&copy, &to, false).unwrap();
    assert!(export(&copy, &from, false).is_err());
    assert_eq!(load(&copy, &from).unwrap(), to);
    assert!(export(&live, &to, true).is_err());
    std::fs::create_dir(dir.join(BACKUP)).unwrap();
    assert!(commit(&dir, &from, &to).is_err());
    assert_eq!(Config::load(&live), from);
    std::fs::remove_dir(dir.join(BACKUP)).unwrap();
    commit(&dir, &from, &to).unwrap();
    assert_eq!(Config::load(&live), to);
    let restored = load(&dir.join(BACKUP), &to).unwrap();
    assert_eq!(restored, from);
    commit(&dir, &to, &restored).unwrap();
    assert_eq!(Config::load(&live), from);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Local opt-in test with VELA_TEST_PROFILE and VELA_TEST_EXPORT"]
fn saved_profile_import() {
    let source = std::env::var_os("VELA_TEST_PROFILE").unwrap();
    let copy = std::env::var_os("VELA_TEST_EXPORT").unwrap();
    let source: Config = toml::from_str(&fs::read_to_string(source).unwrap()).unwrap();
    let loaded = load(Path::new(&copy), &Config::default()).unwrap();
    let mut expected = source;
    expected.ai.sources.clear();
    expected.ai.accounts.clear();
    expected.feeds.calendars.clear();
    assert!(loaded == expected);
    let dir = Path::new(&copy).parent().unwrap().join(format!("vela-import-check-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let initial = Config::default();
    commit(&dir, &initial, &loaded).unwrap();
    assert!(Config::load(&dir.join("config.toml")) == expected);
    assert!(load(&dir.join(BACKUP), &loaded).unwrap() == initial);
    fs::remove_dir_all(dir).unwrap();
}
