use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub resolver: String,
    pub folders: Vec<Directory>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Directory {
    pub directory: PathBuf,
    pub types: Vec<String>,
}

pub fn expand_home_symbol(path: &Path) -> Option<PathBuf> {
    let stripped_path = path.strip_prefix("~").ok()?;
    #[cfg(unix)]
    let home: String = match env::var("HOME") {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Couldn't get HOME variable, '~' symbol will not expand");
            return None;
        }
    };

    #[cfg(windows)]
    let home: String = match env::var("USERPROFILE") {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Couldn't get USERPROFILE variable, '~' symbol will not expand");
            return None;
        }
    };

    Some(Path::new(&home).join(stripped_path))
}

pub fn read_config<P: AsRef<Path>>(path: P) -> Result<Config, io::Error> {
    let config_path =
        expand_home_symbol(path.as_ref()).unwrap_or_else(|| path.as_ref().to_path_buf());
    let config_file = File::open(config_path)?;
    let reader = BufReader::new(config_file);
    let mut config: Config = match serde_saphyr::from_reader(reader) {
        Ok(c) => c,
        Err(e) => {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{e}")));
        }
    };
    let folder = config
        .folders
        .into_iter()
        .map(|mut config_entry| {
            if let Some(expanded_directory) = expand_home_symbol(&config_entry.directory) {
                config_entry.directory = expanded_directory;
            }
            config_entry
        })
        .collect::<Vec<Directory>>();
    config.folders = folder;
    Ok(config)
}

pub fn build_config(mut config: Config) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    config.folders.sort_by(|a, b| a.directory.cmp(&b.directory));
    for (directory, types) in config.folders.into_iter().map(|f| (f.directory, f.types)) {
        for t in types {
            map.entry(t.trim().to_ascii_lowercase().to_string())
                .or_insert(directory.clone());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::{
            Mutex,
            atomic::{AtomicU64, Ordering},
        },
    };

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    static HOME_LOCK: Mutex<()> = Mutex::new(());

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!(
                "freloc_config_{name}_{}_{}",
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

    #[test]
    fn build_config_lowercases_extensions() {
        let config = Config {
            resolver: "skip".to_string(),
            folders: vec![Directory {
                directory: PathBuf::from("/tmp/documents"),
                types: vec!["PDF".to_string(), "Txt".to_string()],
            }],
        };

        let built = build_config(config);

        assert_eq!(built.get("txt"), Some(&PathBuf::from("/tmp/documents")));
    }

    #[test]
    fn build_config_duplicate_extensions_choose_first_directory_in_path_order() {
        let config = Config {
            resolver: "skip".to_string(),
            folders: vec![
                Directory {
                    directory: PathBuf::from("z_documents"),
                    types: vec!["PDF".to_string()],
                },
                Directory {
                    directory: PathBuf::from("a_documents"),
                    types: vec!["pdf".to_string()],
                },
            ],
        };

        let built = build_config(config);

        assert_eq!(built.get("pdf"), Some(&PathBuf::from("a_documents")));
    }

    #[test]
    fn read_config_parses_yaml_and_expands_home() {
        let _guard = HOME_LOCK.lock().unwrap();
        let temp = TempDir::new("read");
        let old_home = env::var_os("HOME");
        unsafe { env::set_var("HOME", &temp.path) };

        let config_path = temp.path.join("freloc.yaml");
        fs::write(
            &config_path,
            r#"resolver: "overwrite"
folders:
  - directory: "~/documents"
    types: ["PDF", "txt"]
"#,
        )
        .unwrap();

        let config = read_config(&config_path).unwrap();

        assert_eq!(config.resolver, "overwrite");
        assert_eq!(config.folders.len(), 1);
        assert_eq!(config.folders[0].directory, temp.path.join("documents"));
        assert_eq!(config.folders[0].types, vec!["PDF", "txt"]);

        match old_home {
            Some(value) => unsafe { env::set_var("HOME", value) },
            None => unsafe { env::remove_var("HOME") },
        }
    }

    #[test]
    fn read_config_returns_error_for_missing_file() {
        let temp = TempDir::new("missing");
        let result = read_config(temp.path.join("missing.yaml"));

        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn expand_home_symbol_expands_while_preserving_relative_suffix() {
        let _guard = HOME_LOCK.lock().unwrap();
        let temp = TempDir::new("home");
        let old_home = env::var_os("HOME");
        unsafe { env::set_var("HOME", &temp.path) };

        assert_eq!(
            expand_home_symbol(Path::new("~/documents")),
            Some(temp.path.join("documents"))
        );
        assert_eq!(expand_home_symbol(Path::new("documents")), None);

        match old_home {
            Some(value) => unsafe { env::set_var("HOME", value) },
            None => unsafe { env::remove_var("HOME") },
        }
    }

    #[cfg(windows)]
    #[test]
    fn expand_home_symbol_expands_while_preserving_relative_suffix() {
        let _guard = HOME_LOCK.lock().unwrap();
        let temp = TempDir::new("home");
        let old_home = env::var_os("USERPROFILE");
        unsafe { env::set_var("USERPROFILE", &temp.path) };

        assert_eq!(
            expand_home_symbol(Path::new("~/documents")),
            Some(temp.path.join("documents"))
        );
        assert_eq!(expand_home_symbol(Path::new("documents")), None);

        match old_home {
            Some(value) => unsafe { env::set_var("USERPROFILE", value) },
            None => unsafe { env::remove_var("USERPROFILE") },
        }
    }
}
