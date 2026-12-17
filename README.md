# Freloc

Freloc is a small Rust command-line tool that organizes files by moving them from a source directory into folders according to their file extensions.

For example, files with `.pdf` or `.docx` extensions can be routed to a `Documents` directory, while images can be routed elsewhere. Freloc reads its rules from a YAML configuration file and supports dry runs, skip-on-conflict, and overwrite behavior.

## Features

- Matches files by case-insensitive file extension.
- Processes files directly inside a selected directory (one directory level only).
- Routes matching files to one or more configured destination folders.
- Expands `~` in configuration paths using `HOME` on Unix and `USERPROFILE` on Windows.
- Supports `overwrite` and `skip` conflict resolvers.
- Provides `--dry-run` / `-n` mode without changing the filesystem.
- Prints a summary of moved, overwritten, and ignored files.
- Includes a Rust library API in addition to the CLI binary.

## Requirements

- Rust and Cargo (edition 2024)
- Linux, macOS, Windows, or another Unix-like environment

## Installation

Clone the repository and build the binary:

```bash
git clone <repository-url>
cd freloc
cargo build --release
```

The executable is written to:

```text
target/release/freloc
```

On Windows, the executable is `target/release/freloc.exe`.

For development builds, run:

```bash
cargo build
```

The executable is then available at `target/debug/freloc` (or `target/debug/freloc.exe` on Windows).

## Configuration

Freloc loads configuration from the path in `FRELOC_CONFIG`. If `FRELOC_CONFIG` is not set, it defaults to `~/.config/freloc.yaml`.

The configuration file uses YAML:

```yaml
resolver: "overwrite"
folders:
  - directory: "~/Documents"
    types:
      - pdf
      - docx
  - directory: "~/Pictures"
    types:
      - jpg
      - jpeg
      - png
  - directory: "~/Downloads/Archives"
    types:
      - zip
      - tar
      - gz
```

### Configuration fields

| Field | Required | Description |
| --- | --- | --- |
| `resolver` | Yes | Behavior when a destination file already exists: `overwrite` or `skip`. |
| `folders` | Yes | List of destination folder rules. |
| `folders[].directory` | Yes | Destination directory. Relative paths and paths beginning with `~` are supported; `~` is expanded with `HOME` on Unix and `USERPROFILE` on Windows. |
| `folders[].types` | Yes | File extensions associated with the destination. Extensions are matched without regard to case. |

### Conflict resolvers

- `overwrite`: replaces an existing destination file. Freloc copies the source over the destination and then removes the source.
- `skip`: leaves the source and existing destination file unchanged.
- Unknown resolver values cause the affected file to be ignored.

Create the default configuration before running Freloc:

```bash
mkdir -p ~/.config
cp freloc.yaml ~/.config/freloc.yaml
```

In PowerShell, create it with:

```powershell
New-Item -ItemType Directory -Force "$HOME\.config"
Copy-Item freloc.yaml "$HOME\.config\freloc.yaml"
```

## Usage

Run Freloc with the directory to organize:

```bash
freloc /path/to/source-directory
```

Or specify a custom configuration file:

```bash
FRELOC_CONFIG=/path/to/freloc.yaml freloc /path/to/source-directory
```

In PowerShell:

```powershell
$env:FRELOC_CONFIG = "C:\path\to\freloc.yaml"
freloc C:\path\to\source-directory
```

Preview the operation without moving or overwriting anything:

```bash
freloc --dry-run /path/to/source-directory
freloc -n /path/to/source-directory
```

The CLI accepts:

| Argument | Description |
| --- | --- |
| `<directory>` | Source directory whose direct file entries will be processed. |
| `-n`, `--dry-run` | Report the actions Freloc would perform without modifying files. |

An unknown flag or multiple positional paths makes the command exit with a failure status.

### Example output

```text
Moved "report.pdf" -> /home/user/Documents

Summary:
  Moved:     1
  Overwrote: 0
  Ignored:   0
```

The final summary is shown after every successful run:

- `Moved`: files moved to a destination for the first time.
- `Overwrote`: files copied over an existing destination file.
- `Ignored`: files skipped because of no extension, a conflict policy, an already correct location, or an unknown resolver.

## Behavior and Limitations

- Freloc processes only files directly in the source directory. It does not recursively traverse subdirectories.
- Files with no readable extension are ignored.
- Extensions are lowercased before matching.
- A file already located in its destination directory is ignored.
- Rules are stored in a `BTreeMap`; if an extension appears under multiple destination folders, matching follows sorted destination-path iteration rather than YAML rule order.
- Normal moves use `fs::rename`, so the source and destination should generally be on the same filesystem.
- `overwrite` performs a copy followed by source removal rather than an atomic rename.
- No backup or undo mechanism is provided.
- Errors opening the configuration or performing filesystem operations cause the command to fail.

## Library API

The `freloc` crate exposes `freloc::run`:

```rust
use freloc::run;

fn main() -> std::io::Result<()> {
    let summary = run(
        "/path/to/source-directory",
        "/path/to/freloc.yaml",
        false,
    )?;

    println!("{summary}");
    Ok(())
}
```

The parameters are:

```rust
pub fn run<P: AsRef<Path>, R: AsRef<Path>>(
    read_path: P,
    config_path: R,
    dry_run: bool,
) -> Result<Summary, io::Error>
```

Set `dry_run` to `true` to calculate and display actions without changing the filesystem.

## Development

Run the test suite:

```bash
cargo test
```

Build and run locally:

```bash
cargo run -- /path/to/source-directory
```

Run a local dry run:

```bash
cargo run -- --dry-run /path/to/source-directory
```

Format source code:

```bash
cargo fmt
```

Check the project without producing a binary:

```bash
cargo check
```

## Continuous Integration and Releases

The `.github/workflows/ci.yml` workflow runs verification on pushes to any branch, pull requests, and issue events. It checks formatting, runs Clippy with warnings treated as errors, and runs the test suite.

The `.github/workflows/release.yml` workflow is started manually with `workflow_dispatch`. It runs the same verification, builds release binaries for Linux, macOS, and Windows, then publishes them as a prerelease on GitHub. The binaries are also uploaded as workflow artifacts. Each run creates a unique tag in the form `build-<run number>-<commit SHA>`.

## Project Structure

```text
.
├── Cargo.toml       # Package metadata and dependencies
├── freloc.yaml      # Example YAML configuration
├── .github
│   └── workflows
│       ├── ci.yml       # Verification on pushes, pull requests, and issues
│       └── release.yml  # Manual cross-platform builds and release publishing
└── src
    ├── main.rs      # CLI argument parsing and process exit handling
    ├── lib.rs       # File discovery, moving, conflict resolution, and summary
    └── config.rs    # YAML parsing, path expansion, and configuration building
```

## Dependencies

- `colored` - terminal text formatting.
- `serde` - Rust data serialization support.
- `serde-saphyr` - YAML deserialization.
- `walkdir` - directory entry traversal.

## License
This project is under the MIT license, read more about it in [LICENSE](./LICENSE)