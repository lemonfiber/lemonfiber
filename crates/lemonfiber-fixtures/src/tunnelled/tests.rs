use super::*;

/// A container the fake does not hold refuses an exec, and its stats end at once.
#[tokio::test]
async fn an_unheld_container_refuses_an_exec_and_its_stats_end_at_once() {
    let fake = Fake::new(vec![Behavior::up("vpn", Some("10.8.0.2"))]);

    assert!(matches!(
        fake.exec("id-elsewhere", &[]).await,
        Err(Failure::NoSuchContainer { name }) if name == "id-elsewhere"
    ));
    let stats = fake.stats("stack").await;
    assert!(stats.is_ok_and(|mut receiver| receiver.try_recv().is_err()));
}

/// A dropped device answers the route read with none, and names its device again once it is
/// back up, beside the machine's own way out, which stays the default one.
#[test]
fn a_dropped_device_carries_no_route_until_it_is_back_up() {
    let fake = Fake::linked(vec![Behavior::up("vpn", Some("10.8.0.2"))], Link::holding());
    let ip =
        |args: &[&str]| fake.answer_ip(&args.iter().map(ToString::to_string).collect::<Vec<_>>());

    let shown = |of: &Fake| {
        let read = ["ip", "link", "show", "dev", "tun0"].map(str::to_owned);
        of.answer_ip(&read).stdout
    };
    assert!(shown(&fake).contains("POINTOPOINT,NOARP,UP"));
    assert!(ip(&["ip", "route", "show", "default"])
        .stdout
        .contains("dev eth0"));
    assert_eq!(ip(&["ip", "link", "set", "tun0", "down"]).status, Some(0));
    assert!(fake.is_dropped() && !shown(&fake).contains("UP"));
    assert!(!fake.misplaced.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(ip(&["ip", "route", "get", "192.0.2.1"]).stdout, "");

    assert_eq!(ip(&["ip", "link", "set", "tun0", "up"]).status, Some(0));
    let read = ip(&["ip", "route", "get", "192.0.2.1"]).stdout;
    assert!(read.contains("dev tun0"), "{read}");
    let listed = ip(&["ip", "-4", "route", "show", "table", "all"]).stdout;
    assert!(
        listed.contains("default via 172.18.0.1 dev eth0"),
        "{listed}"
    );

    assert_eq!(ip(&["ip", "link", "set", "eth0", "down"]).status, Some(0));
    assert!(fake.misplaced.load(std::sync::atomic::Ordering::Relaxed));
}

/// The IPv6 route and address of the tunnel's device are read as the IPv4 ones are, and a
/// device that is the machine's own is marked as one that is no tunnel's.
#[test]
fn both_families_are_read_and_a_device_that_is_no_tunnels_is_told_apart() {
    let machines = Link {
        device: Some("eth0"),
        ..Link::holding()
    };
    let read = |link: Link, args: &[&str]| {
        let fake = Fake::linked(vec![Behavior::up("vpn", Some("10.8.0.2"))], link);
        let args = args.iter().map(ToString::to_string).collect::<Vec<_>>();
        fake.answer_ip(&args).stdout
    };
    let tunnel = Link::holding();
    assert!(read(tunnel, &["ip", "-6", "route", "show", "table", "all"]).contains("dev tun0"));
    assert!(read(tunnel, &["ip", "-6", "address", "show", "dev", "tun0"]).contains("fd00::2"));
    assert!(read(machines, &["ip", "link", "show", "dev", "eth0"]).contains("BROADCAST"));
}

/// A route that goes with its device is back only once it is put back, and not while the
/// device is down.
#[test]
fn a_route_that_goes_with_its_device_is_back_once_it_is_put_back() {
    let link = Link {
        returning: Returning::Bare,
        ..Link::holding()
    };
    let fake = Fake::linked(vec![Behavior::up("vpn", Some("10.8.0.2"))], link);
    let ip =
        |args: &[&str]| fake.answer_ip(&args.iter().map(ToString::to_string).collect::<Vec<_>>());
    let replaced = ["ip", "route", "replace", "default", "dev", "tun0"];

    assert_eq!(ip(&["ip", "link", "set", "tun0", "down"]).status, Some(0));
    assert_eq!(ip(&replaced).status, Some(2));
    assert_eq!(ip(&["ip", "link", "set", "tun0", "up"]).status, Some(0));
    assert_eq!(ip(&["ip", "route", "get", "192.0.2.1"]).stdout, "");
    assert_eq!(ip(&replaced).status, Some(0));
    assert!(ip(&["ip", "route", "get", "192.0.2.1"])
        .stdout
        .contains("dev tun0"));
}

/// An image with no `ip` answers as a missing program, a device that will not move refuses
/// to go down, and a restore that fails refuses to come back up.
#[test]
fn a_missing_ip_a_fixed_device_and_a_failing_restore_each_refuse() {
    let argv = |args: &[&str]| args.iter().map(ToString::to_string).collect::<Vec<_>>();
    let vpn = || vec![Behavior::up("vpn", Some("10.8.0.2"))];

    let unlinked = Fake::new(vpn());
    assert_eq!(
        unlinked.answer_ip(&argv(&["ip", "route"])).status,
        Some(127)
    );

    let fixed = Fake::linked(
        vpn(),
        Link {
            moving: Moving::Refused,
            ..Link::holding()
        },
    );
    assert_eq!(
        fixed
            .answer_ip(&argv(&["ip", "link", "set", "tun0", "down"]))
            .status,
        Some(2)
    );
    assert!(!fixed.was_dropped());

    let stuck = Fake::linked(
        vpn(),
        Link {
            restore: Restore::Fails,
            ..Link::holding()
        },
    );
    assert_eq!(
        stuck
            .answer_ip(&argv(&["ip", "link", "set", "tun0", "down"]))
            .status,
        Some(0)
    );
    assert_eq!(
        stuck
            .answer_ip(&argv(&["ip", "link", "set", "tun0", "up"]))
            .status,
        Some(2)
    );
    assert!(stuck.is_dropped() && stuck.was_dropped());
}
