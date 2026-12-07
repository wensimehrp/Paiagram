// SPDX-License-Identifier: MPL-2.0
//! An _operation_ is extra actions a trip performs after arriving at or before departing from a
//! station. Operations are OuDiaSecond only. OuDia does not have operations.

use std::fmt::Display;
use std::num::ParseIntError;
use std::str::FromStr;

use ecow::EcoString;
use thiserror::Error;

use super::op_field_type::OpFieldType;
use crate::Time;
use crate::ast::SerializeToOud;
use crate::time::ParseTimeError;

pub trait Operation: SerializeToOud {
    fn couple_operations(&self) -> Option<&Vec<DepartureOp>>;
    fn couple_operations_mut(&mut self) -> Option<&mut Vec<DepartureOp>>;
    fn decouple_operations(&self) -> Option<&Vec<ArrivalOp>>;
    fn decouple_operations_mut(&mut self) -> Option<&mut Vec<ArrivalOp>>;
}

#[derive(Error, Debug)]
pub enum ParseOperationError {
    #[error("Operation is empty")]
    Empty,
    #[error("Expected 0, 1, 2, 3, 4, 5, or 6, got {0}")]
    InvalidOperationType(EcoString),
    #[error("Expected {0} arguments; got {1}")]
    InsufficientArgumentCount(usize, usize),
    #[error("Expected {0:?}; got {1}")]
    ParseEnumError(&'static [&'static str], EcoString),
    #[error("Failed to parse time: {0}")]
    ParseTimeError(#[from] ParseTimeError),
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
}

macro_rules! op {
    {
        $( #[$op_attrs:meta] )*
        $OpName:ident;
        $(
            $OpVariant:ident {
                $( $field:ident: $FieldTy:ty ),* ,
                $( @default $default_field:ident: $DefaultFieldTy:ty ),* $(,)?
            } = $enum_val:expr
        ),* $(,)?
    } => {
        $( #[$op_attrs] )*
        #[derive(Clone, Debug, PartialEq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[repr(u32)]
        pub enum $OpName { $(
            $OpVariant {
                $( $field: $FieldTy, )*
                $( $default_field: $DefaultFieldTy, )*
            } = $enum_val,
        )* }

        impl FromStr for $OpName {
            type Err = ParseOperationError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                if s.is_empty() {
                    return Err(ParseOperationError::Empty);
                }
                let mut items = s.split(['/', '$']);
                let op_type = items.next().unwrap();
                match op_type { $(
                    stringify!($enum_val) => {
                        use ParseOperationError::InsufficientArgumentCount as Iac;
                        let arg_count = op!(@count_args $($field )*);
                        let _curr_count = 0;
                        $(
                            let next = items.next().ok_or(Iac(arg_count, _curr_count))?;
                            let $field = OpFieldType::parse_op_field(next)?;
                            let _curr_count = _curr_count + 1;
                        )*
                        Ok($OpName::$OpVariant {
                            $( $field, )*
                            $( $default_field: Default::default(), )*})
                    },
                )*
                    val => Err(ParseOperationError::InvalidOperationType(EcoString::from(val)))
                }
            }
        }

        impl Operation for $OpName {
            fn couple_operations(&self) -> Option<&Vec<DepartureOp>> {
                if let $OpName::Couple { is_front: _, time: _, coupled_cars_before_ops } = self {
                    Some(coupled_cars_before_ops)
                } else {
                    None
                }
            }
            fn couple_operations_mut(&mut self) -> Option<&mut Vec<DepartureOp>> {
                if let $OpName::Couple { is_front: _, time: _, coupled_cars_before_ops } = self {
                    Some(coupled_cars_before_ops)
                } else {
                    None
                }
            }
            fn decouple_operations(&self) -> Option<&Vec<ArrivalOp>> {
                if let $OpName::Decouple { position: _, railcar_count: _, time: _, decoupled_cars_after_ops } = self {
                    Some(decoupled_cars_after_ops)
                } else {
                    None
                }
            }
            fn decouple_operations_mut(&mut self) -> Option<&mut Vec<ArrivalOp>> {
                if let $OpName::Decouple { position: _, railcar_count: _, time: _, decoupled_cars_after_ops } = self {
                    Some(decoupled_cars_after_ops)
                } else {
                    None
                }
            }
        }

        impl SerializeToOud for $OpName {
            fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
                match self { $(
                    $OpName::$OpVariant {
                        $( $field, )*
                        $( $default_field: _, )*
                    } => {
                        buf.write_all(stringify!($enum_val).as_bytes())?;
                        op!(@serialize_arg_1 buf $( $field )*);
                    }
                )* }
                Ok(())
            }
        }

        impl SerializeToOud for &Vec<$OpName> {
            fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
                let Some((first, rest)) = self.split_first() else { return Ok(()) };
                first.serialize_oud_to(buf)?;
                for it in rest {
                    buf.write_all(b",")?;
                    it.serialize_oud_to(buf)?;
                }
                Ok(())
            }
        }
    };
    (@count_args) => { 0 };
    (@count_args $first:ident $($rest:ident)*) => { 1 + op!(@count_args $($rest)*) };
    (@serialize_arg_1 $buf:ident) => {};
    (@serialize_arg_2 $buf:ident) => {};
    (@serialize_arg_1 $buf:ident $first:ident $($rest:ident)*) => {
        $buf.write_all(b"/")?;
        $first.write_op_field($buf)?;
        op!(@serialize_arg_2 $buf $($rest)*);
    };
    (@serialize_arg_2 $buf:ident $first:ident $($rest:ident)*) => {
        $buf.write_all(b"$")?;
        $first.write_op_field($buf)?;
        op!(@serialize_arg_1 $buf $($rest)*);
    };
}

#[derive(Clone, Debug, PartialEq, Copy)]
pub(super) enum OpType {
    DepartureOp,
    ArrivalOp,
}

impl Display for OpType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpType::ArrivalOp => f.write_str("A"),
            OpType::DepartureOp => f.write_str("B"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DecouplePosition {
    Front,
    Middle,
    Back,
}

impl OpFieldType for DecouplePosition {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        match s {
            "0" => Ok(Self::Front),
            "1" => Ok(Self::Middle),
            "2" => Ok(Self::Back),
            val => Err(ParseOperationError::ParseEnumError(&["0", "1", "2"], val.into())),
        }
    }
    fn write_op_field(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        buf.write_all(match self {
            Self::Front => b"0",
            Self::Middle => b"1",
            Self::Back => b"2",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Copy, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum NextTrainMergeMode {
    #[default]
    Unrelated, // 別列車 (default)
    ChangeServiceClass, // 種別変更
    ChangeProperty,     // 列車情報変更
    RetainProperty,     // 同一列車扱い
}

impl OpFieldType for NextTrainMergeMode {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        match s {
            "0" => Ok(Self::Unrelated),
            "1" => Ok(Self::ChangeServiceClass),
            "2" => Ok(Self::ChangeProperty),
            "3" => Ok(Self::RetainProperty),
            val => Err(ParseOperationError::ParseEnumError(&["0", "1", "2", "3"], val.into())),
        }
    }
    fn write_op_field(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        buf.write_all(match self {
            Self::Unrelated => b"0",
            Self::ChangeServiceClass => b"1",
            Self::ChangeProperty => b"2",
            Self::RetainProperty => b"3",
        })
    }
}

op! {
    /// Operations performed before the train departs from a station.
    /// Also known as "before operations"
    #[doc(alias = "before operations")]
    DepartureOp;
    Shunt {
        track: usize,
        departure_time: Time,
        arrival_time: Option<Time>,
        display_arrival_time: bool,
    } = 0,
    Couple {
        is_front: bool,
        time: Time,
        @default coupled_cars_before_ops: Vec<DepartureOp>,
    } = 1,
    Decouple {
        position: DecouplePosition,
        railcar_count: usize,
        time: Time,
        @default decoupled_cars_after_ops: Vec<ArrivalOp>,
    } = 2,
    LeaveDepot {
        leave_time: Time,
        in_out_link_code: EcoString,
        block_names: Vec<EcoString>,
    } = 3,
    ContinueFromExternalRoute {
        external_station_index: usize,
        external_route_departure_time: Time,
        curr_station_arrival_time: Option<Time>,
        in_out_link_code: EcoString,
        block_names: Vec<EcoString>,
    } = 4,
    ContinuePreviousBlocks {
        continue_time: Option<Time>,
        block_names: Vec<EcoString>,
    } = 5,
    ChangeBlockName {
        block_names: Vec<EcoString>,
    } = 6,
}

op! {
    /// Operations performed after the train arrives at a station.
    /// Also known as "after operations"
    #[doc(alias = "after operations")]
    ArrivalOp;
    Shunt {
        track: usize,
        departure_time: Time,
        arrival_time: Option<Time>,
        display_departure_time: bool,
    } = 0,
    Couple {
        is_front: bool,
        time: Time,
        @default coupled_cars_before_ops: Vec<DepartureOp>,
    } = 1,
    Decouple {
        position: DecouplePosition,
        railcar_count: usize,
        time: Time,
        @default decoupled_cars_after_ops: Vec<ArrivalOp>,
    } = 2,
    EnterDepot {
        enter_time: Time,
        in_out_link_code: EcoString,
    } = 3,
    ContinueToExternalRoute {
        external_station_index: usize,
        curr_station_departure_time: Option<Time>,
        external_route_arrival_time: Time,
        in_out_link_code: EcoString,
    } = 4,
    ContinueToNextBlocks {
        continue_time: Option<Time>,
        next_train_merge_mode: NextTrainMergeMode,
    } = 5,
    ChangeBlockName {
        block_names: Vec<EcoString>,
    } = 6,
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn parse() {
        let _foo: ArrivalOp = "5/$0".parse().unwrap();
    }
}
