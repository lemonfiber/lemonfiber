//! The container fields themselves, declared once and written into each manifest's
//! service.

/// A service struct with the container fields appended to the fields it declares.
#[macro_export]
macro_rules! container_fields {
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($own:tt)* }) => {
        $(#[$meta])*
        $vis struct $name {
            $($own)*
            /// Each further port it publishes on its tier.
            #[serde(default)]
            pub publish: ::std::vec::Vec<$crate::container::Publish>,
            /// Whether it takes the data mount.
            #[serde(default)]
            pub takes_data: bool,
            /// Whether the data mount is read-only, where it takes it.
            #[serde(default)]
            pub data_ro: bool,
            /// Where inside the container its one configuration directory is mounted,
            /// `/config` where absent.
            #[serde(default)]
            pub config_path: ::std::option::Option<::std::string::String>,
            /// Whether its configuration directory is mounted read-only.
            #[serde(default)]
            pub config_ro: bool,
            /// Each further path mounted from its own mount tree.
            #[serde(default)]
            pub mount: ::std::vec::Vec<$crate::container::Mount>,
            /// Where inside an adapter the whole configuration directory of the service it
            /// fronts is mounted.
            #[serde(default)]
            pub shares_config: ::std::option::Option<::std::string::String>,
            /// The sibling of its plugin an adapter configures as its upstream's rehearsal
            /// instance, and where that sibling's whole configuration directory is mounted.
            #[serde(default)]
            pub rehearsal: ::std::option::Option<$crate::container::Rehearsal>,
            /// The other services of its plugin it shares the plugin's one network with,
            /// each a joined sibling.
            #[serde(default)]
            pub joins: ::std::vec::Vec<::std::string::String>,
            /// The other service of its plugin it runs only beside: started, stopped and held
            /// back with it.
            #[serde(default)]
            pub with: ::std::option::Option<::std::string::String>,
            /// Paths beneath its configuration directory it rebuilds when they are missing,
            /// which every backup leaves out.
            #[serde(default)]
            pub rebuilt: ::std::vec::Vec<::std::string::String>,
            /// Absolute paths given scratch space in memory.
            #[serde(default)]
            pub tmpfs: ::std::vec::Vec<::std::string::String>,
            /// Its environment, each variable one of four typed kinds of value.
            #[serde(default)]
            pub env: ::std::collections::BTreeMap<::std::string::String, $crate::container::Value>,
            /// Who the container runs as.
            #[serde(default)]
            pub user_mode: ::std::option::Option<$crate::container::UserMode>,
            /// How tightly the container is held.
            #[serde(default)]
            pub posture: $crate::container::Posture,
            /// The most memory the container may hold, in MiB.
            #[serde(default)]
            pub mem_limit_mib: ::std::option::Option<u32>,
            /// The capability whose filler's network it runs inside.
            #[serde(default)]
            pub network: ::std::option::Option<$crate::container::Network>,
            /// The hosts outside the machine it reaches, through an egress lemonfiber writes
            /// beside it.
            #[serde(default)]
            pub egress: ::std::option::Option<$crate::container::egressed::Egress>,
            /// The one privileged shape lemonfiber writes for it, from a closed set.
            #[serde(default)]
            pub shape: ::std::option::Option<$crate::container::Shape>,
            /// The certificate lemonfiber makes for it before it first starts.
            #[serde(default)]
            pub certificate: ::std::option::Option<$crate::container::Certificate>,
            /// The name its container knows itself by, where not the engine's own.
            #[serde(default)]
            pub container_hostname: ::std::option::Option<::std::string::String>,
            /// The arguments handed to the image's own entrypoint, each a literal, written in
            /// order as the Compose `command`; absent where the image runs its own command.
            #[serde(default)]
            pub args: ::std::option::Option<::std::vec::Vec<::std::string::String>>,
            /// When it runs, for a run-and-exit service: run to completion at each time the
            /// setting names, never kept running.
            #[serde(default)]
            pub schedule: ::std::option::Option<$crate::schedule::Schedule>,
            /// The exporter it is scraped through: the port and path it answers at inside
            /// the stack, and each series it is expected to emit.
            #[serde(default)]
            pub metrics: ::std::option::Option<$crate::container::Metrics>,
            /// That the operator may run it instead of lemonfiber: the oldest release and
            /// every major it is connected at, and where such a server says who it is.
            #[serde(default)]
            pub own: ::std::option::Option<$crate::container::Own>,
            /// Each kernel capability an earlier format granted it, read only to be refused
            /// naming the shape that grants it.
            #[serde(default, alias = "capabilities")]
            #[schemars(skip)]
            pub grants: ::std::vec::Vec<::std::string::String>,
            /// Each service an earlier format started before it, read only to be refused
            /// naming `network.via`.
            #[serde(default)]
            #[schemars(skip)]
            pub depends_on: ::std::vec::Vec<::std::string::String>,
        }
    };
}
