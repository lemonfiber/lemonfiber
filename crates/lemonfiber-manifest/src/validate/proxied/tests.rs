use crate::container::PROXY_FRONT;
use crate::validate::tests::today;
use crate::{validate, Manifest};

/// The stack this build ships.
fn shipped() -> Option<Manifest> {
    Manifest::from_toml(lemonfiber_bundled::STACK).ok()
}

/// The id and profile of a service the household reaches only through the proxy.
fn fronted(manifest: &Manifest) -> Option<(String, String)> {
    manifest
        .services
        .iter()
        .find(|service| service.proxied_alone())
        .map(|service| (service.id.clone(), service.profile.clone()))
}

/// The profile of the service providing `proxy.front`.
fn proxy(manifest: &Manifest) -> Option<String> {
    manifest
        .services
        .iter()
        .find(|service| service.provides.iter().any(|one| one == PROXY_FRONT))
        .map(|service| service.profile.clone())
}

fn messages(manifest: &Manifest) -> Vec<String> {
    validate(manifest, today())
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn every_form_running_a_service_only_the_proxy_reaches_runs_the_proxy_too() {
    let unproxied = shipped().and_then(|manifest| {
        let (_, profile) = fronted(&manifest)?;
        let proxy = proxy(&manifest)?;
        Some(
            manifest
                .forms
                .iter()
                .filter(|form| form.profiles.contains(&profile) && !form.profiles.contains(&proxy))
                .map(|form| form.id.clone())
                .collect::<Vec<_>>(),
        )
    });

    assert_eq!(unproxied, Some(Vec::new()));
}

#[test]
fn a_form_running_a_service_only_the_proxy_reaches_without_the_proxy_is_refused() {
    let said = shipped().and_then(|mut manifest| {
        let (service, profile) = fronted(&manifest)?;
        let proxy = proxy(&manifest)?;
        let mut form = manifest
            .forms
            .iter()
            .find(|form| form.profiles.contains(&profile))?
            .clone();
        form.id = "unproxied".to_owned();
        form.profiles.retain(|one| *one != proxy);
        manifest.forms.push(form);
        Some((
            messages(&manifest),
            format!(
                "form unproxied: runs service {service}, which declares egress and is reached \
                 only through the stack's proxy, and not profile {proxy}, which runs the proxy"
            ),
        ))
    });

    assert!(said.is_some_and(|(messages, expected)| messages.contains(&expected)));
}

#[test]
fn a_service_only_the_proxy_reaches_with_nothing_providing_the_proxy_is_refused() {
    let said = shipped().and_then(|mut manifest| {
        let (service, profile) = fronted(&manifest)?;
        for one in &mut manifest.services {
            one.provides.retain(|capability| capability != PROXY_FRONT);
        }
        let form = manifest
            .forms
            .iter()
            .find(|form| form.profiles.contains(&profile))?
            .id
            .clone();
        Some((
            messages(&manifest),
            format!(
                "form {form}: runs service {service}, which declares egress and is reached only \
                 through the stack's proxy, and no service provides {PROXY_FRONT}"
            ),
        ))
    });

    assert!(said.is_some_and(|(messages, expected)| messages.contains(&expected)));
}

#[test]
fn two_services_only_the_proxy_reaches_declaring_one_port_are_refused_naming_both() {
    let said = shipped().and_then(|mut manifest| {
        let (service, _) = fronted(&manifest)?;
        let mut twin = manifest
            .services
            .iter()
            .find(|one| one.id == service)?
            .clone();
        twin.id = "twin".to_owned();
        manifest.services.push(twin);
        Some((messages(&manifest), service))
    });

    assert!(
        said.is_some_and(|(messages, service)| messages.iter().any(|message| message
            .starts_with("service twin.publish: publishes ")
            && message.ends_with(&format!("which service {service} already publishes"))))
    );
}
