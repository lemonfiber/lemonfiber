//! [`contract!`]: one capability's contract, declared once as the port methods it carries.
//!
//! A declaration names the capability, its major, and for each port trait the methods the
//! capability carries. Each argument is written with its type as the port declares it,
//! and marked with how it crosses:
//!
//! | Written | It crosses as |
//! |---|---|
//! | `str name: &str` | `String` |
//! | `opt_str name: Option<&str>` | `Option<String>` |
//! | `slice name: &[T] as T` | `Vec<T>` |
//! | `refer name: &T as T` | `T` |
//! | `value name: T` | `T` |
//!
//! An argument added after its operation carries, before its mark, the attributes that leave
//! it out where there is none and say at which minor it was added.
//!
//! After its return type every operation says what its conformance case posts, as
//! `where asks = Asked { … }`: a value of the request it crosses as, any string of which
//! may be a [`crate::conformance::Placeholder`]. One added to its major after the major was
//! published says at which minor first, as `where since = 1, asks = …`. One whose answer may be larger than
//! [`crate::client::LARGEST`] says so first, as `where largest = BYTES, asks = …`, one
//! whose answer may take longer than [`crate::client::DEADLINE`] says so next, as
//! `where deadline = DURATION, asks = …`, and one
//! whose answer holds a credential the upstream issues names each place as a JSON pointer
//! before `asks`, as `where secret = &["/token"], asks = …`. One whose case is to be
//! refused says with which statuses next, as `where refused = &[400], asks = …`. One whose
//! answer has to agree with itself in what its shape cannot say names what judges it last, as
//! `where agrees = |answer| …, asks = …`.
//!
//! The port's own type is written out, rather than derived from the mark, because the
//! trait implementations go through `#[async_trait]`, which gives every reference in a
//! signature its own lifetime and can only see a reference written as a type.
//!
//! It expands to a module holding, per operation, the request it crosses as; `Fills`, every
//! listed trait at once; an `Adapter` that implements every listed trait by asking an
//! adapter; `dispatch`, which serves a
//! call to anything implementing those traits; and `capability()`, the descriptor the
//! published documents are generated from.

/// Declare one capability's contract. See the module documentation for the marks.
///
/// Crate-private: a capability is declared here and nowhere else, so the core, the
/// adapter kit and the published documents all read the same declaration.
macro_rules! contract {
    (
        $(#[$meta:meta])*
        $vis:vis mod $module:ident = $capability:literal @ $major:literal $(holds [ $($held:expr),* $(,)? ])? {
            $(
                impl $Trait:path {
                    $(
                        $(#[$op_meta:meta])*
                        fn $op:ident( $( $(#[$arg_meta:meta])* $mark:ident $arg:ident : $param:ty $(as $wire:ty)? ),* $(,)? ) -> $ret:ty where $(since = $since:expr,)? $(largest = $largest:expr,)? $(deadline = $deadline:expr,)? $(secret = $secret:expr,)? $(refused = $refused:expr,)? $(agrees = $agrees:expr,)? asks = $asks:expr;
                    )*
                }
            )*
        }
    ) => {
        $(#[$meta])*
        $vis mod $module {
            #[allow(unused_imports)]
            use super::*;

            /// The capability, as the vocabulary names it.
            pub const CAPABILITY: &str = $capability;

            /// The major of its contract this build speaks.
            pub const MAJOR: u32 = $major;

            /// Each kind of thing a filler of it holds that lemonfiber does not seed.
            pub const HOLDS: &[$crate::Held] = &[$($($held),*)?];

            $($(
                $(#[$op_meta])*
                pub mod $op {
                    #[allow(unused_imports)]
                    use super::*;

                    /// What the operation is asked with.
                    #[derive(
                        ::serde::Serialize,
                        ::serde::Deserialize,
                        ::schemars::JsonSchema,
                    )]
                    #[serde(deny_unknown_fields)]
                    pub struct Asked {
                        $(
                            #[doc = concat!("The port's `", stringify!($arg), "`.")]
                            $(#[$arg_meta])*
                            pub $arg: $crate::contract!(@wire $mark $param $(, $wire)?),
                        )*
                    }

                    /// How the published document describes it, each field added after the major
                    /// was published marked with its minor.
                    pub(crate) static DESCRIBED: ::std::sync::LazyLock<::serde_json::Value> =
                        ::std::sync::LazyLock::new(|| {
                            $crate::marked_for(CAPABILITY, ::schemars::schema_for!(Asked)).into()
                        });

                    /// The operation, by name.
                    pub const OPERATION: $crate::Named = $crate::Named {
                        capability: CAPABILITY,
                        major: MAJOR,
                        operation: stringify!($op),
                        since: $crate::contract!(@since $($since)?),
                    };

                    /// What its conformance case posts.
                    #[must_use]
                    pub fn asks() -> Asked {
                        $asks
                    }
                }
            )*)*

            /// Every operation, in the order they are declared.
            pub const OPERATIONS: &[$crate::Named] = &[$($($op::OPERATION,)*)*];

            /// This contract as an adapter declaring `minor` speaks it, offering every
            /// operation at or below it.
            #[must_use]
            pub const fn speaking(minor: u32) -> $crate::Spoken {
                $crate::Spoken {
                    capability: CAPABILITY,
                    major: MAJOR,
                    minor,
                    operations: OPERATIONS,
                    withheld: &[],
                    unshown: &[],
                }
            }

            /// Whatever fills this capability: every port its contract carries.
            pub trait Fills: Send + Sync $( + $Trait )* {}

            impl<T> Fills for T where T: Send + Sync $( + $Trait )* {}

            /// An adapter that fills this capability, asked over its contract.
            #[derive(Debug, Clone)]
            pub struct Adapter(pub $crate::Contracted);

            $(
                #[::async_trait::async_trait]
                impl $Trait for Adapter {
                    $(
                        async fn $op(
                            &self,
                            $( $arg: $param ),*
                        ) -> ::core::result::Result<$ret, $crate::Failure> {
                            let asked = $op::Asked {
                                $( $arg: $crate::contract!(@to_wire $mark $arg), )*
                            };
                            let answer = self
                                .0
                                .call(
                                    &$crate::client::Call {
                                        capability: CAPABILITY,
                                        major: MAJOR,
                                        operation: stringify!($op),
                                        since: $crate::contract!(@since $($since)?),
                                        bounds: $crate::Bounds {
                                            largest: $crate::contract!(@largest $($largest)?),
                                            deadline: $crate::contract!(@deadline $($deadline)?),
                                        },
                                        described: &$op::DESCRIBED,
                                    },
                                    &asked,
                                )
                                .await;
                            self.0.agreeing(
                                stringify!($op),
                                answer,
                                $crate::contract!(@agrees $($agrees)?),
                            )
                        }
                    )*
                }
            )*

            /// Serve one call of this capability's contract from `adapter`.
            ///
            /// # Errors
            ///
            /// `not-known` for an operation this major does not declare, and the refusal
            /// for a body that does not read as its request and for a failure the port
            /// answered.
            pub async fn dispatch<A>(
                adapter: &A,
                operation: &str,
                body: &[u8],
            ) -> ::core::result::Result<$crate::wire::Answer, $crate::Refusal>
            where
                A: Send + Sync $( + $Trait )*,
            {
                $($(
                    if operation == stringify!($op) {
                        #[allow(unused_variables)]
                        let asked: $op::Asked = $crate::wire::asked(body)?;
                        let answer = <A as $Trait>::$op(
                            adapter,
                            $( $crate::contract!(@borrow $mark asked.$arg) ),*
                        )
                        .await;
                        return $crate::wire::answered(answer);
                    }
                )*)*
                Err($crate::Refusal::not_known(operation))
            }

            /// This capability, served from `adapter` by an adapter kit.
            #[must_use]
            pub fn served<A>(adapter: ::std::sync::Arc<A>) -> $crate::Served
            where
                A: Send + Sync + 'static $( + $Trait )*,
            {
                $crate::Served::new(CAPABILITY, MAJOR, move |operation, body| {
                    let adapter = ::std::sync::Arc::clone(&adapter);
                    ::std::boxed::Box::pin(async move {
                        dispatch(&*adapter, &operation, &body).await
                    })
                })
            }

            /// This capability's contract: its name, its major and every operation.
            #[must_use]
            pub fn capability() -> $crate::Capability {
                $crate::Capability {
                    name: CAPABILITY,
                    major: MAJOR,
                    holds: HOLDS,
                    steps: Vec::new(),
                    operations: vec![
                        $($(
                            $crate::Operation::new::<$op::Asked, $ret>(
                                CAPABILITY,
                                MAJOR,
                                stringify!($op),
                            )
                            .added_at($crate::contract!(@since $($since)?))
                            .within($crate::contract!(@largest $($largest)?))
                            .awaited($crate::contract!(@deadline $($deadline)?))
                            .holding($crate::contract!(@secret $($secret)?))
                            .refusing($crate::contract!(@refused $($refused)?))
                            .asking(&$op::asks()),
                        )*)*
                    ],
                }
            }
        }
    };

    (@since) => { 0 };
    (@since $since:expr) => { $since };
    (@largest) => { $crate::client::LARGEST };
    (@largest $largest:expr) => { $largest };
    (@deadline) => { $crate::client::DEADLINE };
    (@deadline $deadline:expr) => { $deadline };

    (@agrees) => { |_| Ok(()) };
    (@agrees $agrees:expr) => { $agrees };

    (@refused) => { None };
    (@refused $refused:expr) => { Some($refused) };

    (@secret) => { &[] };
    (@secret $secret:expr) => { $secret };

    (@wire str $p:ty) => { ::std::string::String };
    (@wire opt_str $p:ty) => { ::core::option::Option<::std::string::String> };
    (@wire slice $p:ty, $w:ty) => { ::std::vec::Vec<$w> };
    (@wire refer $p:ty, $w:ty) => { $w };
    (@wire value $p:ty) => { $p };

    (@to_wire str $a:ident) => { $a.to_owned() };
    (@to_wire opt_str $a:ident) => { $a.map(str::to_owned) };
    (@to_wire slice $a:ident) => { $a.to_vec() };
    (@to_wire refer $a:ident) => { $a.clone() };
    (@to_wire value $a:ident) => { $a };

    (@borrow str $e:expr) => { &$e };
    (@borrow opt_str $e:expr) => { $e.as_deref() };
    (@borrow slice $e:expr) => { &$e };
    (@borrow refer $e:expr) => { &$e };
    (@borrow value $e:expr) => { $e };
}

pub(crate) use contract;
