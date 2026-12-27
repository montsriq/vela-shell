use super::*;

#[test]
#[ignore = "Read local Windows routing and proxy settings"]
fn local_status() {
    let mut sampler = Traffic::default();
    let first = sampler.vpn();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let second = sampler.vpn();
    let proxy = proxy();
    println!("VPN {first:?} -> {second:?}, proxy {proxy:?}");
    assert_ne!(second, Status::Unknown);
}

#[test]
fn idle_does_not_mean_broken_and_switching_routes_resets_traffic() {
    let mut t = Traffic::default();
    assert_eq!(t.observe(1, 50), Status::Routed);
    assert_eq!(t.observe(1, 51), Status::Traffic);
    assert_eq!(t.observe(2, 1000), Status::Routed);
    assert_eq!(t.observe(2, 1000), Status::Routed);
}

#[test]
fn vpn_is_not_just_any_virtual_adapter() {
    assert!(tunnel(53, "Wintun Tunnel"));
    assert!(tunnel(6, "OpenVPN Data Channel Offload"));
    assert!(tunnel(6, "TAP-Windows Adapter V9"));
    assert!(!tunnel(6, "Hyper-V Virtual Ethernet Adapter"));
    assert!(!tunnel(6, "Realtek PCIe GbE Family Controller"));
}

#[test]
fn proxy_checks_never_resolve_remote_hosts() {
    for s in ["proxy.example:80", "10.0.0.1:8080", "127.0.0.1:0", "a@localhost:80", "localhost.example:443"] {
        assert!(local(s).is_none());
    }
    assert!(local("[::1]:8080").is_some());
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = socket.local_addr().unwrap();
    let value = format!("http=localhost:{};https={addr}", addr.port());
    assert_eq!(proxy_status(&value), Status::Listening);
    drop(socket);
    assert_eq!(proxy_status(&value), Status::Unavailable);
    assert_eq!(proxy_status("example.org:8080"), Status::Unverified);
}
