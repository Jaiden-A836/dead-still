//! The best run, kept between sessions in a small text file.

use std::path::PathBuf;

/// The best score and depth, and how many runs were played.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    pub best_score: u64,
    pub best_depth: u32,
    pub runs: u32,
}

impl Record {
    /// Reads the record, or starts fresh when there is none or it is unreadable.
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// Reads `key=value` lines.
    fn parse(text: &str) -> Self {
        let mut record = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "best_score" => record.best_score = value.parse().unwrap_or(0),
                "best_depth" => record.best_depth = value.parse().unwrap_or(0),
                "runs" => record.runs = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        record
    }

    fn to_text(&self) -> String {
        format!(
            "best_score={}\nbest_depth={}\nruns={}\n",
            self.best_score, self.best_depth, self.runs
        )
    }

    /// Writes the record. A failure only loses the record, so it is ignored.
    pub fn save(&self) {
        if cfg!(test) {
            return;
        }
        let Some(path) = path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, self.to_text());
    }
}

/// `$XDG_DATA_HOME/dead-still/record`, falling back to `~/.local/share`.
fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("dead-still").join("record"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_junk() {
        let record = Record {
            best_score: 1234,
            best_depth: 7,
            runs: 3,
        };
        assert_eq!(Record::parse(&record.to_text()), record);
        assert_eq!(Record::parse("garbage\nbest_score=x"), Record::default());
    }
}
