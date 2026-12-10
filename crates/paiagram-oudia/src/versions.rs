use std::cmp::Ordering;
use std::marker::PhantomData;

pub trait VersionOrd {
    const NUM: u32;
    const VERSION_STR: &'static str;
}

pub const fn version_cmp<A: VersionOrd, B: VersionOrd>() -> Ordering {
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
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal;
    } => { // base case
        mk_versions!(@emit $num => $Version => $Abbrv => $s);
        pub type Latest = $Version;
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        pub enum OuDiaVersion {
            $($EachVersion($EachVersion),)*
            $Version($Version),
        }
        pub struct UnknownVersion;
        impl std::str::FromStr for OuDiaVersion {
            type Err = UnknownVersion;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                $(if let Ok(v) = $EachVersion::from_str(s) {
                    return Ok(Self::$EachVersion(v))
                })*
                $Version::from_str(s).map(Self::$Version)
            }
        }
    };
    { // there's more...
        @collect[$($EachVersion:ident)*]
        $num:expr => $Version:ident => $Abbrv:ident => $s:literal;
        $($rest:tt)+
    } => {
        mk_versions!(@emit $num => $Version => $Abbrv => $s);
        mk_versions! {
            @collect[$($EachVersion)* $Version]
            ($num + 1) => $($rest)*
        }
    };
    (@emit $num:expr => $Version:ident => $Abbrv:ident => $s:literal) => {
        #[doc = "Version token for "]
        #[doc = $s]
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        pub struct $Version;
        pub(crate) type $Abbrv = $Version;

        #[allow(dead_code)]
        impl VersionOrd for $Version {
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
    @collect []
    0 => OuDia1_01  => O101 => "OuDia.1.01";
    OuDia1_02       => O102 => "OuDia.1.02";
    OuDiaSecond1_10 => S110 => "OuDiaSecond.1.10";
    OuDiaSecond1_11 => S111 => "OuDiaSecond.1.11";
    OuDiaSecond1_12 => S112 => "OuDiaSecond.1.12";
    OuDiaSecond1_13 => S113 => "OuDiaSecond.1.13";
    OuDiaSecond1_14 => S114 => "OuDiaSecond.1.14";
    OuDiaSecond1_15 => S115 => "OuDiaSecond.1.15";
    OuDiaSecond1_16 => S116 => "OuDiaSecond.1.16";
    OuDiaSecond1_17 => S117 => "OuDiaSecond.1.17";
    OuDiaSecond1_18 => S118 => "OuDiaSecond.1.18";
}

pub struct Field<Since: VersionOrd, Until: VersionOrd, T> {
    inner: T,
    /// Earliest version this field is valid. Inclusive.
    since: PhantomData<Since>,
    /// Latest version this field is valid. Inclusive.
    until: PhantomData<Until>,
}

impl<Since: VersionOrd, Until: VersionOrd, T> Field<Since, Until, T> {
    const VALID_RANGE: () =
        assert!(Since::NUM <= Until::NUM, "Field `Since` version must be <= `Until` version");

    pub const fn new(inner: T) -> Self {
        let () = Self::VALID_RANGE;
        Self { inner, since: PhantomData, until: PhantomData }
    }
}

impl<Since: VersionOrd, Until: VersionOrd, T> std::ops::DerefMut for Field<Since, Until, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl<Since: VersionOrd, Until: VersionOrd, T> std::ops::Deref for Field<Since, Until, T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
