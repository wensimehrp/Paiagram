# Paiagram-i18n

Internationalization and localization resources for Paiagram.

## Fluent

Paiagram uses the Fluent format (<https://projectfluent.org/>) for localization.

Available languages are defined by [`Language`]. An additional
[`Language::Auto`] variant follows the language requested by the operating
system or browser and is resolved at runtime.

## Ergonomics

The crate exposes [`build::generate_string_definitions`]. The crate consumer should call the 
function in their `build.rs` file and include the generated file in their code. See the function for
more details. This has a number of benefits:
- Each unused string emits an error.
- Strings become type-checked functions. It's also impossible to call an invalid string.
- Less dependencies!
- Potentially less allocations.
