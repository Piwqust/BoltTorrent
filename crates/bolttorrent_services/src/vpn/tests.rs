use bolttorrent_core::SystemProbe;
use bolttorrent_vpn::testing::{self, Server};

use super::*;

/// An engine that connects nowhere by itself, with the ways kept in `dir`.
fn world(dir: &Path, vpn: Option<PathBuf>) -> (Arc<Engine>, Vpns) {
    let config = Config { data_dir: Some(dir.into()), interface: "No such adapter".into(), vpn, ..Config::default() };
    let probe = Arc::new(SystemProbe::new(config.interface.clone()));
    let engine = Arc::new(Engine::start_offline(config, probe, tokio::runtime::Handle::current()).unwrap());
    let vpns = Vpns::load(dir, engine.config(), &Safe::of(dir));
    (engine, vpns)
}

fn way(vpns: &Vpns, engine: &Engine, id: &str) -> VpnWay {
    vpns.view(engine).ways.into_iter().find(|w| w.id == id).expect("in the list")
}

fn chosen(downloads: Option<&str>, air: Option<&str>) -> Chosen {
    Chosen { downloads: downloads.map(Into::into), air: air.map(Into::into) }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_is_added_used_and_left() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let server = Server::start(([127, 0, 0, 1], 0).into(), None).await;
    let text = testing::file(server.at);
    let file = dir.path().join("nl-ams.conf");
    std::fs::write(&file, &text).unwrap();

    let id = vpns.add_file(&file).unwrap();
    assert_eq!(vpns.add_file(&file).unwrap(), id, "the same one is not there twice");
    let w = way(&vpns, &engine, &id);
    assert_eq!((w.name.as_str(), w.kind, w.state, w.place), ("nl-ams", WayKind::WireGuard, WayState::Ready, server.at.to_string()));
    let key = text.lines().find_map(|l| l.strip_prefix("PrivateKey = ")).unwrap();
    assert!(!std::fs::read_to_string(dir.path().join(FILE)).unwrap().contains(key), "no key can be read there");
    vpns.rename(&id, " Амстердам ").unwrap();
    assert!(vpns.rename(&id, "  ").is_err());

    // Air's adapter was given to it by hand: it is not taken from it here.
    assert!(!vpns.view(&engine).can_leave);
    engine.set_air_adapter(Some("Bridge".into())).await.unwrap();
    assert!(!vpns.view(&engine).can_leave);
    engine.set_air_adapter(None).await.unwrap();
    // Another adapter was chosen for the downloads before.
    engine.set_intake_adapter(Some("Cable".into())).await.unwrap();
    vpns.take(&engine, &id, VpnScope::Downloads).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some(&id), None));
    vpns.take(&engine, &id, VpnScope::All).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some(&id), Some(&id)));
    let w = way(&vpns, &engine, &id);
    assert_eq!((w.name.as_str(), w.state.clone(), w.downloads, w.air), ("Амстердам", WayState::On, true, true));
    assert!(w.round_trip_ms.is_some());
    assert_eq!(vpns.name_of(&id).as_deref(), Some("Амстердам"));
    assert!(vpns.remove(&engine, &id).unwrap_err().to_string().contains("turn it off first"));

    // Only what is seeded in Air: the downloads have their own adapter again.
    vpns.take(&engine, &id, VpnScope::Seeding).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some("Cable"), Some(&id)));
    assert!(vpns.view(&engine).can_leave);
    vpns.take(&engine, &id, VpnScope::All).await.unwrap();
    vpns.leave(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some("Cable"), None));
    // Turned off by mistake, and off again.
    vpns.undo(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some(&id), Some(&id)));
    assert!(vpns.undo(&engine).await.is_err(), "one step");
    vpns.leave(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some("Cable"), None));

    // It goes on for a moment, and is no more.
    assert!(vpns.live.lock().running.contains_key(id.strip_prefix(VIRTUAL).unwrap()));
    let end = Instant::now() + IDLE * 2;
    while !vpns.live.lock().running.is_empty() && Instant::now() < end {
        vpns.keep(&engine);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(way(&vpns, &engine, &id).state, WayState::Ready);
    assert!(BindDevice::new_from_name(&id).is_err());

    // Kept over a restart, and forgotten when told to.
    let again = Vpns::load(dir.path(), engine.config(), &Safe::of(dir.path()));
    assert_eq!(way(&again, &engine, &id).name, "Амстердам");
    again.remove(&engine, &id).unwrap();
    assert!(!std::fs::read_to_string(dir.path().join(FILE)).unwrap().contains("sealed"));
    engine.shutdown().await;
}

/// «Undo» gives back the VPN that was there a moment before, never the usual address; one that was removed comes back
/// with its key.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_goes_back_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let ((one, a), (two, _b)) = tokio::join!(testing::proxy(false, true), testing::proxy(false, true));
    let one = vpns.add_proxy(&one.to_string()).await.unwrap();
    let two = vpns.add_proxy(&two.to_string()).await.unwrap();
    vpns.take(&engine, &one, VpnScope::Downloads).await.unwrap();
    vpns.take(&engine, &two, VpnScope::Downloads).await.unwrap();
    // The first one is closed meanwhile: back to it all the same, and the torrents wait.
    a.abort();
    vpns.undo(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some(&one), None));
    vpns.take(&engine, &two, VpnScope::All).await.unwrap();
    vpns.take(&engine, &two, VpnScope::Seeding).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(None, Some(&two)));
    vpns.undo(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(Some(&two), Some(&two)));
    // Turning it off still leads to what was before any of them.
    vpns.leave(&engine).await.unwrap();
    assert_eq!(Chosen::now(&engine), Chosen::default());

    let there = |v: &Vpns| v.saved.lock().ways.clone();
    let list = there(&vpns);
    vpns.remove(&engine, &one).unwrap();
    assert_eq!(there(&vpns).len(), 1);
    vpns.undo(&engine).await.unwrap();
    assert_eq!(there(&vpns), list, "in its place, with its key");
    // Somebody chose something else since: that stays.
    vpns.take(&engine, &two, VpnScope::Downloads).await.unwrap();
    engine.set_intake_adapter(Some("Cable".into())).await.unwrap();
    assert!(vpns.undo(&engine).await.unwrap_err().to_string().contains("Something else"));
    assert_eq!(Chosen::now(&engine), chosen(Some("Cable"), None));
    engine.shutdown().await;
}

/// The one that was used last is known once none is, with what went through it, and so are the seven days.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_one_used_last_and_the_week_are_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let (at, proxy) = testing::proxy(false, true).await;
    let id = vpns.add_proxy(&at.to_string()).await.unwrap();
    let v = vpns.view(&engine);
    assert!(v.last.is_none() && v.week.is_empty(), "nobody used one yet");
    vpns.take(&engine, &id, VpnScope::Seeding).await.unwrap();
    vpns.take(&engine, &id, VpnScope::Downloads).await.unwrap();
    let v = vpns.view(&engine);
    let now = v.week.last().unwrap();
    assert_eq!((now.to, now.downloads, now.air), (None, Had::On, Had::On), "at once, not at the next look");
    vpns.leave(&engine).await.unwrap();
    let v = vpns.view(&engine);
    assert_eq!(v.last, Some((id.clone(), VpnScope::All)));
    let now = v.week.last().unwrap();
    assert_eq!((now.downloads, now.air), (Had::None, Had::Gone), "Air has the adapter of config.toml again, which is not there");

    // Chosen on the Network page and gone since: the torrents wait, and it is the last one all the same.
    engine.set_intake_adapter(Some("ProtonVPN".into())).await.unwrap();
    vpns.keep(&engine);
    vpns.note(&engine);
    assert_eq!(vpns.view(&engine).week.last().map(|s| s.downloads), Some(Had::Gone));
    vpns.leave(&engine).await.unwrap();
    assert_eq!(vpns.view(&engine).last, Some(("ProtonVPN".into(), VpnScope::Downloads)));

    vpns.save_week(false);
    assert!(!dir.path().join(week::FILE).exists(), "the disk is left alone");
    vpns.save_week(true);
    let text = std::fs::read_to_string(dir.path().join(week::FILE)).unwrap();
    assert!(text.contains("gone") && !text.contains(&at.to_string()) && !text.contains("Proton"), "times and nothing else: {text}");
    let again = Vpns::load(dir.path(), engine.config(), &Safe::of(dir.path()));
    let v = again.view(&engine);
    assert_eq!(v.last, Some(("ProtonVPN".into(), VpnScope::Downloads)));
    assert!(v.week.iter().all(|s| s.to.is_some()) && v.week.iter().any(|s| s.downloads == Had::Gone), "{:?}", v.week);
    proxy.abort();
    engine.shutdown().await;
}

/// Under the name that config.toml has by itself nobody chose an adapter for Air, until something went out through
/// one: gone, it is still the one that Air's torrents wait for, and the week has the loss.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn airs_vpn_is_its_own_while_it_is_gone() {
    use bolttorrent_core::store::{Seed, Store};
    for gave in [0, 5] {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::load(dir.path().join("seeds.json")).unwrap();
        store.seeds = vec![Seed { info_hash: "a".repeat(40), kind: Kind::Air, uploaded_total: gave, ..Seed::default() }];
        store.save().unwrap();
        drop(store);
        let config = Config { data_dir: Some(dir.path().into()), ..Config::default() };
        let probe = Arc::new(SystemProbe::new(config.interface.clone()));
        let engine = Arc::new(Engine::start_offline(config, probe, tokio::runtime::Handle::current()).unwrap());
        let vpns = Vpns::load(dir.path(), engine.config(), &Safe::of(dir.path()));
        assert_eq!(engine.snapshot().torrents.len(), 1);
        // The owner's computer has one of that name, and there it is Air's in any case.
        let here = engine.adapters().unwrap().iter().any(|a| a.air);
        let air = vpns.view(&engine).ways.into_iter().find(|w| w.air);
        assert_eq!(air.is_some(), here || gave > 0, "{air:?}");
        if !here && gave > 0 {
            assert!(matches!(air.unwrap().state, WayState::Lost(_)));
            vpns.note(&engine);
            assert_eq!(vpns.view(&engine).week.last().map(|s| (s.downloads, s.air)), Some((Had::None, Had::Gone)));
        }
        engine.shutdown().await;
    }
}

/// A server that says nothing is not waited for longer than somebody wants.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_try_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let silent = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let id = vpns.add_text("silent", &testing::file(silent.local_addr().unwrap())).unwrap();
    let started = Instant::now();
    let (r, ()) = tokio::join!(vpns.take(&engine, &id, VpnScope::All), async {
        while vpns.live.lock().tried.is_none() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        vpns.give_up();
    });
    assert!(r.unwrap_err().to_string().contains("cancelled") && started.elapsed() < PATIENCE / 2);
    assert_eq!(Chosen::now(&engine), Chosen::default());
    assert_eq!(way(&vpns, &engine, &id).state, WayState::Ready);
    engine.shutdown().await;
}

/// The page says that a VPN hides the usual address only when both are known and differ.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_two_addresses_are_compared() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let ((at, _a), adapters) = (testing::proxy(false, true).await, engine.adapters().unwrap());
    let id = vpns.add_proxy(&at.to_string()).await.unwrap();
    vpns.take(&engine, &id, VpnScope::Downloads).await.unwrap();
    let (home, vpn) = (IpAddr::from([198, 51, 100, 1]), IpAddr::from([203, 0, 113, 9]));
    let say = |way: Option<IpAddr>, usual: Option<IpAddr>| {
        let now = Instant::now();
        vpns.look.lock().seen = HashMap::from([(id.clone(), (now, way)), (String::new(), (now, usual))]);
        let v = vpns.view(&engine);
        assert_eq!(v.direct, None, "no way straight is in use");
        (v.ways[0].hides, v.ways[0].asked, v.exposes)
    };
    // A computer whose every connection goes through a VPN has no usual address to compare with.
    let system = adapters.iter().any(|a| a.default_route && a.vpn && !no_way_out(a));
    let or = |h: Hides| if system { Hides::Unknown } else { h };
    assert_eq!(say(Some(vpn), Some(home)), (or(Hides::Yes), true, !system));
    assert_eq!(say(Some(home), Some(home)).0, or(Hides::No));
    assert_eq!(say(Some(vpn), None).0, Hides::Unknown);
    assert_eq!(say(None, Some(home)).0, Hides::Unknown);
    vpns.look.lock().seen.clear();
    assert!(!vpns.view(&engine).ways[0].asked);
    vpns.leave(&engine).await.unwrap();
    assert!(!vpns.view(&engine).exposes, "it is off already");
    // Kept by nobody any more: said so, and not that it does not answer.
    engine.set_intake_adapter(Some("vpn:nobody".into())).await.unwrap();
    let v = vpns.view(&engine);
    assert_eq!((v.ways[0].state.clone(), v.can_leave, v.exposes), (WayState::Gone, true, !system));
    engine.shutdown().await;
}

/// Downloads bound to an ordinary adapter go straight, whatever name is chosen; a VPN's adapter that is gone
/// is still a VPN.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ordinary_adapter_is_no_vpn() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let all = librqbit_dualstack_sockets::list_adapters().unwrap();
    let loopback = all.into_iter().find(|a| a.ipv4.iter().any(std::net::Ipv4Addr::is_loopback)).unwrap().name;
    engine.set_intake_adapter(Some(loopback.clone())).await.unwrap();
    let v = vpns.view(&engine);
    assert_eq!((v.plain.as_ref(), v.system, v.can_leave), (Some(&loopback), None, false));
    assert!(!v.ways.iter().any(|w| w.downloads), "{:?}", v.ways);
    assert_eq!(vpns.through(&loopback), None);
    engine.set_intake_adapter(Some("ProtonVPN".into())).await.unwrap();
    vpns.keep(&engine);
    assert_eq!(vpns.through("ProtonVPN").as_deref(), Some("ProtonVPN"));
    let v = vpns.view(&engine);
    assert!(v.plain.is_none() && v.can_leave);
    assert!(matches!(v.ways[0], VpnWay { downloads: true, state: WayState::Lost(_), .. }));
    // A card that was there and is pulled out is no VPN for that.
    *vpns.bound.lock() = Some(("Wi-Fi".into(), false));
    engine.set_intake_adapter(Some("Wi-Fi".into())).await.unwrap();
    assert_eq!(vpns.view(&engine).plain.as_deref(), Some("Wi-Fi"));
    engine.shutdown().await;
}

/// What does not answer is not turned on, and what was chosen stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_vpn_that_does_not_answer_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let silent = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let file = vpns.add_text("silent", &testing::file(silent.local_addr().unwrap())).unwrap();
    let nobody = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    vpns.look.lock().found = vec![Found { name: "Hiddify".into(), port: nobody }];
    let (found, typed) = (format!("{FOUND}{nobody}"), format!("127.0.0.1:{nobody}"));
    let (a, b, c, d) = tokio::join!(
        vpns.take(&engine, &file, VpnScope::All),
        vpns.take(&engine, "Cable", VpnScope::All),
        vpns.add_proxy(&typed),
        vpns.take(&engine, &found, VpnScope::All),
    );
    let says = |r: Result<()>| r.unwrap_err().to_string();
    assert!(says(a).contains("does not answer"));
    assert!(says(b).contains("is off"));
    assert_eq!(c.unwrap_err().to_string(), "The proxy is not there");
    assert_eq!(says(d), "The proxy is not there");
    assert_eq!(Chosen::now(&engine), Chosen::default());
    let ways = vpns.view(&engine).ways;
    assert_eq!(way(&vpns, &engine, &file).state, WayState::Ready);
    assert!(ways.iter().any(|w| w.id == found) && !ways.iter().any(|w| w.kept && w.kind == WayKind::Proxy), "{ways:?}");
    assert!(vpns.add_text("x", "hello").unwrap_err().to_string().contains("not a WireGuard file"));
    engine.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_proxy_is_found_and_one_is_typed_in() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, vpns) = world(dir.path(), None);
    let ((open, _a), (shut, b)) = tokio::join!(testing::proxy(false, true), testing::proxy(true, false));
    vpns.look.lock().found = vec![Found { name: "Hiddify".into(), port: open.port() }];
    vpns.take(&engine, &format!("{FOUND}{}", open.port()), VpnScope::All).await.unwrap();
    let ways = vpns.view(&engine).ways;
    let w = &ways[0];
    assert_eq!((w.name.as_str(), w.kind, &w.state, w.udp, w.kept), ("Hiddify", WayKind::Proxy, &WayState::On, Some(true), true));
    assert!(!ways.iter().any(|w| w.id.starts_with(FOUND)), "it is there once: {ways:?}");
    let first = w.id.clone();

    let no = vpns.add_proxy(&shut.to_string()).await.unwrap_err().to_string();
    assert_eq!(no, "The proxy asks for a name and a password");
    assert!(vpns.add_proxy(&format!("me:beef@{shut}")).await.unwrap_err().to_string().contains("does not take"));
    let id = vpns.add_proxy(&format!("socks5://me:word@{shut}/")).await.unwrap();
    assert!(!std::fs::read_to_string(dir.path().join(FILE)).unwrap().contains("word\""));
    vpns.look(&engine).await;
    assert_eq!(way(&vpns, &engine, &id).state, WayState::On, "somebody answers there, whom we do not go through");
    vpns.take(&engine, &id, VpnScope::Seeding).await.unwrap();
    assert_eq!(Chosen::now(&engine), chosen(None, Some(&id)));
    assert_eq!(way(&vpns, &engine, &id).udp, Some(false));
    vpns.remove(&engine, &first).unwrap();

    // Its program is closed: nobody takes its place, and Air waits.
    b.abort();
    let end = Instant::now() + Duration::from_secs(20);
    while !matches!(way(&vpns, &engine, &id).state, WayState::Lost(_)) {
        assert!(Instant::now() < end, "{:?}", way(&vpns, &engine, &id));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(Chosen::now(&engine), chosen(None, Some(&id)));
    engine.shutdown().await;
}

/// The file of config.toml holds at each start, whatever was chosen; without the line nothing of it stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_goes_through_the_file_of_config_toml() {
    use bolttorrent_core::adapter::VPN_OF_CONFIG;
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(([127, 0, 0, 1], 0).into(), None).await;
    let file = dir.path().join("wg0.conf");
    let (engine, vpns) = world(dir.path(), Some(file.clone()));
    assert_eq!(Chosen::now(&engine), chosen(Some(VPN_OF_CONFIG), Some(VPN_OF_CONFIG)));
    vpns.keep(&engine);
    let w = way(&vpns, &engine, VPN_OF_CONFIG);
    assert!(matches!(&w.state, WayState::Lost(why) if why.contains("Could not read")), "no file, no way: {w:?}");
    engine.shutdown().await;
    drop((engine, vpns));

    std::fs::write(&file, testing::file(server.at)).unwrap();
    let (engine, vpns) = world(dir.path(), Some(file));
    let end = Instant::now() + Duration::from_secs(10);
    while way(&vpns, &engine, VPN_OF_CONFIG).state != WayState::On {
        assert!(Instant::now() < end);
        vpns.keep(&engine);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let w = way(&vpns, &engine, VPN_OF_CONFIG);
    assert_eq!((w.name.as_str(), w.kept), ("wg0", false));
    assert!(!dir.path().join(FILE).exists(), "it is not kept");
    engine.shutdown().await;
    drop((engine, vpns));

    let (engine, _) = world(dir.path(), None);
    assert_eq!(Chosen::now(&engine), Chosen::default());
    engine.shutdown().await;
}

#[test]
fn programs_have_their_names_and_places_are_read() {
    let row = |name: &str, description: &str| AdapterRow {
        name: name.into(),
        description: description.into(),
        ipv4: None,
        up: true,
        default_route: false,
        vpn: true,
        air: false,
    };
    assert_eq!(product(&row("ProtonVPN", "WireGuard Tunnel")), "Proton VPN");
    assert_eq!(product(&row("Ethernet 5", "NordLynx Tunnel")), "NordVPN");
    assert_eq!(product(&row("work", "WireGuard Tunnel")), "work");
    assert!(no_way_out(&row("Tailscale", "Tailscale Tunnel")) && no_way_out(&row("Radmin VPN", "Famatech Radmin VPN Ethernet Adapter")));
    assert!(!no_way_out(&row("tun0", "sing-tun Tunnel")));
    assert!(tailscales(&"fd7a:115c:a1e0::1:2".parse().unwrap()) && !tailscales(&"fd00::1".parse().unwrap()));
    assert_eq!(host_port(" 127.0.0.1:1080 "), Some(("127.0.0.1".into(), 1080)));
    assert_eq!(host_port("[::1]:9050"), Some(("::1".into(), 9050)));
    for wrong in ["127.0.0.1", ":1080", "host:0", "host:70000", ""] {
        assert_eq!(host_port(wrong), None, "{wrong}");
    }
    assert_eq!(place("::1", 1), "[::1]:1");
    let with = |login: Option<(&str, &str)>| Address {
        host: "a.example".into(),
        port: 1080,
        login: login.map(|(n, w)| (n.to_owned(), w.to_owned())),
    };
    assert_eq!(proxy_of(" a.example:1080").unwrap(), with(None));
    assert_eq!(proxy_of("SOCKS5h://me:p:a@ss@a.example:1080/").unwrap(), with(Some(("me", "p:a@ss"))));
    for (typed, says) in [("vless://id@a.example:443?x=1", "Hiddify"), ("http://127.0.0.1:8080", "SOCKS5"), ("a.example", "1080"), ("", "1080")] {
        assert!(proxy_of(typed).unwrap_err().to_string().contains(says), "{typed}");
    }
    assert_eq!(name_of_file(Path::new("/tmp/wg-NL-42.conf")), "wg-NL-42");
}
