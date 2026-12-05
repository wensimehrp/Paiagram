// SPDX-License-Identifier: MPL-2.0
use super::{ServiceMode, TimetableEntry};
use crate::ast::SerializeToOud;
use crate::timetable::operation::{OpType, Operation};

impl SerializeToOud for &Vec<TimetableEntry> {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        let Some((first, rest)) = self.split_first() else { return Ok(()) };
        buf.write_all(b"EkiJikoku=")?;
        first.serialize_oud_to(buf)?;
        for it in rest {
            buf.write_all(b",")?;
            it.serialize_oud_to(buf)?;
        }
        buf.write_all(b"\n")?;
        let mut hierarchy = Vec::new();
        for (idx, op) in self.iter().enumerate() {
            hierarchy.push((idx, OpType::DepartureOp));
            serialize_operations(&mut hierarchy, &op.departure_ops, buf)?;
            hierarchy.pop();
            hierarchy.push((idx, OpType::ArrivalOp));
            serialize_operations(&mut hierarchy, &op.arrival_ops, buf)?;
            hierarchy.pop();
        }
        Ok(())
    }
}

fn serialize_operations(
    hierarchy: &mut Vec<(usize, OpType)>,
    operations: &[impl Operation],
    buf: &mut impl std::io::Write,
) -> std::io::Result<()> {
    let Some((first_op, rest_ops)) = operations.split_first() else {
        return Ok(());
    };
    buf.write_all(b"Operation")?;
    // SAFETY: we always call with at least one element in the vector
    let ((idx, op_type), rest) = hierarchy.split_first().unwrap();
    write!(buf, "{idx}{op_type}")?;
    for (idx, op_type) in rest {
        buf.write_all(b".")?;
        write!(buf, "{idx}{op_type}")?;
    }
    buf.write_all(b"=")?;
    first_op.serialize_oud_to(buf)?;
    for op in rest_ops {
        buf.write_all(b",")?;
        op.serialize_oud_to(buf)?;
    }
    buf.write_all(b"\n")?;
    for (idx, op) in operations.iter().enumerate() {
        if let Some(operations) = op.couple_operations() {
            hierarchy.push((idx, OpType::DepartureOp));
            serialize_operations(hierarchy, operations, buf)?;
            hierarchy.pop();
        }
        if let Some(operations) = op.decouple_operations() {
            hierarchy.push((idx, OpType::ArrivalOp));
            serialize_operations(hierarchy, operations, buf)?;
            hierarchy.pop();
        };
    }
    Ok(())
}

impl SerializeToOud for TimetableEntry {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        let Self {
            service_mode,
            arrival_time,
            departure_time,
            track_index,
            arrival_ops: _,   // Operations are written separately
            departure_ops: _, // Operations are written separately
        } = self;

        // If it's a default NoOperation with no times or track, serialize as empty
        if *service_mode == ServiceMode::NoOperation
            && arrival_time.is_none()
            && departure_time.is_none()
            && track_index.is_none()
        {
            return Ok(());
        }

        write!(buf, "{}", service_mode.clone() as u32)?;

        match (arrival_time, departure_time) {
            (Some(arr), Some(dep)) => {
                buf.write_all(b";")?;
                arr.serialize_oud_to(buf)?;
                buf.write_all(b"/")?;
                dep.serialize_oud_to(buf)?;
            }
            (Some(arr), None) => {
                buf.write_all(b";")?;
                arr.serialize_oud_to(buf)?;
                buf.write_all(b"/")?;
            }
            (None, Some(dep)) => {
                buf.write_all(b";")?;
                dep.serialize_oud_to(buf)?;
            }
            (None, None) => {}
        }

        if let Some(track) = track_index {
            write!(buf, "${}", track)?;
        }

        Ok(())
    }
}
