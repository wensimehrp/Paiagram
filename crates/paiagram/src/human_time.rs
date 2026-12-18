// SPDX-License-Identifier: MPL-2.0
//! Take timestamps and humanize the times.

use crate::config::strings as s;

pub(crate) fn to_human_time_string(time: web_time::SystemTime) -> String {
    let now = web_time::SystemTime::now();

    let (is_future, diff) = match now.duration_since(time) {
        Ok(d) => (false, d),
        Err(d) => (true, d.duration()),
    };

    let seconds = diff.as_secs();

    if !is_future && seconds < 5 {
        return s::time_just_now().to_string();
    }

    let (unit, count) = if seconds < 60 {
        ("seconds", seconds.max(1))
    } else if seconds < 3_600 {
        ("minutes", seconds / 60)
    } else if seconds < 86_400 {
        ("hours", seconds / 3_600)
    } else if seconds < 604_800 {
        ("days", seconds / 86_400)
    } else {
        let timestamp;
        #[cfg(target_arch = "wasm32")]
        {
            use web_time::web::SystemTimeExt;
            timestamp = jiff::Timestamp::try_from(time.to_std());
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            timestamp = jiff::Timestamp::try_from(time);
        };

        let timestamp = timestamp.expect("system time is outside Jiff's supported range");

        return timestamp
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .strftime("%b %d, %Y")
            .to_string();
    };

    match (is_future, unit) {
        (false, "seconds") => s::time_ago_seconds(count),
        (false, "minutes") => s::time_ago_minutes(count),
        (false, "hours") => s::time_ago_hours(count),
        (false, "days") => s::time_ago_days(count),
        (true, "seconds") => s::time_in_seconds(count),
        (true, "minutes") => s::time_in_minutes(count),
        (true, "hours") => s::time_in_hours(count),
        (true, "days") => s::time_in_days(count),
        _ => unreachable!(),
    }
    .to_string()
}
