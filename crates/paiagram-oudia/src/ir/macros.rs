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

/// The magic macro that defines each intermediate representation struct.
macro_rules! new_ir {
    (
        $( #[$ir_attr:meta] )*
        $IrName:ident;
        $(
            $( #[$field_attr:meta] )*
            @[$Since:ident..=$Until:ident] $fld_name:ident:
                $FldMode:ident($FldTy:ty $(, $fld_init:expr)?) =>
                $AcsMode:ident($first_key:literal $(,$rest_key:literal)*; $parse_fn:expr)
        ),* $(,)?
    ) => {
        use $crate::versions::{Versioned, Field};
        use $crate::ast::QueryOud;

        $( #[$ir_attr] )* #[derive(Clone, Debug, PartialEq, Default)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub struct $IrName { $(
            $( #[$field_attr] )* #[doc(alias = $first_key)] $( #[doc(alias = $rest_key)] )*
            pub $fld_name: Field<$FldTy, $Since, $Until>,
        )* }

        impl TryFrom<Versioned<&[$crate::Ast<'_>]>> for $IrName {
            type Error = ();
            fn try_from(value: Versioned<&[$crate::Ast<'_>]>) -> std::result::Result<Self, Self::Error> {
                // equivalent to saying `$fld_name_is_uninit`
                $(new_ir!(@gen_ident_guard $fld_name $FldMode);)*
                let version_num = value.num();
                let ret = value.into_inner().iter().try_fold(Self::default(), |mut ret, node| {
                    new_ir!(@match ret node @acc[] $(
                        $fld_name: $FldMode => $AcsMode($first_key $(,$rest_key)*; $parse_fn)
                    )*);
                    Ok(ret)
                }).map_err(|_: ()| ())?; // todo: populate
                $(new_ir!(@finalize_ident $fld_name $FldMode $Since..=$Until version_num);)*
                Ok(ret)
            }
        }
    };
    (@gen_ident_guard $fld_name:ident Ident) => { let mut $fld_name: bool = true; };
    (@gen_ident_guard $fld_name:ident $Other:ident) => {};
    // stuff inside the match...
    (@match $ret:ident $node:ident @acc[$($acc:tt)*] ) => { // base case
        match $node.key() {
            $($acc)*
            _ => {} // Unknown key??
        }
    };
    (@match $ret:ident $node:ident @acc[$($acc:tt)*]
        $fld_name:ident: $FldMode:ident =>
        Custom($first_key:literal $(,$rest_key:literal)*; $parse_fn:expr) // we don't care!
        $($rest:tt)*) => {
        new_ir!(@match $ret $node @acc[$($acc)*] $($rest)*)
    };
    (@match $ret:ident $node:ident @acc[$($acc:tt)*]
        $fld_name:ident: $FldMode:ident =>
        $AcsMode:ident($first_key:literal $(,$rest_key:literal)*; $parse_fn:expr)
        $($rest:tt)*) => {
        new_ir!(@match $ret $node @acc[
            $($acc)*
            $first_key => {
                for (_, span, val) in new_ir!(@iter_path $node $AcsMode $($rest_key),*) {
                    new_ir!(@match_inner $ret $fld_name $FldMode $parse_fn(val)?)
                }
            }
        ] $($rest)*)
    };
    (@iter_path $node:ident Pair $($key:literal),*) => {
        std::iter::once($node)$(.query_all($key))*.filter_map($crate::Ast::pair)
    };
    (@iter_path $node:ident Object $($key:literal),*) => {
        std::iter::once($node)$(.query_all($key))*.filter_map($crate::Ast::object)
    };
    (@match_inner $ret:ident $fld_name:ident Ident $parsed:expr) => { if $fld_name {
        *$ret.$fld_name.get_mut_unchecked() = $parsed;
        $fld_name = false;
    }};
    // We only care about ident in this case
    (@finalize_ident $fld_name:ident Ident $Since:ident..=$Until:ident $version_num:ident) => {
        if $fld_name && ($Since::NUM..=$Until::NUM).contains(&$version_num) { return Err(()); }
    };
    (@finalize_ident $fld_name:ident $Other:ident $Since:ident..=$Until:ident) => { };
}

use crate::versions::*;

fn one(d: &str) -> std::result::Result<u32, ()> {
    Ok(10)
}

new_ir! {
    MyIr;
    @[S100..=S118] foo_bar: Ident(u32) => Pair("Uno", "Dos"; one),
    @[S100..=S118] name2: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name3: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name4: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name5: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name6: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name7: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name8: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name9: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name10: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name11: Ident(u32) => Pair("Trie"; one),
    @[S100..=S118] name12: Ident(u32) => Pair("Trie"; one),
}

#[cfg(test)]
mod foo {
    use crate::*;
    #[test]
    fn foo() {
        let pair = Ast::Pair("foo".into(), None, "bar".into());
        for this in Ast::Object("_".into(), None, ObjectBody(vec![pair])).query_all("foo") {
            dbg!(this);
        }
    }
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
            for (_, _, val) in val.iter()$(.query_all($key))*.filter_map($crate::ast::Ast::object) {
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
pub(crate) use new_ir;
