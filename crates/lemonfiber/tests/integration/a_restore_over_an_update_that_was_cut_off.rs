//! A restore of everything while an update of a plugin stands cut off, and what the next
//! command makes of it.

use std::path::{Path, PathBuf};

use lemonfiber_core::app::restore::{Consent, Kept};
use lemonfiber_core::app::{dispatch, Command, Outcome, Restoring};
use lemonfiber_core::backup::run::Report;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::plugin::{Installed, Register};

use crate::laid_out::{write, Machine};

/// What a service of a plugin holds before an update of it, once the update has begun, and in
/// a backup.
const BEFORE: &str = "from before the update";
const HALF_WAY: &str = "as the update left it";
const BACKED_UP: &str = "as it was backed up";

/// A plugin of this build with a service of its own id.
fn a_plugin() -> Installed {
    let found = lemonfiber_testing::adapted::installed_parts()
        .into_iter()
        .find(|one| {
            one.services
                .iter()
                .any(|placed| placed.service == one.plugin)
        });
    let Some(found) = found else {
        unreachable!("this build installs a plugin with a service of its own id")
    };
    found
}

/// The machine named `name` with `plugin` on its record and its service holding `BACKED_UP`,
/// and the backup of everything taken then.
async fn backed_up(name: &str, plugin: &Installed) -> (Machine, Report) {
    let machine = Machine::laid_out(name, false);
    let mut register = Register::empty();
    assert!(register.record(plugin.clone()).is_ok());
    write(&record(&machine), &register.to_json().unwrap_or_default());
    write(&data(&machine, plugin), BACKED_UP);
    let report = machine.taken(None).await;
    (machine, report)
}

/// Where `machine` keeps the record of what is installed.
fn record(machine: &Machine) -> PathBuf {
    machine.scratch.path().join("cfg/lemonfiber/plugins.json")
}

/// The file the service of `plugin` keeps its data in.
fn data(machine: &Machine, plugin: &Installed) -> PathBuf {
    let config = machine.project.join("config").join(&plugin.plugin);
    config.join("data.txt")
}

/// Leave an update of `plugin` cut off on `machine`: its service's data half-way, and the
/// version from before kept with the data it had.
fn cut_off(machine: &Machine, plugin: &Installed) {
    let id = &plugin.plugin;
    let earlier = machine
        .scratch
        .path()
        .join("share/lemonfiber/plugin-earlier");
    let kept = earlier.join(format!("{id}.coming"));
    let mut to = plugin.clone();
    "99.0.0".clone_into(&mut to.version);
    let mut state = serde_json::Map::new();
    state.insert(id.clone(), serde_json::json!(["config"]));
    let about = serde_json::json!({
        "stamp": Instant::from_seconds(1),
        "was": plugin,
        "to": to,
        "claimed": [],
        "credentials": {},
        "withdrawn": [],
        "shut": [],
        "state": state,
    });
    write(&kept.join("about.json"), &about.to_string());
    let copy = kept.join("state").join(format!("{id}.tar.gz"));
    let _ = copy.parent().map(std::fs::create_dir_all);
    let Ok(file) = std::fs::File::create(&copy) else {
        unreachable!("the copy is written beneath the machine")
    };
    let packing = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    let mut archive = tar::Builder::new(packing);
    let owned = |mode| {
        let mut header = tar::Header::new_gnu();
        header.set_uid(1000);
        header.set_gid(1000);
        header.set_mode(mode);
        header.set_mtime(1);
        header
    };
    let mut directory = owned(0o700);
    directory.set_entry_type(tar::EntryType::Directory);
    directory.set_size(0);
    let mut file = owned(0o600);
    file.set_size(u64::try_from(BEFORE.len()).unwrap_or_default());
    let within = format!("config/{id}");
    let packed = archive
        .append_data(&mut directory, &within, std::io::empty())
        .and_then(|()| {
            archive.append_data(&mut file, format!("{within}/data.txt"), BEFORE.as_bytes())
        })
        .and_then(|()| archive.into_inner())
        .and_then(flate2::write::GzEncoder::finish);
    assert!(packed.is_ok(), "{packed:?}");
    write(&data(machine, plugin), HALF_WAY);
}

/// Ask `machine` for a start, which settles an update that was cut off before anything else.
async fn next_command(machine: &Machine) {
    let up = Command::Up {
        forms: vec!["library".to_owned()],
        offer: None,
    };
    let _ = dispatch(up, &machine.ctx).await;
}

/// An update that was cut off is put back by the next command, and by none once a whole backup
/// was restored over it: the restored record and the restored data stay, whether the record
/// was there before the restore or gone.
#[tokio::test(start_paused = true)]
async fn a_whole_restore_over_an_update_that_was_cut_off_is_what_stays() {
    let plugin = a_plugin();
    let holds = |machine: &Machine| std::fs::read_to_string(data(machine, &plugin)).ok();

    let (unrestored, _) = backed_up("half-way-unrestored", &plugin).await;
    cut_off(&unrestored, &plugin);
    next_command(&unrestored).await;
    assert_eq!(holds(&unrestored).as_deref(), Some(BEFORE));

    for (name, recorded) in [("half-way-recorded", true), ("half-way-lost", false)] {
        let (machine, report) = backed_up(name, &plugin).await;
        cut_off(&machine, &plugin);
        if !recorded {
            assert!(std::fs::remove_file(record(&machine)).is_ok());
        }

        let restore = Command::Restore(Restoring {
            archive: Kept::At(report.path),
            repoint: false,
            consent: Consent::Standing,
            without_backup: None,
        });
        let restored = match dispatch(restore, &machine.ctx).await {
            Ok(Outcome::Restore(restored)) => restored.done,
            other => unreachable!("{name}: nothing was put back: {other:?}"),
        };
        next_command(&machine).await;

        assert_eq!(holds(&machine).as_deref(), Some(BACKED_UP), "{name}");
        let register = std::fs::read_to_string(record(&machine)).unwrap_or_default();
        let version = Register::parse(&register)
            .ok()
            .and_then(|held| held.holds(&plugin.plugin).map(|one| one.version.clone()));
        assert_eq!(version.as_deref(), Some(plugin.version.as_str()), "{name}");
        let aside = restored.map(|done| done.set_aside).unwrap_or_default();
        assert_eq!(aside.len(), 1, "{name}");
        for one in aside {
            assert_eq!(one.plugin, plugin.plugin, "{name}");
            assert!(Path::new(&one.at).join("about.json").exists(), "{one:?}");
        }
    }
}
