use colored::Colorize;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use walkdir::WalkDir;

pub mod config;

#[derive(Default)]
pub struct Summary {
    moved_files: u64,
    ignored_files: u64,
    overwrote_files: u64,
}

impl Summary {
    pub fn new() -> Self {
        Self::default()
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "\nSummary:\n  Moved:     {}\n  Overwrote: {}\n  Ignored:   {}",
            self.moved_files, self.overwrote_files, self.ignored_files
        )
    }
}

fn green_text(s: &str) -> String {
    s.green().bold().to_string()
}

fn yellow_text(s: &str) -> String {
    s.yellow().bold().to_string()
}

pub fn run<P: AsRef<Path>, R: AsRef<Path>>(
    read_path: P,
    config_path: R,
    dry_run: bool,
) -> Result<Summary, io::Error> {
    let mut summary = Summary::new();
    let readed_config = config::read_config(config_path)?;
    let resolver = readed_config.resolver.clone().trim().to_ascii_lowercase();
    let config = config::build_config(readed_config);
    let prefix_overwrite = if dry_run {
        green_text("[DRY RUN] Would overwrite")
    } else {
        green_text("Overwrote")
    };
    let prefix_move = if dry_run {
        green_text("[DRY RUN] Would move")
    } else {
        green_text("Moved")
    };
    for entry in WalkDir::new(read_path)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| {
            if e.is_err() {
                eprintln!("Error reading directory: {:#?}", e);
            }
            e.ok()
        })
    {
        if entry.file_type().is_file() {
            let extension = match entry.path().extension().and_then(|os| os.to_str()) {
                Some(s) => s.to_ascii_lowercase(),
                None => {
                    println!(
                        "{}",
                        yellow_text(&format!(
                            "Couldn't read extension from file: {}, skipping...",
                            entry.file_name().to_string_lossy()
                        )),
                    );
                    summary.ignored_files += 1;
                    continue;
                }
            };
            if let Some(dest_dir) = config.get(&extension) {
                if entry.path().parent() == Some(dest_dir.as_path()) {
                    println!(
                        "{}",
                        yellow_text(&format!(
                            "The file {} is under directory destination, skipping....",
                            entry.file_name().to_string_lossy()
                        ))
                    );
                    summary.ignored_files += 1;
                    continue;
                }
                let target_path = dest_dir.join(entry.file_name());
                if target_path.exists() {
                    match resolver.as_str() {
                        "overwrite" => {
                            if !dry_run {
                                fs::copy(entry.path(), &target_path)?;
                                fs::remove_file(entry.path())?;
                            }
                            println!(
                                "{prefix_overwrite} \"{}\" -> {}",
                                entry.file_name().to_string_lossy(),
                                dest_dir.display()
                            );
                            summary.overwrote_files += 1;
                            continue;
                        }
                        "skip" => {
                            println!(
                                "{}",
                                yellow_text(&format!(
                                    "A file already exists in destination dir: {:?}",
                                    entry.file_name()
                                ))
                            );
                            summary.ignored_files += 1;
                            continue;
                        }
                        other => {
                            println!(
                                "{}",
                                yellow_text(&format!(
                                    "Unknown resolver '{other}', skipping file: {}",
                                    entry.file_name().to_string_lossy()
                                ))
                            );
                            summary.ignored_files += 1;
                            continue;
                        }
                    }
                }

                if !dry_run {
                    fs::create_dir_all(dest_dir)?;
                    fs::rename(entry.path(), &target_path)?;
                }

                println!(
                    "{prefix_move} \"{}\" -> {}",
                    entry.file_name().to_string_lossy(),
                    dest_dir.display()
                );
                summary.moved_files += 1;
            }
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: std::path::PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "freloc_lib_{name}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn write_config(temp: &TempDir, resolver: &str) -> std::path::PathBuf {
        let destination = temp.path.join("documents");
        let config_path = temp.path.join("freloc.yaml");
        fs::write(
            &config_path,
            format!(
                "resolver: \"{}\"\nfolders:\n  - directory: \"{}\"\n    types: [\"PDF\", \"TXT\"]\n",
                resolver,
                destination.display()
            ),
        )
        .unwrap();
        config_path
    }

    #[test]
    fn summary_new_and_display_are_consistent() {
        let summary = Summary::new();

        assert_eq!(
            summary.to_string(),
            "\nSummary:\n  Moved:     0\n  Overwrote: 0\n  Ignored:   0"
        );
    }

    #[test]
    fn run_moves_matching_file() {
        let temp = TempDir::new("move");
        fs::write(temp.path.join("report.PDF"), b"report").unwrap();
        let config_path = write_config(&temp, "skip");

        let summary = run(&temp.path, &config_path, false).unwrap();
        assert_eq!(summary.moved_files, 1);
        assert_eq!(summary.ignored_files, 0);
        assert!(!temp.path.join("report.PDF").exists());
        assert_eq!(
            fs::read(temp.path.join("documents").join("report.PDF")).unwrap(),
            b"report"
        );
    }

    #[test]
    fn run_moves_files_to_multiple_configured_directories() {
        let temp = TempDir::new("multiple_destinations");
        fs::write(temp.path.join("report.pdf"), b"report").unwrap();
        fs::write(temp.path.join("image.PNG"), b"image").unwrap();
        let documents = temp.path.join("documents");
        let images = temp.path.join("images");
        let config_path = temp.path.join("freloc.yaml");
        fs::write(
            &config_path,
            format!(
                "resolver: \"skip\"\nfolders:\n  - directory: '{}'\n    types: [\"PDF\"]\n  - directory: '{}'\n    types: [\"png\"]\n",
                documents.display(),
                images.display()
            ),
        )
        .unwrap();

        let summary = run(&temp.path, &config_path, false).unwrap();

        assert_eq!(summary.moved_files, 2);
        assert_eq!(fs::read(documents.join("report.pdf")).unwrap(), b"report");
        assert_eq!(fs::read(images.join("image.PNG")).unwrap(), b"image");
    }

    #[test]
    fn run_leaves_files_with_unconfigured_extensions_untouched() {
        let temp = TempDir::new("unconfigured_extension");
        let source = temp.path.join("notes.md");
        fs::write(&source, b"notes").unwrap();
        let config_path = write_config(&temp, "skip");

        let summary = run(&temp.path, &config_path, false).unwrap();

        assert_eq!(summary.moved_files, 0);
        assert!(source.exists());
        assert!(!temp.path.join("documents").exists());
    }

    #[test]
    fn run_overwrites_existing_file_and_removes_source() {
        let temp = TempDir::new("overwrite");
        fs::create_dir(temp.path.join("documents")).unwrap();
        fs::write(temp.path.join("documents").join("report.pdf"), b"old").unwrap();
        fs::write(temp.path.join("report.pdf"), b"new").unwrap();
        let config_path = write_config(&temp, "overwrite");

        let summary = run(&temp.path, &config_path, false).unwrap();

        assert_eq!(summary.overwrote_files, 1);
        assert_eq!(summary.moved_files, 0);
        assert!(!temp.path.join("report.pdf").exists());
        assert_eq!(
            fs::read(temp.path.join("documents").join("report.pdf")).unwrap(),
            b"new"
        );
    }

    #[test]
    fn run_skips_existing_file() {
        let temp = TempDir::new("skip");
        fs::create_dir(temp.path.join("documents")).unwrap();
        fs::write(temp.path.join("documents").join("report.txt"), b"old").unwrap();
        fs::write(temp.path.join("report.txt"), b"new").unwrap();
        let config_path = write_config(&temp, "skip");

        let summary = run(&temp.path, &config_path, false).unwrap();
        assert_eq!(summary.ignored_files, 1);
        assert_eq!(summary.moved_files, 0);
        assert_eq!(
            fs::read(temp.path.join("documents").join("report.txt")).unwrap(),
            b"old"
        );
        assert_eq!(fs::read(temp.path.join("report.txt")).unwrap(), b"new");
    }

    #[test]
    fn dry_run_reports_move_without_changing_files() {
        let temp = TempDir::new("dry_run");
        fs::write(temp.path.join("report.pdf"), b"content").unwrap();
        let config_path = write_config(&temp, "skip");

        let summary = run(&temp.path, &config_path, true).unwrap();

        assert_eq!(summary.moved_files, 1);
        assert!(temp.path.join("report.pdf").exists());
        assert!(!temp.path.join("documents").join("report.pdf").exists());
    }

    #[test]
    fn run_ignores_file_without_extension() {
        let temp = TempDir::new("no_extension");
        fs::write(temp.path.join("README"), b"content").unwrap();
        let config_path = write_config(&temp, "skip");

        let summary = run(&temp.path, &config_path, false).unwrap();

        assert_eq!(summary.ignored_files, 1);
        assert!(temp.path.join("README").exists());
    }
}
