// SPDX-License-Identifier: MPL-2.0
//! # Version Representations
//!
//! Both `.oud` and `.oud2` are long-standing formats that have stood the test of time. While `.oud`
//! stopped evolving when OuDia development ended, OuDiaSecond is still regularly updated by its
//! author, and its save format, `.oud2`, continues to evolve alongside it.
//!
//! As a result of many years of evolution, much information in `.oud` and `.oud2` IR are shared,
//! and many versions only differ by a few fields. To accommodate this, and to prevent parsing and
//! outputting invalid states, Paiagram-OuDia encodes version information in struct fields. _Version
//! information_ is represented by the _version tokens_ listed in this module, e.g.,
//! [`OuDiaSecond1_18`] and [`OuDia1_02`]. A special version token is [`Latest`], which is a type
//! alias to the latest version token.
//!
//! ## When, Where, and Why to Use the Token
//!
//! You should use the version token when querying, mutating, and especially serializing the data.
//! Each version token limits the caller's ability to read and mutate data to what is covered by
//! this specific version. For example, the caller may use the [`OuDia1_02`] token to read and
//! mutate trips' time, but not their operations, as operations are OuDiaSecond exclusive and don't
//! exist in OuDia!
//!
//! The version token also helps controlling the serialization process. If you use the version token
//! [`OuDia1_02`] when serializing, you will get a nice little Shift-JIS encoded .oud file, that
//! only serializes the contents covered by that version. Therefore, there won't be any `OTRessya`
//! or `OperationXXA` fields in the final output. If you use any of the `OuDiaSecond` tokens, say,
//! [`OuDiaSecond1_04`], you will get a UTF-8-with-[BOM] encoded file that opens painlessly in the
//! latest version of `OuDiaSecond`.
//!
//! [BOM]: https://en.wikipedia.org/wiki/Byte_order_mark
//!
//! Each IR struct's field is in the form [`Field<T, SinceVersion, UntilVersion>`]
//! - `T` is the underlying type of the field. For example, if `T` is [`u32`], the field will behave
//!   like a [`u32`]. If `T` is a [`String`], the field will behave like a [`String`].
//! - `SinceVersion` shows the version the field was introduced.
//! - `UntilVersion` shows the last version the field was available. In many cases, `UntilVersion`
//!   will be `Latest`, which means it is available until the current latest version.
//!
//! The version token information is completely erased at _runtime_, and only serves as a compile
//! time proof. It doesn't slow down your code, which is a nice property to have. If you try to
//! write an invalid field into an IR that is locked to a certain version, for example, writing to a
//! field that's only available after [`OuDiaSecond1_10`] while the struct is locked at
//! [`OuDia1_02`], the compiler will stop you from doing so. Errors at _compile time_ are always
//! better than error at _runtime_ 😄.
//!
//! ## Friction
//!
//! It's worth mentioning that, while the compile time checks are virtually free, this method
//! doesn't come without any cost. The most obvious downside is it requires writing a ridiculous
//! amount of `.into()` calls when constructing IR structs, as Rust can't automatically turn a type
//! `T` into [`Field<T, Since, Until>`] without you explicitly telling the compiler to cast the
//! value. _Extracting_ values also require using the [`Field::into_inner`] method.
//!
//! If you ever only want to read from a file and get its content regardless of the version, you
//! can use the `into_latest` method on each IR struct to force convert the IR into the latest
//! version. However, when you serialize your contents, **ALWAYS LOCK TO A SPECIFIC VERSION!**

use std::cmp::Ordering;
use std::marker::PhantomData;

mod sealed {
    pub trait Sealed {}
}

/// How to compare the version
pub trait Version: sealed::Sealed {
    #[doc(hidden)]
    const NUM: u32;
    /// The version's string representation, e.g. `OuDiaSecond.1.12`.
    const VERSION_STR: &'static str;
}

pub const fn version_cmp<A: Version, B: Version>() -> Ordering {
    if A::NUM < B::NUM {
        Ordering::Less
    } else if A::NUM > B::NUM {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

macro_rules! mk_versions {
    {
        @collect[$($EachVersion:ident)*]
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $link:literal;
    } => { // base case
        mk_versions!(@emit $num => $Version => $Abbrv => $s => $link);
        pub type Latest = $Version;
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        pub enum OuDiaVersion {
            $($EachVersion($EachVersion),)*
            $Version($Version),
        }
        /// The parser does not know this version
        pub struct UnknownVersion;
        impl std::str::FromStr for OuDiaVersion {
            type Err = UnknownVersion;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($EachVersion::VERSION_STR => Ok(Self::$EachVersion($EachVersion)),)*
                    $Version::VERSION_STR => Ok(Self::$Version($Version)),
                    _ => Err(UnknownVersion)
                }
            }
        }
    };
    { // there's more...
        @collect[$($EachVersion:ident)*]
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $link:literal;
        $($rest:tt)+
    } => {
        mk_versions!(@emit $num => $Version => $Abbrv => $s => $link);
        mk_versions! {
            @collect[$($EachVersion)* $Version]
            ($num + 1) => $($rest)*
        }
    };
    (@emit $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $link:literal) => {
        #[doc = concat!(
            "Token for save format [`", $s, "`](", $link, ").",
        )]
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        pub struct $Version;
        #[allow(dead_code)]
        pub(crate) type $Abbrv = $Version;

        impl sealed::Sealed for $Version {}

        #[allow(dead_code)]
        impl Version for $Version {
            const NUM: u32 = $num;
            const VERSION_STR: &'static str = $s;
        }

        impl std::str::FromStr for $Version {
            type Err = UnknownVersion;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                if s == Self::VERSION_STR {
                    Ok(Self)
                } else {
                    Err(UnknownVersion)
                }
            }
        }
    }
}

mk_versions! {
    @collect [] 0 =>
    OuDia1_00       => O100 => "OuDia.1.00"       => "https://example.com";
    OuDia1_01       => O101 => "OuDia.1.01"       => "https://example.com";
    OuDia1_02       => O102 => "OuDia.1.02"       => "https://example.com";
    OuDiaSecond1_00 => S100 => "OuDiaSecond.1.00" => "https://example.com";
    OuDiaSecond1_01 => S101 => "OuDiaSecond.1.01" => "https://example.com";
    OuDiaSecond1_02 => S102 => "OuDiaSecond.1.02" => "https://example.com";
    OuDiaSecond1_03 => S103 => "OuDiaSecond.1.03" => "https://example.com";
    OuDiaSecond1_04 => S104 => "OuDiaSecond.1.04" => "https://example.com";
    OuDiaSecond1_05 => S105 => "OuDiaSecond.1.05" => "https://example.com";
    OuDiaSecond1_06 => S106 => "OuDiaSecond.1.06" => "https://example.com";
    OuDiaSecond1_07 => S107 => "OuDiaSecond.1.07" => "https://example.com";
    OuDiaSecond1_08 => S108 => "OuDiaSecond.1.08" => "https://example.com";
    OuDiaSecond1_09 => S109 => "OuDiaSecond.1.09" => "https://example.com";
    OuDiaSecond1_10 => S110 => "OuDiaSecond.1.10" => "https://example.com";
    OuDiaSecond1_11 => S111 => "OuDiaSecond.1.11" => "https://example.com";
    OuDiaSecond1_12 => S112 => "OuDiaSecond.1.12" => "https://example.com";
    OuDiaSecond1_13 => S113 => "OuDiaSecond.1.13" => "https://example.com";
    OuDiaSecond1_14 => S114 => "OuDiaSecond.1.14" => "https://example.com";
    OuDiaSecond1_15 => S115 => "OuDiaSecond.1.15" => "https://example.com";
    OuDiaSecond1_16 => S116 => "OuDiaSecond.1.16" => "https://example.com";
    OuDiaSecond1_17 => S117 => "OuDiaSecond.1.17" => "https://example.com";
    OuDiaSecond1_18 => S118 => "OuDiaSecond.1.18" => "https://example.com";
}

/// A field in an IR struct.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Field<T, Since: Version = OuDia1_02, Until: Version = Latest> {
    /// The inner field
    #[cfg_attr(feature = "serde", serde(flatten))]
    inner: T,
    /// Earliest version this field is valid. Inclusive.
    #[cfg_attr(feature = "serde", serde(skip))]
    since: PhantomData<Since>,
    /// Latest version this field is valid. Inclusive.
    #[cfg_attr(feature = "serde", serde(skip))]
    until: PhantomData<Until>,
}

impl<T, Since: Version, Until: Version> Field<T, Since, Until> {
    const VALID_RANGE: () =
        assert!(Since::NUM <= Until::NUM, "Field `Since` version must be <= `Until` version");

    /// Create a new instance of this field
    pub const fn new(inner: T) -> Self {
        let () = Self::VALID_RANGE;
        Self { inner, since: PhantomData, until: PhantomData }
    }

    /// Extract the underlying value
    pub fn into_inner(self) -> T {
        self.inner
    }

    /// Force parse the field as the latest version.
    ///
    /// This might introduce unwanted effects, e.g., a deprecated field might pop up in this case.
    /// However, it works well if you only need to query some fields.
    pub fn into_latest(self) -> Field<T, Latest, Latest> {
        self.into_version::<Latest>()
    }

    /// Pushes the field into a specific version
    ///
    /// This might introduce unwanted effects, e.g., a deprecated field might pop up in this case.
    pub fn into_version<V: Version>(self) -> Field<T, V, V> {
        Field::<T, V, V>::new(self.inner)
    }
}

impl<T, Since: Version, Until: Version> From<T> for Field<T, Since, Until> {
    fn from(inner: T) -> Self {
        Self::new(inner)
    }
}
