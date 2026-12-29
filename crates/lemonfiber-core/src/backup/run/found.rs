//! What a capture finds to copy, and the refusals where something it has to hold is not
//! there or cannot be read.

use crate::archive::{Archive, Fault, Found};
use crate::backup::{Item, Part, Plan, Ran};
use crate::error::Problem;

use super::apart::Named;
use super::copied::{Hands, Weighed};
use super::unread;

/// What a capture copies: what it reads as the operator, and what the engine hands over.
pub(super) struct Holding {
    /// Each item read as the operator that holds a file.
    pub(super) items: Vec<Item>,
    /// Each service a copy holds a file of.
    pub(super) services: Vec<Weighed>,
    /// Each service that is there and holds nothing to copy.
    pub(super) empty: Vec<Item>,
    /// Each entry of a service that no copy takes.
    pub(super) apart: Vec<Named>,
}

/// What `plan` finds to copy.
///
/// # Errors
///
/// Returns the refusal where something that has run is not there, and where something that
/// is could not be read.
pub(super) async fn found(
    archive: &dyn Archive,
    hands: &Hands<'_>,
    plan: &Plan,
) -> Result<Holding, Box<Problem>> {
    let unsure = judged(archive, plan).await?;
    let mut services: Vec<Weighed> = Vec::new();
    let mut apart = Vec::new();
    for one in &plan.services {
        let found = looked(archive, &one.directories).await?;
        for (directory, found) in one.directories.iter().zip(&found) {
            if let (Found::Unsettled { why }, false) = (found, directory.source.is_dir()) {
                return Err(Box::new(unread::shut(why)));
            }
        }
        if found.iter().all(|found| *found == Found::Absent) {
            continue;
        }
        let weighed = hands.weighed(one.clone()).await?;
        if !weighed.measured.taken.apart.is_empty() {
            apart.push(Named {
                service: one.name.clone(),
                paths: weighed.measured.taken.apart.clone(),
            });
        }
        if found.contains(&Found::Held) || weighed.holds() {
            services.push(weighed);
        }
    }
    let empty = unsure
        .into_iter()
        .filter(|part| {
            !services
                .iter()
                .any(|one| part.service.as_ref() == Some(&one.served.name))
        })
        .map(|part| part.item.clone())
        .collect();
    let mut items = Vec::new();
    for (item, found) in plan.items.iter().zip(looked(archive, &plan.items).await?) {
        match found {
            Found::Held => items.push(item.clone()),
            Found::Empty | Found::Absent => {}
            Found::Unsettled { why } => return Err(Box::new(unread::shut(&why))),
        }
    }
    Ok(Holding {
        items,
        services,
        empty,
        apart,
    })
}

/// Each part of `plan` that is one of the stack's services and was not seen to hold a file.
///
/// # Errors
///
/// Returns the refusal where a part that has run is not there.
async fn judged<'plan>(
    archive: &dyn Archive,
    plan: &'plan Plan,
) -> Result<Vec<&'plan Part>, Box<Problem>> {
    let looked_for: Vec<Item> = plan.parts.iter().map(|part| part.item.clone()).collect();
    let judged = looked(archive, &looked_for).await?;
    let parts = || plan.parts.iter().zip(&judged);
    let gone: Vec<(&Part, &Ran)> = parts()
        .filter(|(_, found)| **found == Found::Absent)
        .filter_map(|(part, _)| part.ran.as_ref().map(|ran| (part, ran)))
        .collect();
    if let Some((first, ran)) = gone.first() {
        return Err(Box::new(unread::gone(first, ran, &gone)));
    }
    Ok(parts()
        .filter(|(part, found)| {
            part.service.is_some() && !matches!(found, Found::Held | Found::Absent)
        })
        .map(|(part, _)| part)
        .collect())
}

/// What each of `items` was found to hold.
async fn looked(archive: &dyn Archive, items: &[Item]) -> Result<Vec<Found>, Box<Problem>> {
    let found = archive.found(items).await;
    found.map_err(|fault: Fault| Box::new(unread::shut(&fault.message)))
}
