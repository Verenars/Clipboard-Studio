//! Shared fixtures for isolated history and archive tests.

mod archive;
mod capture;
mod editing;
mod import;
mod index_workload;
mod privacy;
mod search;

use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn plain(text: &str) -> Content {
    Content::Text {
        plain: text.to_owned(),
        rich: None,
    }
}

fn insert(history: &mut History, text: &str) -> Result<u64, &'static str> {
    history
        .push(plain(text), "Editör".into())
        .ok_or("clip rejected")
}

impl History {
    pub(super) fn search(&self, query: &str, filter: Filter) -> Vec<u64> {
        self.search_board(query, filter, "")
    }

    pub(super) fn search_board(&self, query: &str, filter: Filter, board: &str) -> Vec<u64> {
        self.search_with_calendar(query, filter, board, |_, _| None)
    }
}

struct TempArchive(PathBuf);

impl TempArchive {
    fn create() -> std::io::Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "clipboard-history-test-{}-{}-{}",
            std::process::id(),
            epoch_seconds(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }

    fn index(&self) -> PathBuf {
        self.0.join("test.bin")
    }

    fn records(&self) -> PathBuf {
        self.0.join("test.bin.d")
    }
}

impl Drop for TempArchive {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
