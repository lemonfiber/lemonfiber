use super::{ItemResource, ItemsResource};
use lemonfiber_ports::service::{EpisodeNumbers, Holds, Medium};

fn read(json: &str) -> Vec<ItemResource> {
    serde_json::from_str::<ItemsResource>(json)
        .map(|page| page.items)
        .unwrap_or_default()
}

#[test]
fn a_film_with_both_pictures_holds_both_and_plays() {
    let held = read(
        r#"{"Items":[{"Id":"8","Name":"Heat","ProductionYear":1995,"Type":"Movie",
        "ImageTags":{"Primary":"p"},"BackdropImageTags":["b"],"IsFolder":false}]}"#,
    )
    .into_iter()
    .map(ItemResource::item)
    .next();
    let held = held.map(|held| (held.medium, held.holds, held.year));
    assert_eq!(
        held,
        Some((
            Medium::Film,
            Holds {
                poster: true,
                backdrop: true,
                plays: true
            },
            Some(1995)
        ))
    );
}

#[test]
fn a_series_plays_nothing_itself_and_an_episode_is_named_one() {
    let held: Vec<_> = read(
        r#"{"Items":[{"Id":"9","Name":"The Wire","Type":"Series","IsFolder":true},
        {"Id":"11","Name":"The Target","Type":"Episode","IsFolder":false},
        {"Id":"12","Name":"A Book","Type":"Book"}]}"#,
    )
    .into_iter()
    .map(|item| {
        let series = item.is_a_series();
        let held = item.item();
        (held.medium, held.holds.plays, held.holds.poster, series)
    })
    .collect();
    assert_eq!(
        held,
        vec![
            (Medium::Series, false, false, true),
            (Medium::Episode, true, false, false),
            (Medium::Other, true, false, false),
        ]
    );
}

#[test]
fn a_film_is_referenced_by_tmdb_a_series_by_tvdb_and_an_episode_by_its_numbers() {
    let held: Vec<_> = read(
        r#"{"Items":[{"Id":"8","Type":"Movie","ProviderIds":{"Tmdb":"949","Tvdb":"1"}},
        {"Id":"9","Type":"Series","ProviderIds":{"Tmdb":"1","Tvdb":"79126"}},
        {"Id":"11","Type":"Episode","SeriesId":"9","ParentIndexNumber":1,"IndexNumber":2,
         "ProviderIds":{"Tvdb":"5"}},
        {"Id":"12","Type":"Episode","IndexNumber":3}]}"#,
    )
    .into_iter()
    .map(|item| {
        let facts = (
            item.series_reference(),
            item.is_an_episode(),
            item.series.clone(),
        );
        let held = item.item();
        (held.reference, held.episode, facts)
    })
    .collect();
    assert_eq!(
        held,
        vec![
            (Some(949), None, (None, false, None)),
            (Some(79_126), None, (Some(79_126), false, None)),
            (
                None,
                Some(EpisodeNumbers {
                    season: 1,
                    number: 2
                }),
                (None, true, Some("9".to_owned()))
            ),
            (None, None, (None, true, None)),
        ]
    );
}

#[test]
fn a_reference_that_is_no_positive_number_is_none() {
    let references: Vec<_> = read(
        r#"{"Items":[{"Type":"Movie","ProviderIds":{"Tmdb":"0"}},
        {"Type":"Movie","ProviderIds":{"Tmdb":"tt0113277"}},
        {"Type":"Series","ProviderIds":{"Tvdb":"-4"}},
        {"Type":"Series"}]}"#,
    )
    .into_iter()
    .map(|item| (item.series_reference(), item.item().reference))
    .collect();
    assert_eq!(references, vec![(None, None); 4]);
}
