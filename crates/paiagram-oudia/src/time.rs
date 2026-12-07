// SPDX-License-Identifier: MPL-2.0
use std::fmt::{Debug, Display};
use std::num::ParseIntError;
use std::ops;

use thiserror::Error;

use crate::ast::SerializeToOud;

/// A Time
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Time(i32);

impl ops::Add for Time {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0 + rhs.0)
    }
}

impl ops::Sub for Time {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0 - rhs.0)
    }
}

impl Debug for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour(), self.minute(), self.second())
    }
}

impl Display for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let h = self.hour();
        let m = self.minute();
        let s = self.second();
        if s == 0 { write!(f, "{h}{m:02}") } else { write!(f, "{h}{m:02}{s:02}") }
    }
}

#[derive(Error, Debug)]
pub enum ParseTimeError {
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("Invalid string length. Expected 3, 4, 5, or 6, got {0}")]
    InvalidLength(usize),
}

impl std::str::FromStr for Time {
    type Err = ParseTimeError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let len = s.len();
        let num: u32 = s.parse()?;
        match len {
            3 | 4 => {
                let m = num % 100;
                let h = num / 100 % 100;
                Ok(Time::from_hms(h as i32, m as i32, 0))
            }
            5 | 6 => {
                let s = num % 100;
                let m = num / 100 % 100;
                let h = num / 100 / 100 % 100;
                Ok(Time::from_hms(h as i32, m as i32, s as i32))
            }
            len => Err(ParseTimeError::InvalidLength(len)),
        }
    }
}

impl Time {
    pub const fn from_seconds(seconds: i32) -> Self {
        Self(seconds)
    }
    pub const fn from_hms(hour: i32, minute: i32, second: i32) -> Self {
        Self(hour * 3600 + minute * 60 + second)
    }
    pub fn hour(self) -> i32 {
        self.0 / 3600
    }
    pub fn minute(self) -> i32 {
        (self.0 % 3600) / 60
    }
    pub fn second(self) -> i32 {
        self.0 % 60
    }
    pub fn seconds(self) -> i32 {
        self.0
    }
}

impl SerializeToOud for Time {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(buf, "{}", self)
    }
}
