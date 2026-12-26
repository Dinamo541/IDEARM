//! A small text log of how builds, runs and debug sessions ended, kept in the user's settings folder.
//!
//! It is what is left to read after a tool, DOSBox or a debugger closed by itself and the window with it:
//! one dated line per ending. The file never grows past [`MAX_BYTES`]; the lines before that are kept in
//! one older file next to it.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The size at which the log starts again, the full one becoming `session.1.log`.
const MAX_BYTES: u64 = 256 * 1024;

pub struct FileSessionLog {
    file: PathBuf,
    /// One line at a time, whichever task writes it.
    writing: Mutex<()>,
}

impl FileSessionLog {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self {
            file: file.into(),
            writing: Mutex::new(()),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Adds a line, dated now. Line breaks inside it become spaces, so one ending stays one line.
    pub fn append(&self, line: &str) -> io::Result<()> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        self.append_at(seconds, line)
    }

    fn append_at(&self, seconds: u64, line: &str) -> io::Result<()> {
        let _one_at_a_time = self.writing.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        if fs::metadata(&self.file).is_ok_and(|metadata| metadata.len() >= MAX_BYTES) {
            fs::rename(&self.file, self.file.with_extension("1.log"))?;
        }
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut log = OpenOptions::new().create(true).append(true).open(&self.file)?;
        writeln!(log, "{} {line}", timestamp(seconds))
    }
}

/// Seconds since 1970 as `2026-12-04 18:09:31Z`, in UTC.
fn timestamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Days to a civil date, counting from 0000-03-01 so a leap day ends its year.
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn dates_are_written_in_utc() {
        assert_eq!(timestamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(timestamp(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(timestamp(1_796_407_771), "2026-12-04 18:09:31Z");
    }

    #[test]
    fn each_ending_is_one_dated_line_after_the_ones_before_it() {
        let temp = TempDir::new();
        let log = FileSessionLog::new(temp.path().join("logs/session.log"));

        log.append_at(0, "build debug of C:/hello: succeeded").unwrap();
        log.append_at(60, "run of C:/hello: failed:\n  DOSBox closed\r\nunexpectedly")
            .unwrap();

        let text = fs::read_to_string(log.file()).unwrap();
        assert_eq!(
            text,
            "1970-01-01 00:00:00Z build debug of C:/hello: succeeded\n\
             1970-01-01 00:01:00Z run of C:/hello: failed: DOSBox closed unexpectedly\n"
        );
    }

    #[test]
    fn a_full_log_starts_again_and_keeps_the_one_before_it() {
        let temp = TempDir::new();
        let log = FileSessionLog::new(temp.path().join("session.log"));
        fs::write(log.file(), vec![b'x'; MAX_BYTES as usize]).unwrap();

        log.append_at(0, "debug of C:/hello: stopped").unwrap();

        assert_eq!(
            fs::read_to_string(log.file()).unwrap(),
            "1970-01-01 00:00:00Z debug of C:/hello: stopped\n"
        );
        assert_eq!(
            fs::metadata(temp.path().join("session.1.log")).unwrap().len(),
            MAX_BYTES
        );
    }
}
