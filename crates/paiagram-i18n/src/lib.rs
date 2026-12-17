// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

use std::borrow::Cow;
use std::sync::OnceLock;

pub use i18n_embed;
use i18n_embed::fluent::FluentLanguageLoader;
use i18n_embed::unic_langid::LanguageIdentifier;
use i18n_embed::{I18nAssets, I18nEmbedError, LanguageLoader};
pub use i18n_embed_fl::fl;

/// The Fluent translation domain used by Paiagram.
pub const DOMAIN: &str = "paiagram";

/// The fallback language used when no translation matches the request.
pub const FALLBACK_LANGUAGE: AppLanguage = AppLanguage::EnCa;

/// Generate [`AppLanguage`] and its associated methods from the list of
/// available languages.
macro_rules! make_lang {
    {
        $($lang_code:literal, $native_name:literal;)*
    } => { paste::paste! {
        /// A language supported by Paiagram.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum AppLanguage {
            /// Follow the language requested by the operating system or browser.
            #[default]
            Auto,
            $(
                #[doc = $native_name]
                [<$lang_code:camel>],
            )*
        }

        impl AppLanguage {
            /// All selectable languages, including [`AppLanguage::Auto`].
            pub const ALL: &'static [Self] = &[
                Self::Auto,
                $(Self::[<$lang_code:camel>],)*
            ];

            /// Languages with embedded translation files, excluding [`AppLanguage::Auto`].
            pub const AVAILABLE: &'static [Self] = &[
                $(Self::[<$lang_code:camel>],)*
            ];

            /// The BCP 47 language code, or `"auto"` for [`AppLanguage::Auto`].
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

            /// The language identifier for a concrete language.
            ///
            /// Returns `None` for [`AppLanguage::Auto`], which is resolved at runtime.
            #[must_use]
            pub fn language_identifier(self) -> Option<LanguageIdentifier> {
                if self == Self::Auto { None } else { Some(self.concrete_identifier()) }
            }

            /// Resolve this language to a concrete language identifier.
            ///
            /// [`AppLanguage::Auto`] is resolved against the languages requested by
            /// the platform, falling back to [`FALLBACK_LANGUAGE`] if none match.
            #[must_use]
            pub fn resolve(self) -> LanguageIdentifier {
                self.language_identifier().unwrap_or_else(resolve_auto)
            }

            fn concrete_identifier(self) -> LanguageIdentifier {
                self.lang_code()
                    .parse()
                    .expect("built-in language codes are valid language identifiers")
            }
        }

        impl std::fmt::Display for AppLanguage {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.lang_code())
            }
        }

        /// The Fluent locale files embedded at compile time.
        const EMBEDDED_LOCALES: &[(&str, &[u8])] = &[
            $(
                (
                    concat!($lang_code, "/paiagram.ftl"),
                    include_bytes!(concat!("../locales/", $lang_code, "/paiagram.ftl")),
                ),
            )*
        ];
    }};
}

make_lang! {
    "en-CA", "English (Canada)";
    "zh-Hans", "简体中文";
    "zh-Hant", "繁體中文";
    "ja-JP", "日本語";
}

/// Exposes the embedded `locales/{language}/{domain}.ftl` files.
struct LocaleAssets;

impl I18nAssets for LocaleAssets {
    fn get_files(&self, file_path: &str) -> Vec<Cow<'_, [u8]>> {
        EMBEDDED_LOCALES
            .iter()
            .find_map(|(path, data)| (*path == file_path).then_some(Cow::Borrowed(*data)))
            .into_iter()
            .collect()
    }

    fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
        Box::new(EMBEDDED_LOCALES.iter().map(|(path, _)| (*path).to_owned()))
    }
}

static LANGUAGE_LOADER: OnceLock<FluentLanguageLoader> = OnceLock::new();

/// The process-wide Fluent language loader.
///
/// The fallback language is loaded on first access.
///
/// # Panics
///
/// Panics if the fallback language file is missing or invalid.
#[must_use]
pub fn language_loader() -> &'static FluentLanguageLoader {
    LANGUAGE_LOADER.get_or_init(|| {
        let fallback = FALLBACK_LANGUAGE.concrete_identifier();
        let loader = FluentLanguageLoader::new(DOMAIN, fallback);
        loader.load_fallback_language(&LocaleAssets).expect("failed to load fallback language");
        loader
    })
}

/// Initialize localization by resolving [`AppLanguage::Auto`].
///
/// Returns the concrete language that was selected.
///
/// # Errors
///
/// Returns an error if the translations could not be loaded.
pub fn init() -> Result<LanguageIdentifier, I18nEmbedError> {
    set_language(AppLanguage::default())
}

/// Select the language used for translations.
///
/// [`AppLanguage::Auto`] resolves to the platform-requested language at call
/// time. Returns the concrete language that was selected.
///
/// # Errors
///
/// Returns an error if the translations could not be loaded.
pub fn set_language(language: AppLanguage) -> Result<LanguageIdentifier, I18nEmbedError> {
    let loader = language_loader();
    let fallback = FALLBACK_LANGUAGE.concrete_identifier();
    let mut requested = match language.language_identifier() {
        Some(identifier) => vec![identifier],
        None => requested_languages(),
    };
    if requested.is_empty() {
        requested.push(fallback.clone());
    }

    let selected = i18n_embed::select(loader, &LocaleAssets, &requested)?;
    if let Some(language) = selected.first() {
        return Ok(language.clone());
    }

    loader.load_fallback_language(&LocaleAssets)?;
    Ok(fallback)
}

/// The concrete language currently loaded.
#[must_use]
pub fn current_language() -> LanguageIdentifier {
    language_loader().current_language()
}

/// Translate a Fluent message using the global language loader.
///
/// This is a convenience wrapper around [`i18n_embed_fl::fl!`] following its
/// recommended static-loader pattern.
///
/// ```ignore
/// tr!("settings-language");
/// tr!("time-ago-minutes", count = count);
/// ```
// This implementation is a bit more complicated than the example provided by i18n_embed_fl to make
// rust-analyzer happy.
#[macro_export]
macro_rules! tr {
    ($message_id:literal) => {{
        $crate::fl!($crate::language_loader(), $message_id)
    }};
    ($message_id:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        $crate::fl!(
            $crate::language_loader(),
            $message_id,
            $($name = $value),+
        )
    }};
    ($message_id:literal, $args:expr $(,)?) => {{
        $crate::fl!($crate::language_loader(), $message_id, $args)
    }};
}

fn resolve_auto() -> LanguageIdentifier {
    let fallback = FALLBACK_LANGUAGE.concrete_identifier();
    let mut requested = requested_languages();
    if requested.is_empty() {
        return fallback;
    }
    if !requested.contains(&fallback) {
        requested.push(fallback.clone());
    }

    let loader = FluentLanguageLoader::new(DOMAIN, fallback.clone());
    match i18n_embed::select(&loader, &LocaleAssets, &requested) {
        Ok(selected) if !selected.is_empty() => selected[0].clone(),
        _ => fallback,
    }
}

#[cfg(target_arch = "wasm32")]
fn requested_languages() -> Vec<LanguageIdentifier> {
    i18n_embed::WebLanguageRequester::requested_languages()
}

#[cfg(not(target_arch = "wasm32"))]
fn requested_languages() -> Vec<LanguageIdentifier> {
    i18n_embed::DesktopLanguageRequester::requested_languages()
}
