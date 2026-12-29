use super::{Environment, HostOs, HOST_OS};

#[test]
fn linux_splits_on_whether_the_daemon_is_desktop() {
    assert_eq!(
        Environment::resolve(HostOs::Linux, false),
        Environment::LinuxNative
    );
    assert_eq!(
        Environment::resolve(HostOs::Linux, true),
        Environment::LinuxDesktop
    );
}

#[test]
fn the_other_platforms_do_not_depend_on_the_daemon() {
    for desktop in [true, false] {
        assert_eq!(
            Environment::resolve(HostOs::MacOs, desktop),
            Environment::MacOs
        );
        assert_eq!(
            Environment::resolve(HostOs::Windows, desktop),
            Environment::Windows
        );
        assert_eq!(
            Environment::resolve(HostOs::Other, desktop),
            Environment::Unsupported
        );
    }
}

#[test]
fn ownership_is_real_only_where_docker_runs_without_a_virtual_machine() {
    assert!(Environment::LinuxNative.ownership_is_real());
    for environment in [
        Environment::MacOs,
        Environment::LinuxDesktop,
        Environment::Windows,
        Environment::Unsupported,
    ] {
        assert!(!environment.ownership_is_real());
    }
}

#[test]
fn transcoding_in_docker_is_a_linux_capability() {
    assert!(Environment::LinuxNative.can_transcode_in_docker());
    assert!(Environment::LinuxDesktop.can_transcode_in_docker());
    for environment in [
        Environment::MacOs,
        Environment::Windows,
        Environment::Unsupported,
    ] {
        assert!(!environment.can_transcode_in_docker());
    }
}

#[test]
fn puid_pgid_is_asked_only_where_ownership_is_visible() {
    // The wizard asks for PUID/PGID only where it changes something the
    // operator can see — native Linux Docker, and nowhere else.
    assert!(Environment::LinuxNative.ownership_is_real());
    for environment in [
        Environment::MacOs,
        Environment::LinuxDesktop,
        Environment::Windows,
        Environment::Unsupported,
    ] {
        assert!(
            !environment.ownership_is_real(),
            "{environment:?} maps ownership away, so PUID/PGID must not be asked"
        );
    }
}

#[test]
fn a_native_media_server_is_offered_only_where_docker_cannot_transcode() {
    // Offered on macOS and Windows, where the Docker VM cannot reach the
    // encoder; never on Linux, where the container can.
    assert!(Environment::MacOs.offers_native_media_server());
    assert!(Environment::Windows.offers_native_media_server());
    for environment in [
        Environment::LinuxNative,
        Environment::LinuxDesktop,
        Environment::Unsupported,
    ] {
        assert!(
            !environment.offers_native_media_server(),
            "{environment:?} either transcodes in Docker or is unsupported"
        );
    }
}

#[test]
fn only_native_linux_has_to_be_told_about_the_host_gateway() {
    assert!(!Environment::LinuxNative.resolves_host_gateway());
    assert!(Environment::MacOs.resolves_host_gateway());
    assert!(Environment::LinuxDesktop.resolves_host_gateway());
    assert!(Environment::Windows.resolves_host_gateway());
    assert!(!Environment::Unsupported.resolves_host_gateway());
}

#[test]
fn this_build_targets_a_platform_lemonfiber_supports() {
    assert_ne!(HOST_OS, HostOs::Other);
}

/// Docker Desktop on Linux is told apart by the context it installs and the socket it
/// listens on, and anything else Linux is pointed at is Docker Engine.
#[test]
fn docker_desktop_is_told_apart_by_where_its_engine_was_found() {
    let socket = Some("unix:///home/ana/.docker/desktop/docker.sock");
    for (context, socket) in [
        (Some("desktop-linux"), socket),
        (None, Some("/home/ana/.docker/desktop/docker.sock")),
        (Some("desktop-linux"), None),
    ] {
        assert!(Environment::engine_is_desktop(context, socket));
    }
    for (context, socket) in [
        (None, None),
        (None, Some("/var/run/docker.sock")),
        (Some("server"), None),
        (
            Some("orbstack"),
            Some("/Users/ana/.orbstack/run/docker.sock"),
        ),
    ] {
        assert!(!Environment::engine_is_desktop(context, socket));
    }
}

/// `OrbStack` is told apart by the context it installs and the socket it listens on.
#[test]
fn orbstack_is_told_apart_by_where_its_engine_was_found() {
    for (context, socket) in [
        (
            Some("orbstack"),
            Some("unix:///Users/ana/.orbstack/run/docker.sock"),
        ),
        (None, Some("/Users/ana/.orbstack/run/docker.sock")),
        (Some("orbstack"), None),
    ] {
        assert!(Environment::engine_is_orbstack(context, socket));
    }
    for (context, socket) in [
        (None, None),
        (None, Some("/var/run/docker.sock")),
        (None, Some("/Users/ana/.docker/run/docker.sock")),
        (
            Some("desktop-linux"),
            Some("unix:///Users/ana/.docker/run/docker.sock"),
        ),
    ] {
        assert!(!Environment::engine_is_orbstack(context, socket));
    }
}

#[test]
fn only_windows_engines_listen_on_a_named_pipe() {
    assert!(HostOs::Windows.engine_listens_on_a_pipe());
    for host in [HostOs::MacOs, HostOs::Linux, HostOs::Other] {
        assert!(!host.engine_listens_on_a_pipe(), "{host:?}");
    }
}

/// On Windows a data root is inside the WSL2 filesystem only on a distribution's share,
/// however Windows writes it, and nowhere else is a data root held to that.
#[test]
fn only_a_windows_data_root_outside_a_wsl2_share_crosses_into_windows() {
    use std::path::Path;

    for inside in [
        r"\\wsl$\Ubuntu\srv\media",
        r"\\wsl.localhost\Ubuntu\srv\media",
        r"\\WSL.LOCALHOST\Debian",
        "//wsl.localhost/Ubuntu/srv/media",
        r"\\?\UNC\wsl.localhost\Ubuntu\srv\media",
    ] {
        assert!(
            !Environment::Windows.crosses_into_windows(Path::new(inside)),
            "{inside}"
        );
    }
    for outside in [
        r"C:\Media",
        r"D:\",
        r"\\nas\media",
        r"\\wsl.localhost\",
        r"\\wsl$",
        r"\\?\C:\Media",
    ] {
        assert!(
            Environment::Windows.crosses_into_windows(Path::new(outside)),
            "{outside}"
        );
    }
    for elsewhere in [
        Environment::MacOs,
        Environment::LinuxNative,
        Environment::LinuxDesktop,
        Environment::Unsupported,
    ] {
        assert!(!elsewhere.crosses_into_windows(Path::new("/mnt/c/Media")));
    }
}
