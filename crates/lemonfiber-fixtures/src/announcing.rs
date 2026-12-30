//! An announce watcher that holds what it is told, for the tests of the filters handed to it.

use std::sync::Mutex;

use async_trait::async_trait;
use lemonfiber_ports::service::{
    AnnounceChannel, AnnounceChoices, AnnounceDecision, AnnounceDestination, AnnounceDestinations,
    AnnounceFilter, AnnounceFilterSet, AnnounceReplay, AnnounceTested, AnnounceUnparsed,
    AnnounceWants, Announcing, ChoiceDestination, Failure, FilterSettled, Handed, HandedFilter,
    HandedFilters, HeldMatch, OriginalStanding, OriginalSwitch, SettledFilter,
};

/// What the watcher holds and was told.
#[derive(Default)]
struct Held {
    filters: Vec<AnnounceFilter>,
    told: Vec<String>,
    silent: Vec<&'static str>,
    refusing: bool,
    deaf: bool,
    both: bool,
}

/// An announce watcher.
#[derive(Default)]
pub struct Watched(Mutex<Held>);

/// The filter somebody made in the watcher's own screen, held as `id`.
#[must_use]
pub fn by_hand(id: &str, enabled: bool) -> AnnounceFilter {
    AnnounceFilter {
        name: "by hand".to_owned(),
        enabled,
        destination: "Films".to_owned(),
        cap: None,
        grabs: 0,
        capped: false,
        last_matched: None,
        set: Some(AnnounceFilterSet {
            id: id.to_owned(),
            made_as: None,
            exact: false,
            trackers: vec!["tracker".to_owned()],
            wants: AnnounceWants::default(),
            priority: 0,
            beyond: 2,
            revision: "read".to_owned(),
        }),
    }
}

/// `given` as the watcher holds it.
fn holding(given: &HandedFilter) -> AnnounceFilter {
    AnnounceFilter {
        name: given.name.clone(),
        enabled: given.enabled,
        set: Some(AnnounceFilterSet {
            id: format!("held-{}", given.id),
            made_as: Some(given.id.clone()),
            exact: true,
            trackers: given.trackers.clone(),
            wants: given.wants.clone(),
            priority: given.priority,
            beyond: 0,
            revision: String::new(),
        }),
        ..by_hand("", true)
    }
}

/// What being handed `given` is noted as.
fn handing(given: &HandedFilters) -> String {
    let names: Vec<&str> = given.filters.iter().map(|one| one.name.as_str()).collect();
    let rehearsed = if given.dry_run { " rehearsed" } else { "" };
    format!("holds {}{rehearsed}", names.join(", "))
}

/// The id lemonfiber gave `filter`.
fn made_as(filter: &AnnounceFilter) -> Option<&String> {
    filter.set.as_ref()?.made_as.as_ref()
}

impl Held {
    /// Note whether both of two that never may now work at once.
    fn looked(&mut self) {
        let on = |ours: bool| {
            let mut filters = self.filters.iter();
            filters.any(|one| one.enabled && made_as(one).is_some() == ours)
        };
        self.both |= on(true) && on(false);
    }

    /// Hold what `given` says and nothing else of lemonfiber's: what became of each.
    fn settled(&mut self, given: &HandedFilters) -> Vec<SettledFilter> {
        if self.refusing {
            let given = given.filters.iter().map(|one| &one.id);
            let mut ids: Vec<&String> = self.filters.iter().filter_map(made_as).collect();
            ids.extend(given);
            ids.dedup();
            return ids
                .into_iter()
                .map(|id| SettledFilter {
                    id: id.clone(),
                    came_to: FilterSettled::Refused {
                        why: "its database is locked".to_owned(),
                    },
                })
                .collect();
        }
        let mut settled = Vec::new();
        let mut filters: Vec<AnnounceFilter> = Vec::new();
        for one in &self.filters {
            let Some(id) = made_as(one) else {
                filters.push(one.clone());
                continue;
            };
            if !given.filters.iter().any(|given| given.id == *id) {
                settled.push(SettledFilter {
                    id: id.clone(),
                    came_to: FilterSettled::Removed,
                });
            }
        }
        for one in &given.filters {
            let now = self
                .filters
                .iter()
                .find(|own| made_as(own) == Some(&one.id));
            let wanted = holding(one);
            settled.push(SettledFilter {
                id: one.id.clone(),
                came_to: match now {
                    None => FilterSettled::Made,
                    Some(now) if *now == wanted => FilterSettled::Unchanged,
                    Some(_) => FilterSettled::PutBack,
                },
            });
            filters.push(wanted);
        }
        if !given.dry_run {
            self.filters = filters;
        }
        self.looked();
        settled
    }
}

impl Watched {
    /// One holding `filters`.
    #[must_use]
    pub fn with(filters: Vec<AnnounceFilter>) -> Self {
        Self(Mutex::new(Held {
            filters,
            ..Held::default()
        }))
    }

    fn within<T>(&self, look: impl FnOnce(&mut Held) -> T) -> T {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        look(&mut held)
    }

    /// Answer none of `operations` from now on.
    pub fn silent(&self, operations: &[&'static str]) {
        self.within(|held| held.silent = operations.to_vec());
    }

    /// Refuse every filter handed from now on, and the removal of any.
    pub fn refusing(&self, refusing: bool) {
        self.within(|held| held.refusing = refusing);
    }

    /// Answer every switch from now on without switching anything.
    pub fn deaf(&self, deaf: bool) {
        self.within(|held| held.deaf = deaf);
    }

    /// Change what it holds, as somebody does in its own screen.
    pub fn changed(&self, change: impl FnOnce(&mut Vec<AnnounceFilter>)) {
        self.within(|held| change(&mut held.filters));
    }

    /// Everything it was told to do since this was last asked, in order.
    #[must_use]
    pub fn told(&self) -> Vec<String> {
        self.within(|held| std::mem::take(&mut held.told))
    }

    /// Each filter it holds, by its name and whether it is on.
    #[must_use]
    pub fn holds(&self) -> Vec<(String, bool)> {
        self.within(|held| {
            let filters = held.filters.iter();
            filters.map(|one| (one.name.clone(), one.enabled)).collect()
        })
    }

    /// Whether a filter somebody made and one lemonfiber made ever worked at once.
    #[must_use]
    pub fn had_both(&self) -> bool {
        self.within(|held| held.both)
    }

    /// Refuse `operation` where it is one that is silent, and note `told` otherwise.
    fn asked(&self, operation: &'static str, told: Option<String>) -> Result<(), Failure> {
        self.within(|held| {
            if held.silent.contains(&operation) {
                return Err(Failure::Unavailable {
                    service: "autobrr".to_owned(),
                });
            }
            held.told.extend(told);
            Ok(())
        })
    }
}

#[async_trait]
impl Announcing for Watched {
    async fn channels(&self) -> Result<Vec<AnnounceChannel>, Failure> {
        Ok(Vec::new())
    }
    async fn filters(&self) -> Result<Vec<AnnounceFilter>, Failure> {
        self.asked("filters", None)?;
        Ok(self.within(|held| held.filters.clone()))
    }
    async fn held(&self) -> Result<Vec<HeldMatch>, Failure> {
        Ok(Vec::new())
    }
    async fn unparsed(&self) -> Result<AnnounceUnparsed, Failure> {
        Ok(AnnounceUnparsed::default())
    }
    async fn destinations(&self) -> Result<Vec<AnnounceDestination>, Failure> {
        Ok(Vec::new())
    }
    async fn reload(&self) -> Result<Vec<AnnounceFilter>, Failure> {
        self.filters().await
    }
    async fn replay(&self, _: &AnnounceReplay) -> Result<AnnounceDecision, Failure> {
        Ok(AnnounceDecision::Unparsed)
    }
    async fn test_line(&self, _: &str) -> Result<Option<AnnounceTested>, Failure> {
        Ok(None)
    }
    async fn use_destinations(&self, _: &AnnounceDestinations) -> Result<Handed, Failure> {
        Ok(Handed::Unchanged)
    }
    async fn choices(&self) -> Result<AnnounceChoices, Failure> {
        self.asked("choices", None)?;
        Ok(AnnounceChoices {
            trackers: vec!["tracker".to_owned()],
            destinations: vec![ChoiceDestination {
                name: "Films".to_owned(),
                curates: true,
            }],
            ..AnnounceChoices::default()
        })
    }
    async fn use_filters(&self, given: &HandedFilters) -> Result<Vec<SettledFilter>, Failure> {
        self.asked("use_filters", Some(handing(given)))?;
        Ok(self.within(|held| held.settled(given)))
    }
    async fn switch_original(&self, given: &OriginalSwitch) -> Result<OriginalStanding, Failure> {
        let told = format!("{} {}", given.id, if given.enabled { "on" } else { "off" });
        self.asked("switch_original", Some(told))?;
        Ok(self.within(|held| {
            let standing = held
                .filters
                .iter_mut()
                .find(|one| {
                    let set = one.set.as_ref();
                    set.is_some_and(|set| set.made_as.is_none() && set.id == given.id)
                })
                .map(|one| {
                    if !held.deaf {
                        one.enabled = given.enabled;
                    }
                    one.enabled
                });
            held.looked();
            OriginalStanding {
                there: standing.is_some(),
                enabled: standing.unwrap_or_default(),
            }
        }))
    }
}

#[cfg(test)]
mod tests;
