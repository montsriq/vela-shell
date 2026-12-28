use super::*;

#[test]
fn replacing_the_remote_file_never_counts_as_a_local_only_edit() {
    let copy = versions("a", b"before", b"before");
    let edited = versions("b", b"after", b"before");
    assert_eq!(edited.plan(Some(copy.local), None), Plan::Conflict);
}

#[test]
fn refuse_automatic_upload_after_lost_corrupt_or_unsaved_preferences() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/cinema-qa")
        .join(format!("sync-lost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = Config::default();
    let path = dir.join("config.toml");
    assert!(check_saved(&dir, &cfg, b'0').is_err());
    for bad in ["", "not a config", "[general]", "[general]\nname = 3"] {
        std::fs::write(&path, bad).unwrap();
        assert!(check_saved(&dir, &cfg, b'0').is_err());
    }
    cfg.save(&path).unwrap();
    check_saved(&dir, &cfg, b'0').unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("# note\n{text}")).unwrap();
    check_saved(&dir, &cfg, b'0').unwrap();
    assert!(check_saved(&dir, &cfg, b'1').is_err());
    let mut edited = cfg;
    edited.general.name = "unsaved".into();
    assert!(check_saved(&dir, &edited, b'0').is_err());
}

#[test]
fn older_settings_need_a_local_save_before_sync() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/cinema-qa")
        .join(format!("sync-older-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let cfg = Config::default();
    let mut previous = toml::to_string_pretty(&cfg).unwrap().parse::<toml::Table>().unwrap();
    previous["general"].as_table_mut().unwrap().remove("top_adaptive").unwrap();
    let text = toml::to_string_pretty(&previous).unwrap();
    fs::write(&path, &text).unwrap();
    assert_eq!(Config::load(&path), cfg);
    let error = check_saved(&dir, &cfg, b'0').unwrap_err();
    let mut state = State::default();
    state.error = Some(error);
    assert_eq!(state.message(), smooth_core::i18n::tr("Change a setting to save it in this version of Vela"));
    let mut next = cfg.clone();
    next.general.name = "Drive".into();
    assert_eq!(check_saved(&dir, &next, b'0'), Err(Error::Storage));
    let local = stamp(&pack(&cfg, b'0').unwrap());
    assert_eq!(apply(&dir, &cfg, local, &next, b'2'), Err(error));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(read_service(&dir).unwrap(), b'0');
    previous.remove("ai");
    fs::write(&path, toml::to_string_pretty(&previous).unwrap()).unwrap();
    assert_eq!(check_saved(&dir, &cfg, b'0'), Err(Error::Storage));
    cfg.save(&path).unwrap();
    check_saved(&dir, &cfg, b'0').unwrap();
}

#[test]
fn background_sync_runs_only_for_enabled_idle_sessions() {
    let mut state = State::default();
    assert!(!state.can_check());
    state.connected = true;
    assert!(state.can_check());
    state.busy = true;
    assert!(!state.can_check());
    state.busy = false;
    state.conflict = Some(Pair { local: stamp(b"one"), remote: stamp(b"two") });
    assert!(!state.can_check());
    state.conflict = None;
    state.error = Some(Error::Auth);
    assert!(!state.can_check());
    state.error = Some(Error::Network);
    assert!(state.can_check());
}

#[test]
fn stale_downloads_and_invalid_cinema_choices_cannot_replace_the_local_copy() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/cinema-qa")
        .join(format!("sync-check-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut original = Config::default();
    original.general.name = "PC".into();
    let next = Config::default();
    original.save(&dir.join("config.toml")).unwrap();
    std::fs::write(dir.join(SERVICE), b"1").unwrap();
    let old = stamp(&pack(&original, b'1').unwrap());
    let local = stamp(&pack(&original, b'0').unwrap());
    assert!(apply(&dir, &original, local, &next, b'2').is_err());
    assert!(apply(&dir, &Config::default(), old, &next, b'2').is_err());
    assert_eq!(Config::load(&dir.join("config.toml")), original);
    assert_eq!(read_service(&dir).unwrap(), b'1');
    std::fs::write(dir.join(SERVICE), b"99").unwrap();
    assert!(read_service(&dir).is_err());
    std::fs::write(dir.join(SERVICE), b"1").unwrap();
    let mut external = original.clone();
    external.feeds.calendars.push("Added externally".into());
    external.save(&dir.join("config.toml")).unwrap();
    assert!(apply(&dir, &original, old, &next, b'2').is_err());
    assert_eq!(Config::load(&dir.join("config.toml")), external);
    assert_eq!(read_service(&dir).unwrap(), b'1');
    original.save(&dir.join("config.toml")).unwrap();
    apply(&dir, &original, old, &next, b'2').unwrap();
    assert_eq!(Config::load(&dir.join("config.toml")), next);
    assert_eq!(file::load(&dir.join(file::BACKUP), &next).unwrap(), original);
    assert_eq!(read_service(&dir).unwrap(), b'2');
}

#[test]
fn first_connection_or_independent_edits_require_a_choice() {
    let a = stamp(b"remote");
    let b = stamp(b"local");
    let pair = Pair { local: b, remote: a };
    assert_eq!(pair.plan(None, None), Plan::Conflict);
    assert_eq!(pair.plan(Some(stamp(b"base")), None), Plan::Conflict);
    assert_eq!(pair.plan(Some(a), None), Plan::Upload);
    assert_eq!(pair.plan(Some(b), None), Plan::Download);
    assert_eq!(Pair { local: a, remote: a }.plan(None, None), Plan::Same);
}

#[test]
fn a_choice_only_applies_to_the_versions_that_were_shown() {
    let old = Pair { local: stamp(b"local"), remote: stamp(b"remote") };
    for (local, plan) in [(true, Plan::Upload), (false, Plan::Download)] {
        let choice = Some((old, local));
        assert_eq!(old.plan(None, choice), plan);
        assert_eq!(Pair { local: stamp(b"another local"), ..old }.plan(None, choice), Plan::Conflict);
        assert_eq!(Pair { remote: stamp(b"another remote"), ..old }.plan(None, choice), Plan::Conflict);
    }
}

#[test]
fn cloud_copy_includes_cinema_and_excludes_accounts_and_calendar_links() {
    let mut pc = Config::default();
    pc.tools.disabled.insert("cinema".into());
    pc.feeds.calendars.push("PRIVATE URL".into());
    pc.ai.sources.push("PRIVATE SOURCE".into());
    pc.ai.accounts.insert("PRIVATE ACCOUNT".into(), Default::default());
    pc.general.name = "Desktop".into();
    let mut laptop = Config::default();
    laptop.feeds.calendars.push("LOCAL".into());
    let bytes = pack(&pc, b'2').unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("PRIVATE"));
    let (next, service) = unpack(&bytes, &laptop).unwrap();
    assert_eq!(next.tools, pc.tools);
    assert_eq!(next.general, pc.general);
    assert_eq!(next.feeds.calendars, laptop.feeds.calendars);
    assert_eq!(next.ai, laptop.ai);
    assert_eq!(service, b'2');
    assert_eq!(bytes, pack(&next, service).unwrap());
    assert!(unpack(&[], &laptop).is_err());
    assert!(unpack(&bytes[1..], &laptop).is_err());
    assert!(unpack(&bytes[..bytes.len()-1], &laptop).is_err());
    assert!(pack(&pc, b'3').is_err());
}
