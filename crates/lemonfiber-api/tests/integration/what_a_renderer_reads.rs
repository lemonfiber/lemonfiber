//! A renderer reads the metrics store as a Prometheus datasource, only with the key the core
//! minted for it, and that key opens nothing else.

use lemonfiber_api::admission::waking::WAKE_COOKIE;
use lemonfiber_api::guard::Arrived;
use lemonfiber_core::ports::digest::sha256;
use tower::ServiceExt as _;

use crate::door::*;
use crate::what_a_key_admits::{HERE, NEXT_DOOR};

/// The key the core minted for the renderer in these cases.
const KEY: &str = "a-key-minted-for-the-renderer-alone";

/// Prometheus' instant query, where the renderer's datasource asks it.
const INSTANT: &str = "/api/metrics/query/api/v1/query";

/// Prometheus' range query, where the renderer's datasource asks it.
const RANGE: &str = "/api/metrics/query/api/v1/query_range";

/// Prometheus' read of one label's values, beneath which the label's name is given.
const LABEL: &str = "/api/metrics/query/api/v1/label";

/// Prometheus' read of the label names held.
const LABELS: &str = "/api/metrics/query/api/v1/labels";

/// Prometheus' read of the series held.
const SERIES: &str = "/api/metrics/query/api/v1/series";

/// The type a form is posted as.
const FORM: &str = "application/x-www-form-urlencoded";

/// A container on this machine, as the engine's bridge network names it.
const CONTAINER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(172, 17, 0, 6));

/// A surface whose renderer was minted [`KEY`].
fn a_machine(named: &str) -> axum::Router {
    a_machine_drawing(named, Chance::exactly(None), Some(ADDRESSED))
}

/// The same, drawing its secrets from `random`, whose operator wrote down the host
/// `addressed` for the stack's services, or none.
fn a_machine_drawing(named: &str, random: Chance, addressed: Option<&str>) -> axum::Router {
    let admission = keeping(&format!("renderer-{named}"));
    let mut ctx = world(Some(admission.to_path_buf()), random);
    let env = a_directory(&format!("renderer-env-{named}")).within(".env");
    if let Some(dir) = env.parent() {
        let _ = fs::create_dir_all(dir);
        let kept = serde_json::json!({
            "schema": 1,
            "written_by": "0.1.0",
            "key": sha256(KEY),
            "of": "grafana",
        });
        let _ = fs::write(dir.join("metrics-renderer.json"), kept.to_string());
    }
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.events_address = addressed.map(|host| format!("https://{host}/"));
    let admitting = unhoused();
    surface(ctx.holding(env).holding(admission), &admitting).0
}

/// The host the operator wrote down for the stack's services in these cases.
const ADDRESSED: &str = "lemonfiber.example:8471";

/// What a service told that address says it is reaching.
fn addressed() -> Vec<(&'static str, String)> {
    vec![("host", ADDRESSED.to_owned())]
}

/// What the surface answers `GET` of `path` carrying `headers` and `key`, from `from`, with
/// the type it answered as.
async fn fetched(
    router: axum::Router,
    (path, headers): (&str, &[(&'static str, String)]),
    key: Option<&str>,
    from: (IpAddr, bool),
) -> (StatusCode, String, String) {
    sent(router, ("GET", path, headers), Body::empty(), key, from).await
}

/// What the surface answers `method` of `path` carrying `headers`, `body` and `key`, from
/// `from`, with the type it answered as.
async fn sent(
    router: axum::Router,
    (method, path, headers): (&str, &str, &[(&'static str, String)]),
    body: Body,
    key: Option<&str>,
    from: (IpAddr, bool),
) -> (StatusCode, String, String) {
    let mut building = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        building = building.header(*name, value);
    }
    if let Some(key) = key {
        building = building.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let Ok(mut request) = building.body(body) else {
        unreachable!("the request a test writes is one that can be built")
    };
    request.extensions_mut().insert(Arrived {
        from: from.0,
        encrypted: from.1,
    });
    let Ok(response) = router.oneshot(request).await;
    let status = response.status();
    let kind = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let read = to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap_or_default();
    (status, String::from_utf8_lossy(&read).into_owned(), kind)
}

/// What the renderer is answered asking `path`, from here, with its key.
async fn asked(router: &axum::Router, path: &str) -> (StatusCode, String) {
    let (status, said, _) = fetched(
        router.clone(),
        (path, &addressed()),
        Some(KEY),
        (HERE, false),
    )
    .await;
    (status, said)
}

#[tokio::test]
async fn the_renderers_key_asks_instant_and_range_queries_as_prometheus_answers_them() {
    let router = a_machine("answered");

    let (instant, said, kind) = fetched(
        router.clone(),
        (
            &format!("{INSTANT}?query=vector(1)+%2B+vector(2)&time=60&query=ignored"),
            &addressed(),
        ),
        Some(KEY),
        (HERE, false),
    )
    .await;
    let (range, ranged) = asked(
        &router,
        &format!("{RANGE}?query=sum%28vector%282%29%29&start=0&end=60&step=1m"),
    )
    .await;

    assert_eq!(instant, StatusCode::OK, "{said}");
    assert_eq!(kind, "application/json");
    assert_eq!(
        said,
        r#"{"status":"success","data":{"resultType":"vector","result":[{"metric":{},"value":[60,"3"]}]}}"#
    );
    assert_eq!(range, StatusCode::OK, "{ranged}");
    assert_eq!(
        ranged,
        r#"{"status":"success","data":{"resultType":"matrix","result":[{"metric":{},"values":[[0,"2"],[60,"2"]]}]}}"#
    );
}

#[tokio::test]
async fn a_query_prometheus_refuses_is_refused_with_its_status_and_type() {
    let router = a_machine("refused");

    let (unread, said) = asked(&router, &format!("{INSTANT}?query=up%20%2B")).await;
    let (failed, failure) = asked(
        &router,
        &format!("{INSTANT}?query=topk(scalar(nothing),vector(1))&time=0"),
    )
    .await;
    let (unstepped, stepping) = asked(&router, &format!("{RANGE}?query=up&start=0&end=60")).await;

    assert_eq!(unread, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said.starts_with(
            r#"{"status":"error","errorType":"bad_data","error":"invalid parameter \"query\": "#
        ),
        "{said}"
    );
    assert_eq!(failed, StatusCode::UNPROCESSABLE_ENTITY, "{failure}");
    assert_eq!(
        failure,
        r#"{"status":"error","errorType":"execution","error":"Parameter value is NaN"}"#
    );
    assert_eq!(unstepped, StatusCode::BAD_REQUEST);
    assert_eq!(
        stepping,
        r#"{"status":"error","errorType":"bad_data","error":"invalid parameter \"step\": cannot parse \"\" to a valid duration"}"#
    );
}

#[tokio::test]
async fn the_renderers_key_reads_the_labels_and_series_as_prometheus_answers_them() {
    let router = a_machine("listed");

    let (labels, named) = asked(&router, "/api/metrics/query/api/v1/labels?start=0&end=60").await;
    let (of_label, valued) = asked(&router, &format!("{LABEL}/U__j_6f_b/values?match[]=up")).await;
    let (unnamed, refusal) = asked(&router, &format!("{LABEL}/%FF/values")).await;
    let (series, unmatched) = asked(&router, "/api/metrics/query/api/v1/series").await;

    assert_eq!(labels, StatusCode::OK, "{named}");
    assert_eq!(named, r#"{"status":"success","data":[]}"#);
    assert_eq!(of_label, StatusCode::OK, "{valued}");
    assert_eq!(valued, r#"{"status":"success","data":[]}"#);
    assert_eq!(unnamed, StatusCode::BAD_REQUEST);
    assert_eq!(
        refusal,
        r#"{"status":"error","errorType":"bad_data","error":"invalid label name: \"\\xff\""}"#
    );
    assert_eq!(series, StatusCode::BAD_REQUEST);
    assert_eq!(
        unmatched,
        r#"{"status":"error","errorType":"bad_data","error":"no match[] parameter provided"}"#
    );
}

#[tokio::test]
async fn without_the_renderers_key_or_over_a_connection_that_may_not_carry_it_nothing_is_read() {
    let router = a_machine("unkeyed");
    let path = format!("{INSTANT}?query=vector(1)");

    let (unkeyed, said, _) =
        fetched(router.clone(), (&path, &addressed()), None, (HERE, false)).await;
    let (guessed, _, _) = fetched(
        router.clone(),
        (&path, &addressed()),
        Some("guessed"),
        (HERE, false),
    )
    .await;
    let (clear, _, _) = fetched(router, (&path, &addressed()), Some(KEY), (NEXT_DOOR, false)).await;

    assert_eq!(unkeyed, StatusCode::UNAUTHORIZED, "{said}");
    assert!(said.contains("AUTOMATION-2"), "{said}");
    assert_eq!(guessed, StatusCode::UNAUTHORIZED);
    assert_ne!(clear, StatusCode::OK);
}

/// By the address written down and over TLS alone, never by the name containers use, by
/// loopback's or from a page.
#[tokio::test]
async fn the_metrics_are_read_here_only_at_the_address_written_down() {
    let router = a_machine("addressed");
    let path = format!("{INSTANT}?query=vector(1)");
    let container = format!("{}:{PORT}", lemonfiber_core::notify::events::HOST);
    let paged = vec![
        ("host", ADDRESSED.to_owned()),
        ("origin", format!("https://{ADDRESSED}")),
    ];

    let (read, said, _) = fetched(
        router.clone(),
        (&path, &addressed()),
        Some(KEY),
        (CONTAINER, true),
    )
    .await;
    let (clear, _, _) = fetched(
        router.clone(),
        (&path, &addressed()),
        Some(KEY),
        (CONTAINER, false),
    )
    .await;
    assert_eq!(read, StatusCode::OK, "{said}");
    assert_ne!(clear, StatusCode::OK);
    for elsewhere in [vec![("host", container)], from_here(), paged, Vec::new()] {
        let (status, said, _) = fetched(
            router.clone(),
            (&path, &elsewhere),
            Some(KEY),
            (CONTAINER, true),
        )
        .await;
        assert!(status.is_client_error(), "{elsewhere:?}: {status} {said}");
    }
}

#[tokio::test]
async fn the_renderers_key_opens_no_other_door() {
    let router = a_machine("nowhere-else");

    for path in [
        "/api/metrics",
        "/api/stack",
        "/api/metrics/query",
        "/api/metrics/query/api/v1/targets",
    ] {
        let (here, said, _) = fetched(
            router.clone(),
            (path, &from_here()),
            Some(KEY),
            (HERE, false),
        )
        .await;
        let (contained, _, _) = fetched(
            router.clone(),
            (path, &addressed()),
            Some(KEY),
            (CONTAINER, true),
        )
        .await;
        assert!(here.is_client_error(), "{path}: {here} {said}");
        assert!(contained.is_client_error(), "{path}: {contained}");
    }
}

/// What a renderer in a container is answered posting `form` as `kind` to `path` with `key`
/// and the `headers` beside it.
async fn posted(
    router: &axum::Router,
    (path, form, kind): (&str, &str, &str),
    key: Option<&str>,
    headers: &[(&'static str, String)],
) -> (StatusCode, String) {
    let mut every = addressed();
    every.push(("content-type", kind.to_owned()));
    every.extend(headers.iter().cloned());
    let (status, said, _) = sent(
        router.clone(),
        ("POST", path, &every),
        Body::from(form.to_owned()),
        key,
        (CONTAINER, true),
    )
    .await;
    (status, said)
}

#[tokio::test]
async fn a_form_posted_asks_what_the_same_parameters_in_the_address_ask() {
    let router = a_machine("posted");

    for (path, asking) in [
        (INSTANT, "query=vector(1)+%2B+vector(2)&time=60"),
        (RANGE, "query=sum%28vector%282%29%29&start=0&end=60&step=1m"),
        (LABELS, "start=0&end=60"),
        (SERIES, "match[]=up&match[]=down"),
        (SERIES, ""),
    ] {
        let fetched = asked(&router, &format!("{path}?{asking}")).await;
        let form = posted(&router, (path, asking, FORM), Some(KEY), &[]).await;
        let spelled = "Application/X-WWW-Form-Urlencoded; charset=UTF-8";
        let charset = posted(&router, (path, asking, spelled), Some(KEY), &[]).await;

        assert_eq!(form, fetched, "{path}");
        assert_eq!(charset, fetched, "{path}");
    }

    let both = format!("{INSTANT}?query=vector(2)&time=60");
    let (status, said) = posted(&router, (&both, "query=vector(1)", FORM), Some(KEY), &[]).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.contains(r#""value":[60,"1"]"#), "{said}");
}

#[tokio::test]
async fn a_form_is_taken_with_the_renderers_key_alone_and_never_with_a_session() {
    let form = (INSTANT, "query=vector(1)", FORM);
    let cookie = |value: &str| vec![("cookie", format!("{WAKE_COOKIE}={value}"))];

    for (carried, key) in [
        ("nothing", None),
        ("session-cookie", None),
        ("key-cookie", None),
        ("session-header", None),
        ("session-cookie", Some("guessed")),
    ] {
        let named = format!("posted-{carried}-{}", key.is_some());
        let router = a_machine_drawing(&named, Chance::cycling(), Some(ADDRESSED));
        let opened = crate::door::asked(
            router.clone(),
            "POST",
            SESSION,
            &from_here(),
            &offering(&chosen()),
        )
        .await;
        assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
        let held = session(&opened.body);
        let headers = match carried {
            "session-cookie" => cookie(&held),
            "key-cookie" => cookie(KEY),
            "session-header" => vec![(TOKEN_HEADER, held)],
            _ => Vec::new(),
        };

        let (status, said) = posted(&router, form, key, &headers).await;

        assert_eq!(status, StatusCode::UNAUTHORIZED, "{carried}: {said}");
        assert!(said.contains("AUTOMATION-2"), "{carried}: {said}");
    }

    let router = a_machine("posted-by-a-page");
    let paged = [("origin", format!("https://{ADDRESSED}"))];
    let (from_a_page, _) = posted(&router, form, Some(KEY), &paged).await;
    assert_ne!(from_a_page, StatusCode::OK);
}

/// With no address written down for the stack's services the surface has no such door,
/// whichever way a query is asked and by whatever name.
#[tokio::test]
async fn with_no_address_written_down_no_query_is_answered_here_either_way() {
    let router = a_machine_drawing("unaddressed", Chance::exactly(None), None);
    let container = format!("{}:{PORT}", lemonfiber_core::notify::events::HOST);
    for name in [vec![("host", container)], addressed(), from_here()] {
        let headers = [name.clone(), vec![("content-type", FORM.to_owned())]].concat();
        for (method, path) in [
            ("POST", INSTANT.to_owned()),
            ("GET", format!("{INSTANT}?query=vector(1)")),
        ] {
            let (status, said, _) = sent(
                router.clone(),
                (method, &path, &headers),
                Body::from("query=vector(1)"),
                Some(KEY),
                (CONTAINER, true),
            )
            .await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {name:?}: {said}");
        }
    }
}

#[tokio::test]
async fn a_body_that_is_no_form_or_a_form_too_large_is_refused() {
    let router = a_machine("posted-otherwise");
    let largest = 64 * 1024;
    let padded = |length: usize| {
        let asking = "query=vector(1)&time=60&pad=";
        format!("{asking}{}", "a".repeat(length - asking.len()))
    };

    for kind in ["application/json", "text/plain", "multipart/form-data", ""] {
        let (status, _) = posted(&router, (INSTANT, "query=vector(1)", kind), Some(KEY), &[]).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{kind}");
    }
    let (fits, said) = posted(&router, (INSTANT, &padded(largest), FORM), Some(KEY), &[]).await;
    let (over, _) = posted(
        &router,
        (INSTANT, &padded(largest + 1), FORM),
        Some(KEY),
        &[],
    )
    .await;

    assert_eq!(fits, StatusCode::OK, "{said}");
    assert_eq!(over, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn no_other_method_and_no_label_posted_is_answered() {
    let router = a_machine("methods");
    let headers = [addressed(), vec![("content-type", FORM.to_owned())]].concat();

    for (method, path) in [
        ("PUT", INSTANT),
        ("PATCH", RANGE),
        ("DELETE", SERIES),
        ("OPTIONS", LABELS),
        ("POST", "/api/metrics/query/api/v1/label/job/values"),
    ] {
        let (status, said, _) = sent(
            router.clone(),
            (method, path, &headers),
            Body::from("query=vector(1)"),
            Some(KEY),
            (HERE, false),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {path}: {said}"
        );
    }
}
