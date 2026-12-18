// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

use std::borrow::Cow;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use fluent::FluentResource;
use fluent::concurrent::FluentBundle as ConcurrentFluentBundle;
pub use fluent::{FluentArgs, FluentValue};

mod build;
pub use build::generate_string_definitions;

type Bundle = ConcurrentFluentBundle<FluentResource>;

/// Generate [`Language`] and its associated methods from the list of
/// available languages.
macro_rules! make_lang {
    {
        fallback = $fallback_code:literal;
        $($lang_code:literal, $native_name:literal;)*
    } => { paste::paste! {
        /// A language supported by Paiagram.
        #[repr(u32)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum Language {
            /// Follow the language requested by the operating system or browser.
            #[default]
            Auto = 0,
            $(
                #[doc = "Variant for "]
                #[doc = $native_name]
                [<$lang_code:camel>],
            )*
        }

        impl Language {
            /// All selectable languages, including [`Language::Auto`].
            pub const ALL: &'static [Self] = &[Self::Auto, $(Self::[<$lang_code:camel>],)*];
            /// Languages with embedded translation files, excluding [`Language::Auto`].
            pub const AVAILABLE: &'static [Self] = &[ $(Self::[<$lang_code:camel>],)* ];
            /// The fallback language used when a message is missing in another locale.
            pub const FALLBACK: Self = Self::[<$fallback_code:camel>];

            /// The BCP 47 language code, or `"auto"` for [`Language::Auto`].
            #[must_use]
            pub const fn lang_code(self) -> &'static str {
                match self {
                    Self::Auto => "auto",
                    $(Self::[<$lang_code:camel>] => $lang_code,)*
                }
            }

            /// The name of the language in that language.
            #[must_use]
            pub const fn native_name(self) -> &'static str {
                match self {
                    Self::Auto => "Auto",
                    $(Self::[<$lang_code:camel>] => $native_name,)*
                }
            }

            /// Find a concrete language by its language code.
            ///
            /// Returns `None` for unknown codes and for `"auto"`.
            #[must_use]
            pub fn from_lang_code(code: &str) -> Option<Self> {
                Self::AVAILABLE.iter().copied().find(|language| language.lang_code() == code)
            }

            /// Returns the current _displayed_ language, i.e., what's displayed in the UI, and not
            /// a generic "auto" identifier. This function may return [`Self::Auto`] in theory, but
            /// such cases are extremely rare, and usually indicates a bug in the program.
            #[must_use]
            pub fn curr_lang() -> Self {
                let num = CURR_LANG.load(Ordering::Relaxed);
                if num == Self::Auto as u32 {
                    return Self::Auto;
                }
                $(
                    if num == (Self::[<$lang_code:camel>] as u32) {
                        return Self::[<$lang_code:camel>];
                    }
                )*
                unreachable!();
            }

            /// Set this language as the global language.
            pub fn set_global(&self) {
                let locale = if *self == Self::Auto {
                    sys_locale::get_locale()
                        .map(|locale| locale.replace('_', "-"))
                        .and_then(|locale| Self::from_lang_code(&locale))
                        .unwrap_or(Self::FALLBACK)
                } else {
                    *self
                };
                CURR_LANG.store(locale as u32, Ordering::Relaxed);
            }

            /// The Fluent source for this language.
            fn ftl_source(self) -> &'static str {
                match self {
                    Self::Auto => unreachable!("Auto has no Fluent source"),
                    $(
                        Self::[<$lang_code:camel>] => {
                            include_str!(concat!("../locales/", $lang_code, "/paiagram.ftl"))
                        }
                    )*
                }
            }

            /// The lazily initialized Fluent bundle for this language.
            fn bundle(self) -> &'static Bundle {
                match self {
                    Self::Auto => Self::FALLBACK.bundle(),
                    $(
                        Self::[<$lang_code:camel>] => {
                            static BUNDLE: OnceLock<Bundle> = OnceLock::new();
                            BUNDLE.get_or_init(|| Self::[<$lang_code:camel>].load_bundle())
                        }
                    )*
                }
            }

            fn load_bundle(self) -> Bundle {
                let locale = self
                    .lang_code()
                    .parse()
                    .expect("built-in language codes are valid language identifiers");
                let mut bundle = ConcurrentFluentBundle::new_concurrent(vec![locale]);
                let resource = FluentResource::try_new(self.ftl_source().to_string())
                    .unwrap_or_else(|(_, errors)| {
                        panic!("failed to parse {} translations: {errors:?}", self.lang_code())
                    });
                bundle.add_resource(resource).unwrap_or_else(|errors| {
                    panic!("failed to load {} translations: {errors:?}", self.lang_code())
                });
                bundle
            }
        }

        impl std::fmt::Display for Language {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.lang_code())
            }
        }
    }};
}

make_lang! {
    fallback = "en-CA";
    "en-CA", "English (Canada)";
    "zh-Hans", "简体中文";
    "zh-Hant", "繁體中文";
    "ja-JP", "日本語";
}

pub fn init(lang: Language) {
    lang.set_global();
}

/// Formats a Fluent message using the current global language.
///
/// Falls back to [`Language::FALLBACK`] when the message is missing from the current locale, and
/// to the message ID itself when it is missing everywhere.
#[must_use]
pub fn format(message_id: &'static str, args: Option<&FluentArgs<'_>>) -> Cow<'static, str> {
    let language = match Language::curr_lang() {
        Language::Auto => Language::FALLBACK,
        language => language,
    };
    if let Some(formatted) = format_in(language, message_id, args) {
        return formatted;
    }
    if language != Language::FALLBACK
        && let Some(formatted) = format_in(Language::FALLBACK, message_id, args)
    {
        return formatted;
    }
    message_id.into()
}

fn format_in(
    language: Language,
    message_id: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<Cow<'static, str>> {
    let bundle = language.bundle();
    let message = bundle.get_message(message_id)?;
    let pattern = message.value()?;
    let mut errors = Vec::new();
    let formatted = bundle.format_pattern(&pattern, args, &mut errors);
    Some(formatted)
}

static CURR_LANG: AtomicU32 = AtomicU32::new(Language::Auto as u32);
