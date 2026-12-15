# Paiagram-i18n

Internationalization and localization resources for Paiagram.

## Fluent

Paiagram uses the Fluent format (<https://projectfluent.org/>) for localization.

The available languages are defined by [`AppLanguage`]. An additional
[`AppLanguage::Auto`] variant follows the language requested by the operating
system or browser and is resolved at runtime.
