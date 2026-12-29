use super::*;
use smooth_core::config::{Card, Hide};

#[test]
fn notification_rules_and_pinned_island_survive_transfer() {
    let mut pc = Config::default();
    pc.general.top_hide_maximized = false;
    pc.general.top_over_fullscreen = true;
    pc.alerts.prevent_return = false;
    pc.alerts.group_senders = false;
    pc.alerts.pause_apps = false;
    pc.alerts.window_switch = false;
    pc.alerts.hide_in_presentation = false;
    pc.alerts.hide_instead = true;
    pc.alerts.no_badge.push("Mail".into());
    pc.alerts.private.push("Chat".into());
    pc.alerts.muted.push("Game".into());
    let data = encode_parts(&pc, "", Parts::default()).unwrap();
    let (copy, _) = decode_parts(&data, &Config::default(), "", Parts::default()).unwrap();
    assert_eq!(copy.alerts, pc.alerts);
    assert_eq!(copy.general, pc.general);
    let (island, _) = decode_parts(&data, &Config::default(), "", Parts(Parts::ISLAND)).unwrap();
    assert_eq!(island.alerts, Config::default().alerts);
    assert!(island.general.top_over_fullscreen);
}

#[test]
fn selected_export_omits_personal_fields_and_merges_only_checked_groups() {
    let mut pc = Config::default();
    pc.general.name = "PRIVATE-NAME".into();
    pc.general.top_pin = Some(Card::Codex);
    pc.bar.hide = Hide::Maximized;
    pc.bar.pins = Some(vec!["PRIVATE-APP".into()]);
    pc.bar.group.insert("PRIVATE-APP".into(), 1);
    pc.bar.hide_for.insert("PRIVATE-APP".into(), false);
    pc.bar.show_vpn = true;
    let mut laptop = Config::default();
    laptop.general.name = "Local".into();
    laptop.bar.pins = Some(vec!["Local app".into()]);
    let parts = Parts(Parts::ISLAND | Parts::BAR);
    let data = encode_parts(&pc, "", parts).unwrap();
    let text = std::str::from_utf8(&data).unwrap();
    assert!(!text.contains("PRIVATE") && !text.contains("weather") && !text.contains("pins"));
    let (all, actual) = decode_parts(&data, &laptop, "", Parts::default()).unwrap();
    assert_eq!(actual, parts);
    assert_eq!(all.general.top_pin, Some(Card::Codex));
    assert!(all.bar.show_vpn);
    assert_eq!(all.bar.pins, laptop.bar.pins);
    let (bar, _) = decode_parts(&data, &laptop, "", Parts(Parts::BAR)).unwrap();
    assert_eq!(bar.general, laptop.general);
    assert_eq!(bar.bar.hide, Hide::Maximized);
    assert!(decode_parts(&data, &laptop, "", Parts(Parts::PINS)).is_err());
    assert!(encode_parts(&pc, "", Parts(0)).is_err());
    let (pins, _) = decode_parts(&encode(&pc, "").unwrap(), &laptop, "", Parts(Parts::PINS)).unwrap();
    assert_eq!(pins.bar.pins, pc.bar.pins);
    assert_eq!(pins.general, laptop.general);
    assert_eq!(pins.bar.hide, laptop.bar.hide);
}

#[test]
fn each_group_survives_a_file_round_trip_without_changing_other_groups() {
    let mut pc = Config::default();
    pc.bar.show_proxy = true;
    pc.general.top_auto_width = false;
    pc.look.tint = 0.81;
    pc.bar.group.insert(r"C:\Users\Anna\Apps\draw.exe".into(), 2);
    pc.bar.hide_for.insert(r"C:\Users\Anna\Apps\draw.exe".into(), true);
    pc.alerts.max_popup = true;
    pc.bar.pins = Some(vec!["App".into()]);
    pc.general.name = "PC".into();
    let mut local = Config::default();
    local.bar.show_vpn = true;
    local.general.name = "Notebook".into();
    local.feeds.calendars = vec!["local".into()];
    let mut result = local;
    for i in 0..Parts::LABELS.len() {
        let selection = Parts(1 << i);
        let data = encode_parts(&pc, "", selection).unwrap();
        let (next, included) = decode_parts(&data, &result, "", Parts::default()).unwrap();
        assert_eq!(included, selection);
        assert_eq!(next.feeds.calendars, ["local"]);
        result = next;
    }
    pc.feeds.calendars = vec!["local".into()];
    assert_eq!(result, pc);
}

#[test]
fn desktop_to_laptop_keeps_preferences_and_local_private_data() {
    let mut pc = Config::default();
    pc.general.top_pin = Some(Card::Codex);
    pc.bar.hide = Hide::Maximized;
    pc.general.top_auto_width = true;
    pc.bar.pins = Some(vec!["Chrome".into(), r"C:\Users\Anna\Apps\draw.exe".into()]);
    pc.bar.group.insert(r"C:\Users\Anna\Apps\draw.exe".into(), 2);
    pc.bar.hide_for.insert(r"C:\Users\Anna\Apps\draw.exe".into(), true);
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
    assert_eq!(laptop.bar.group[r"D:\Users\Bob\Apps\draw.exe"], 2);
    assert!(laptop.bar.hide_for[r"D:\Users\Bob\Apps\draw.exe"]);
    assert_eq!(laptop.feeds.calendars, ["laptop"]);
    assert!(laptop.ai.sources.is_empty() && laptop.ai.accounts.is_empty());
    assert_eq!(decode(&data, &pc, r"C:\Users\Anna").unwrap(), pc);
}

#[test]
fn workspace_transfer_preserves_other_groups_and_rejects_paths() {
    let mut pc = Config::default();
    let r = smooth_core::rect(0.,0.,1024.,768.);
    let slot = smooth_core::spaces::Slot::capture("editor".into(),0,r,r,false).unwrap();
    pc.spaces.put("Design".into(), 1, vec![slot]);
    let data = encode_parts(&pc, "", Parts(1 << 14)).unwrap();
    let mut laptop = Config::default();
    laptop.general.name = "local".into();
    let result = decode(&data, &laptop, "").unwrap();
    assert_eq!(result.spaces, pc.spaces);
    assert_eq!(result.general.name, "local");
    pc.spaces.layouts[0].slots[0].app = r"C:\private\test.exe".into();
    assert!(decode(&encode(&pc, "").unwrap(), &laptop, "").is_err());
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
