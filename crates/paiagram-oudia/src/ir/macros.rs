// SPDX-License-Identifier: MPL-2.0
use super::Result;
use crate::ast::Ast;

/// How to access the AST to generate the value of type `T`. This enum is only for type checking,
/// and will not be compiled into the final crate.
///
/// AstAccessMode accepts a generic `T`, but T isn't directly the type
/// inside the IR `U`. If type `U` is `Vec<V>` or `Option<V>`, `T` will be the
/// type defined inside the outer wrapper, i.e. `V`.
///
/// The types will be determined using the macro [`ir`] defined in this crate.
#[allow(dead_code)]
pub enum AstAccessMode<'ast, 'src, T> {
    /// Access all [`Ast::Object`]s at the given key hierarchy.
    /// ```text
    /// foo.
    /// bar.
    /// baz=1
    /// .
    /// bar.
    /// baz=1
    /// .
    /// .
    /// baz=2
    /// ```
    /// `Object("foo", "bar", fn(..))` would extract all `bar` Objects, but not the last
    /// bar, since it is a Pair, not an object.
    Object(&'static [&'static str], fn(&'ast [Ast<'src>]) -> Result<T>),
    /// Similar to Object, but filters pairs. The last key is the key of the pair itself,
    /// while any preceding keys are treated as an object hierarchy to navigate through.
    /// Example: `Pair("foo", "bar", fn(..))`
    Pair(&'static [&'static str], fn(&'src str) -> Result<T>),
    /// Custom parse rule. Produce a value given the current AST.
    /// The keys in the first field is informational only. It only affects documentation generation.
    Custom(&'static [&'static str], fn(&'ast [Ast<'src>]) -> Result<T>),
}

/// How each field is stored in the IR.
#[allow(dead_code)]
pub enum IrFieldMode<T> {
    /// There're multiple occurrences of the value in the AST, so wrap the value in [`Vec`]
    Vec,
    /// Optional. Value would be wrapped in an [`Option`].
    Option,
    /// Identity. Stored as-is. Yields an error if value doesn't exist when parsing.
    Ident,
    /// Default. If the value is not present, store the default value.
    Default(fn() -> T),
}

/// Defines an intermediate representation (IR) chunk.
macro_rules! ir {
    {
        // IRs are named. Some of them may carry a lifetime to borrow from the AST.
        $( #[$ir_attr:meta] )*
        $IrName:ident;
        $(
            // IRs have fields. Each field has the following:
            // - a name, `$field_name:ident`
            // - a type, `$FieldTy:ty`
            // - a rule for parsing the field, `$access_mode:ident($($keys:literal),* , $parse_fn:path)`
            // Depending on how the rule is defined, we initialize the parsing procedure differently
            // in the macro.
            $( #[$field_attr:meta] )*
            $field_name:ident:
                $FieldWrapper:ident($FieldTy:ty $(, $field_init:expr)?) =>
                $access_mode:ident($($keys:literal),* , $parse_fn:path)
        ),* $(,)?
        $(@extra_serde_methods { $($extra_serde_methods:tt)* })?
    } => {
        $( #[$ir_attr] )*
        #[derive(Clone, Debug, PartialEq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub struct $IrName { $(
            $( #[$field_attr] )*
            #[doc = ir!(@emit_docs $access_mode($($keys),*))]
            $( #[doc(alias = $keys)] )*
            pub $field_name: ir!(@make_field_ty $FieldWrapper($FieldTy)),
        )* }

        impl<'ast, 'src: 'ast> TryFrom<&'ast [$crate::ast::Ast<'src>]> for $IrName {
            type Error = $crate::ir::error::ParseIrError;
            fn try_from(
                ast: &'ast [$crate::ast::Ast<'src>],
            ) -> std::result::Result<Self, Self::Error> {
                $(
                    // Type check the arguments so they match each access_mode in AstAccessMode
                    let _: $crate::ir::macros::AstAccessMode<'ast, 'src, $FieldTy>
                        = $crate::ir::macros::AstAccessMode::$access_mode(&[$($keys),*], $parse_fn);
                    // check the access_modes are valid
                    let _: $crate::ir::macros::IrFieldMode<$FieldTy>
                        = $crate::ir::macros::IrFieldMode::$FieldWrapper$(($field_init))?;
                    // Make sure there's no accident bindings
                    ir!(@custom_must_be_identity $FieldWrapper $access_mode);
                    // Initialize the variable to be used in the loop.
                    ir!(@init_var $field_name $FieldWrapper($FieldTy)
                        $access_mode([$($keys),*], $parse_fn) ast);
                )*
                for node in ast { $(
                    ir!(@if_arm node $field_name;
                        $FieldWrapper $access_mode([$($keys),*], $parse_fn));
                )* }
                $(ir!(@finalize_var $field_name $FieldWrapper
                    $access_mode([$($keys),*], $parse_fn) $($field_init)?);)*
                Ok(Self {$($field_name,)*})
            }
        }

        impl $crate::ast::serialize::SerializeToOud for $IrName {
            fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
                let $IrName { $( $field_name, )* } = &self;
                $( ir!(@serialize_var buf, $FieldWrapper($field_name)
                    $access_mode([$($keys),*], $parse_fn)); )*
                Ok(())
            }
            $($($extra_serde_methods)*)?
        }
    };

    // Rust is annoying
    (@emit_docs $_access_mode:ident($first_key:literal $(, $key:literal)*)) => {
        concat!("Also known as `", $first_key, $("`, `", $key,)* "`.")
    };

    // Check if Custom is accidentally paired with anything other than Ident
    (@custom_must_be_identity Ident Custom) => {};
    (@custom_must_be_identity $FieldWrapper:ident Custom) => {
        compile_error!("The `Custom` access mode access_mode can only be paired with `Ident`")
    };
    (@custom_must_be_identity $FieldWrapper:ident $access_mode:ident) => {};

    // Check each field's wrapper
    (@make_field_ty Ident($FieldTy:ty))               => { $FieldTy };
    (@make_field_ty Default($FieldTy:ty))             => { $FieldTy };
    (@make_field_ty $FieldWrapper:ident($FieldTy:ty)) => { $FieldWrapper<$FieldTy> };

    // Initialize the variables used in `from_ast_slice`
    (@init_var $name:ident Ident($_:ty) Custom([$($__:literal),* $(,)?], $func:path) $ast:expr) => {
        // return exit point
        let $name = $func($ast).map_err(|e| e.populate::<Self>(stringify!($name), None))?;
    };
    (@init_var $name:ident Ident($Ty:ty) $($_:tt)*)   => { let mut $name = Option::<$Ty>::None; };
    (@init_var $name:ident Default($Ty:ty) $($_:tt)*) => { let mut $name = Option::<$Ty>::None; };
    (@init_var $name:ident Vec($Ty:ty) $($_:tt)*)     => { let mut $name = Vec::<$Ty>::new(); };
    (@init_var $name:ident Option($Ty:ty) $($_:tt)*)  => { let mut $name = Option::<$Ty>::None; };

    // if arms
    (@if_arm $node:ident $name:ident; Ident Custom($($_:tt)*)) => {};
    (@if_arm // Object, single key
        $node:ident $name:ident;
        $FieldWrapper:ident Object([$key:literal $(,)?], $func:path)) => {
        if let $crate::ast::Ast::Object(key, span, val) = $node && key == $key {
            ir!(@if_arm_inner span.clone(), val.as_ref(), $name; $FieldWrapper $func);
            continue;
        }
    };
    (@if_arm // Object, nested key hierarchy
        $node:ident $name:ident;
        $FieldWrapper:ident Object([$first_key:literal, $($key:literal),+ $(,)?], $func:path)) => {
        if let $crate::ast::Ast::Object(key, span, val) = $node && key == $first_key {
            use $crate::ast::QueryOud;
            for (_, _, val) in val$(.query_all($key))*.filter_map($crate::ast::Ast::object) {
                ir!(@if_arm_inner span.clone(), val.as_ref(), $name; $FieldWrapper $func);
            }
            continue;
        }
    };
    (@if_arm // Pair, single key
        $node:ident $name:ident;
        $FieldWrapper:ident Pair([$key:literal $(,)?], $func:path)) => {
        if let $crate::ast::Ast::Pair(key, span, val) = $node && key == $key {
            ir!(@if_arm_inner span.clone(), val.as_ref(), $name; $FieldWrapper $func);
            continue;
        }
    };
    (@if_arm // Pair, nested key hierarchy
        $node:ident $name:ident;
        $FieldWrapper:ident Pair([$first_key:literal, $($key:literal),+ $(,)?], $func:path)) => {
        if let $crate::ast::Ast::Object(key, _, val) = $node && key == $first_key {
            use $crate::ast::QueryOud;
            for (_, span, val) in val$(.query_all($key))*.filter_map($crate::ast::Ast::pair) {
                ir!(@if_arm_inner span.clone(), val, $name; $FieldWrapper $func);
            }
            continue;
        }
    };
    (@if_arm_inner $span:expr, $val:expr, $name:ident; Vec $func:expr) => {
        // return exit point
        $name.push($func($val).map_err(|e| e.populate::<Self>(stringify!($name), $span))?);
    };
    (@if_arm_inner $span:expr, $val:expr, $name:ident; $OptionOrIdent:ident $func:expr) => {
        // return exit point
        if $name.is_none() {
            $name = Some($func($val).map_err(|e| e.populate::<Self>(stringify!($name), $span))?);
        }
    };

    // finalize the variables
    (@finalize_var $name:ident Ident Custom($($_:tt)*)) => {}; // do nothing
    (@finalize_var $name:ident Ident $_:ident([$first_key:literal $($__:tt)*], $__parse:path)) => {
        let $name = $name.ok_or($crate::ir::error::ParseIrError {
            ir_struct: Some(std::any::type_name::<Self>()),
            field: Some(stringify!($name)),
            line_span: None,
            source: $crate::ir::error::ParseIrErrorKind::MissingField($first_key),
        })?;
    };
    (@finalize_var $name:ident Default $_:ident($($__:tt)*) $init:expr) => {
        let $name = $name.unwrap_or_else($init);
    };
    (@finalize_var $name:ident Vec $_:ident($($__:tt)*))    => {}; // do nothing
    (@finalize_var $name:ident Option $_:ident($($__:tt)*)) => {}; // do nothing

    // Serialize the variables
    (@serialize_var $buf:expr, Ident($name:ident) Custom($($__:tt)*)) => {
        $crate::ast::serialize::SerializeToOud::serialize_oud_to(&$name, $buf)?;
    };
    (@serialize_var
        $buf:expr, $FieldWrapper:ident($name:ident)
        $variant:ident([$($key:literal),* $(,)?], $parse:path)) => {
        let keys: &[&str] = &[$($key),*];
        let (last, rest) = keys.split_last().unwrap();
        for key in rest {
            $buf.write_all(key.as_bytes())?;
            $buf.write_all(b".\n")?;
        }
        ir!(@serialize_scalar $buf, $FieldWrapper($name) $variant(last));
        for _ in rest {
            $buf.write_all(b".\n")?;
        }
    };
    (@serialize_scalar $buf:expr, Option($name:ident) $variant:ident($key:expr)) => {
        if let Some($name) = $name {
            ir!(@serialize_var_inner $buf, $name $variant($key));
        }
    };
    (@serialize_scalar $buf:expr, Vec($name:ident) $variant:ident($key:expr)) => {
        for $name in $name.iter() {
            ir!(@serialize_var_inner $buf, $name $variant($key));
        }
    };
    (@serialize_scalar $buf:expr, $FieldWrapper:ident($name:ident) $variant:ident($key:expr)) => {
        ir!(@serialize_var_inner $buf, $name $variant($key));
    };
    (@serialize_var_inner $buf:expr, $name:ident Pair($key:expr)) => {
        $buf.write_all($key.as_bytes())?;
        $buf.write_all(b"=")?;
        $crate::ast::serialize::SerializeToOud::serialize_oud_to($name, $buf)?;
        $buf.write_all(b"\n")?;
    };
    (@serialize_var_inner $buf:expr, $name:ident Object($key:expr)) => {
        $buf.write_all($key.as_bytes())?;
        $buf.write_all(b".\n")?;
        $crate::ast::serialize::SerializeToOud::serialize_oud_to($name, $buf)?;
        $buf.write_all(b".\n")?;
    };
}

/// Defines an enum. Each variant corresponds to a string
macro_rules! ir_enum {
    {
        $( #[$ir_attr:meta] )*
        $IrName:ident;
        $(
            $( #[$variant_attr:meta] )*
            $Variant:ident => $key:expr
        ),* $(,)*
    } => {
        $( #[$ir_attr] )*
        #[derive(Clone, Debug, PartialEq, Copy)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub enum $IrName { $(
            $( #[$variant_attr] )*
            #[doc = concat!("Also known as `", $key, "`")]
            #[doc(alias = $key)]
            $Variant,
        )* }
        impl std::str::FromStr for $IrName {
            type Err = $crate::ir::error::ParseIrErrorKind;
            fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
                $(
                    if s == $key {
                        return Ok(Self::$Variant);
                    }
                )*
                Err($crate::ir::error::ParseIrErrorKind::ParseEnumError(
                    &[$($key),*],
                    s.to_string(),
                ))
            }
        }
        impl $crate::ast::serialize::SerializeToOud for $IrName {
            fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
                let key = match self { $(
                    Self::$Variant => $key,
                )* };
                buf.write_all(key.as_bytes())
            }
        }
    };
}

pub(crate) use ir;
pub(crate) use ir_enum;
