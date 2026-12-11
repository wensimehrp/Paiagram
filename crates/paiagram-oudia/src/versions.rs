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
//! alias to the latest version token. You can refer to [akashiyaki01c's list] for each version's
//! differences.
//!
//! [akashiyaki01c's list]: https://github.com/akashiyaki01c/oudia-rs/blob/master/docs/formats.md
//!
//! ## When, Where, and Why to Use the Token
//!
//! You should use the version token when querying, mutating, and especially serializing the data.
//! Each version token limits the caller's ability to read and mutate data to what is covered by
//! this specific version. For example, the caller may use the [`OuDia1_02`] token to read and
//! mutate trips' time, but not their operations, as operations are OuDiaSecond exclusive and don't
//! exist in OuDia!
//!
//! Version token information is completely erased at _runtime_, and only serves as a compile
//! time proof. It doesn't slow down your code, which is a nice property to have. If you try to
//! write data into a field that is locked to a certain range with an invalid token, for example,
//! writing to a field that's only available after [`OuDiaSecond1_10`] with the token [`OuDia1_02`],
//! the compiler (or LSP) will stop and produce an error. Errors at _compile time_ are always better
//! than error at _runtime_ 😄.
//!
//! The version token helps controlling the serialization process. If you use the version token
//! [`OuDia1_02`] when serializing, you will get a nice little Shift-JIS encoded .oud file that only
//! contains the contents covered by that specific version. Therefore, there won't be any `OTRessya`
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
//!   will be [`Latest`], which means it is available until the current latest version.
//!
//! ## Friction
//!
//! It's worth mentioning that, while the compile time checks are virtually free, this method
//! doesn't come without any cost. You are forced to use getters and setters on fields that are
//! already public, which could be pretty verbose - think of it as treating with a versioned
//! [`Option`] that extracts info at compile time.
//!
//! If you only ever want to read from a file and get its content regardless of the version, you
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

/// Compare two versions
pub const fn version_cmp<A: Version, B: Version>() -> Ordering {
    if A::NUM < B::NUM {
        Ordering::Less
    } else if A::NUM > B::NUM {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Checks of the specified version is in the range Start..=End.
pub const fn is_in_range<Start: Version, End: Version, V: Version>() -> bool {
    Start::NUM <= V::NUM && V::NUM <= End::NUM
}

macro_rules! mk_versions {
    {
        @collect[$($EachVersion:ident)*]
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $date:literal => $link:literal;
    } => { // base case
        mk_versions!(@emit $num => $Version => $Abbrv => $s => $date => $link);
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

        pub enum Versioned<T> {
            $($EachVersion(T),)*
            $Version(T),
        }

        impl<T> Versioned<T> {
            pub fn into_inner(self) -> T {
                match self {
                    $(Self::$EachVersion(inner) => inner,)*
                    Self::$Version(inner) => inner,
                }
            }
            pub fn num(&self) -> u32 {
                match self {
                    $(Self::$EachVersion(_) => $EachVersion::NUM,)*
                    Self::$Version(_) => $Version::NUM,
                }
            }
        }
    };
    { // there's more...
        @collect[$($EachVersion:ident)*]
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $date:literal => $link:literal;
        $($rest:tt)+
    } => {
        mk_versions!(@emit $num => $Version => $Abbrv => $s => $date => $link);
        mk_versions! {
            @collect[$($EachVersion)* $Version]
            ($num + 1) => $($rest)*
        }
    };
    (@emit $num:expr => $Version:ident => $Abbrv:ident => $s:literal => $date:literal => $link:literal) => {
        #[doc = concat!(
            "Token for save format [`", $s, "`](", $link, ").",
            " (Released ", $date, ")",
        )]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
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
    // version      => abbr => liternal name      => release date => link
    OuDia1_00       => O100 => "OuDia.1.00"       => "2009-07-12" => "https://web.archive.org/web/20250831042417/http://take-okm.a.la9.jp/oudia/oudia_manual/c92_change/change.html";
    OuDia1_01       => O101 => "OuDia.1.01"       => "2010-09-26" => "https://web.archive.org/web/20250831042417/http://take-okm.a.la9.jp/oudia/oudia_manual/c92_change/change.html";
    OuDia1_02       => O102 => "OuDia.1.02"       => "2012-07-22" => "https://web.archive.org/web/20250831042417/http://take-okm.a.la9.jp/oudia/oudia_manual/c92_change/change.html";
    OuDiaSecond1_00 => S100 => "OuDiaSecond.1.00" => "2017-04-21" => "https://oudiasecond.seesaa.net/article/449202707.html";
    OuDiaSecond1_01 => S101 => "OuDiaSecond.1.01" => "2017-10-12" => "https://oudiasecond.seesaa.net/article/454124419.html";
    // No dedicated 1.02 article; link the article that starts at 1.02.
    OuDiaSecond1_02 => S102 => "OuDiaSecond.1.02" => "2018-02-28" => "https://oudiasecond.seesaa.net/article/457223251.html";
    OuDiaSecond1_03 => S103 => "OuDiaSecond.1.03" => "2018-02-28" => "https://oudiasecond.seesaa.net/article/457223251.html";
    OuDiaSecond1_04 => S104 => "OuDiaSecond.1.04" => "2018-05-14" => "https://oudiasecond.seesaa.net/article/459366976.html";
    OuDiaSecond1_05 => S105 => "OuDiaSecond.1.05" => "2018-10-14" => "https://oudiasecond.seesaa.net/article/462179039.html";
    // No dedicated 1.06 article; released format jumps from 1.05 to 1.07.
    OuDiaSecond1_06 => S106 => "OuDiaSecond.1.06" => "2019-07-11" => "https://oudiasecond.seesaa.net/article/467843165.html";
    OuDiaSecond1_07 => S107 => "OuDiaSecond.1.07" => "2019-07-11" => "https://oudiasecond.seesaa.net/article/467843165.html";
    OuDiaSecond1_08 => S108 => "OuDiaSecond.1.08" => "2019-12-23" => "https://oudiasecond.seesaa.net/article/472787145.html";
    OuDiaSecond1_09 => S109 => "OuDiaSecond.1.09" => "2020-03-16" => "https://oudiasecond.seesaa.net/article/474076133.html";
    OuDiaSecond1_10 => S110 => "OuDiaSecond.1.10" => "2021-04-19" => "https://oudiasecond.seesaa.net/article/481081211.html";
    OuDiaSecond1_11 => S111 => "OuDiaSecond.1.11" => "2021-05-30" => "https://oudiasecond.seesaa.net/article/481748971.html";
    OuDiaSecond1_12 => S112 => "OuDiaSecond.1.12" => "2021-09-16" => "https://oudiasecond.seesaa.net/article/483445182.html";
    OuDiaSecond1_13 => S113 => "OuDiaSecond.1.13" => "2022-02-22" => "https://oudiasecond.seesaa.net/article/485711374.html";
    // No dedicated 1.14 article; link the article that starts at 1.14.
    OuDiaSecond1_14 => S114 => "OuDiaSecond.1.14" => "2024-10-21" => "https://oudiasecond.seesaa.net/article/505315427.html";
    OuDiaSecond1_15 => S115 => "OuDiaSecond.1.15" => "2024-10-21" => "https://oudiasecond.seesaa.net/article/505315427.html";
    OuDiaSecond1_16 => S116 => "OuDiaSecond.1.16" => "2025-07-07" => "https://oudiasecond.seesaa.net/article/516816382.html";
    OuDiaSecond1_17 => S117 => "OuDiaSecond.1.17" => "2026-05-02" => "https://oudiasecond.seesaa.net/article/520583382.html";
    OuDiaSecond1_18 => S118 => "OuDiaSecond.1.18" => "2026-08-27" => "https://oudiasecond.seesaa.net/article/521431331.html";
}

/// A field in an IR struct.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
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

macro_rules! invalid_version_hint {
    () => {
        concat!(
            "The version token you passed in isn't in this field's acceptable range; ",
            "i.e., this field is either introduced after your specified version, ",
            "or it was deprecated before your version. ",
            "Consider using a version token that is between this field's valid range.",
        )
    };
}

impl<T, Since: Version, Until: Version> Field<T, Since, Until> {
    const RANGE_IS_VALID: () =
        assert!(Since::NUM <= Until::NUM, "Field `Since` version must be <= `Until` version");

    /// Create a new instance of this field
    pub const fn new(inner: T) -> Self {
        let _ = Self::RANGE_IS_VALID;
        Self { inner, since: PhantomData, until: PhantomData }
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

    /// Get a reference of the field's data with the version token.
    pub fn get<V: Version>(&self, _v: V) -> &T {
        const { assert!(is_in_range::<Since, Until, V>(), invalid_version_hint!()) };
        &self.inner
    }

    /// Get a mutable reference of the field's data with the version token.
    pub fn get_mut<V: Version>(&mut self, _v: V) -> &mut T {
        const { assert!(is_in_range::<Since, Until, V>(), invalid_version_hint!()) };
        &mut self.inner
    }

    /// Get a mutable reference of the field's data. Does not check the version token.
    pub(crate) fn get_mut_unchecked(&mut self) -> &mut T {
        &mut self.inner
    }

    /// Set the field's data and discard the return value
    pub fn set<V: Version>(&mut self, v: V, data: T) {
        *self.get_mut::<V>(v) = data
    }

    /// Replace the field's data with new data and return the original value;
    pub fn replace<V: Version>(&mut self, v: V, data: T) -> T {
        const { assert!(is_in_range::<Since, Until, V>(), invalid_version_hint!()) };
        std::mem::replace(self.get_mut::<V>(v), data)
    }
}

impl<T, Since: Version, Until: Version> From<T> for Field<T, Since, Until> {
    fn from(inner: T) -> Self {
        Self::new(inner)
    }
}

/// ```compile_fail
/// use paiagram_oudia::versions::*;
///
/// struct InvalidStruct {
///     foo: Field<u32, Latest, OuDia1_00>,
/// }
///
/// let foo = InvalidStruct {
///     foo: Field::new(21),
/// };
/// ```
///
/// ```compile_fail
/// use paiagram_oudia::versions::*;
///
/// struct Foo {
///     foo: Field<u32, OuDiaSecond1_10, OuDiaSecond1_18>,
/// }
/// let foo = Foo { foo: 100.into() };
/// let a = foo.foo.get::<O102>();
/// dbg!(a);
/// ```
#[doc(hidden)]
const _: () = ();
