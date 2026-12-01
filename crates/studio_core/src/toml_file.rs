//! Reading and writing one of the studio's own TOML files, whole.
//!
//! The same as the helpers of `files`, for the files of reports, workarounds and releases: a file
//! that is not there reads as none; one that cannot be read is one clear line; a write goes into a
//! file beside it and is renamed over it, so that a reader never sees half.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::{Failure, FailureKind};

pub fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, Failure> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(path, "read", &error.to_string())),
    };
    toml::from_str(&text).map(Some).map_err(|error| Failure {
        kind: FailureKind::Io,
        message: format!("{} could not be read: {}", name_of(path), error.message()),
        hint: Some("Fix the file, or move it aside; the studio writes it again.".into()),
    })
}

pub fn write(path: &Path, value: &impl Serialize, heading: &str) -> Result<(), Failure> {
    let body = toml::to_string(value).map_err(|error| failed(path, "written", &error.to_string()))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|error| failed(path, "written", &error.to_string()))?;
    let beside = path.with_extension("toml.writing");
    std::fs::write(&beside, format!("{heading}{body}"))
        .map_err(|error| failed(path, "written", &error.to_string()))?;
    std::fs::rename(&beside, path).map_err(|error| {
        let _ = std::fs::remove_file(&beside);
        failed(path, "written", &error.to_string())
    })
}

fn failed(path: &Path, what: &str, error: &str) -> Failure {
    Failure {
        kind: FailureKind::Io,
        message: format!("{} could not be {what}: {error}.", name_of(path)),
        hint: None,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The date of a moment, `2026-12-01`, in UTC.
pub fn date(at: std::time::SystemTime) -> String {
    let seconds = at.duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    let (year, month, day) = civil((seconds / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 to a date of the proleptic Gregorian calendar (H. Hinnant's method).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn dates_in_utc() {
        assert_eq!(date(UNIX_EPOCH), "1970-01-01");
        assert_eq!(date(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29");
        assert_eq!(date(UNIX_EPOCH + Duration::from_secs(1_796_083_199)), "2026-11-30");
        assert_eq!(date(UNIX_EPOCH + Duration::from_secs(1_796_083_200)), "2026-12-01");
    }
}
