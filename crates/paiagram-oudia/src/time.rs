// SPDX-License-Identifier: MPL-2.0
use std::fmt::{Debug, Display};
use std::num::ParseIntError;

use derive_more::{Add, AddAssign, Sub, SubAssign};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A Time
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Add, AddAssign, Sub, SubAssign, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Time(i32);

impl Debug for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour(), self.minute(), self.second())
    }
}

impl Display for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = self.second();
        if s == 0 {
            write!(f, "{}{:02}", self.hour(), self.minute())
        } else {
            write!(f, "{}{:02}{:02}", self.hour(), self.minute(), s)
        }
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
        let time = match len {
            3 | 4 | 5 | 6 => {
                let s = num % 100;
                let m = num / 100 % 100;
                let h = num / 100 / 100 % 100;
                Time::from_hms(h as i32, m as i32, s as i32)
            }
            len => return Err(ParseTimeError::InvalidLength(len)),
        };
        Ok(time)
    }
}

impl Time {
    pub const fn from_seconds(seconds: i32) -> Self {
        Self(seconds)
    }
    pub const fn from_hms(hour: i32, minute: i32, second: i32) -> Self {
        Self(hour * 3600 + minute * 60 + second)
    }
}

impl Time {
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

impl Time {
    #[deprecated]
    pub fn to_oud_string(self) -> String {
        let s = self.second();
        if s == 0 {
            format!("{}{:02}", self.hour(), self.minute())
        } else {
            format!("{}{:02}{:02}", self.hour(), self.minute(), s)
        }
    }
    #[deprecated]
    pub fn from_oud_str(s: &str) -> Result<Self, ParseIntError> {
        match s.len() {
            3 => {
                let h = s[0..1].parse::<i32>()?;
                let m = s[1..3].parse::<i32>()?;
                Ok(Time(h * 3600 + m * 60))
            }
            4 => {
                let h = s[0..2].parse::<i32>()?;
                let m = s[2..4].parse::<i32>()?;
                Ok(Time(h * 3600 + m * 60))
            }
            5 => {
                let h = s[0..1].parse::<i32>()?;
                let m = s[1..3].parse::<i32>()?;
                let sec = s[3..5].parse::<i32>()?;
                Ok(Time(h * 3600 + m * 60 + sec))
            }
            6 => {
                let h = s[0..2].parse::<i32>()?;
                let m = s[2..4].parse::<i32>()?;
                let sec = s[4..6].parse::<i32>()?;
                Ok(Time(h * 3600 + m * 60 + sec))
            }
            _ => "invalid".parse::<i32>().map(Time),
        }
    }
}
