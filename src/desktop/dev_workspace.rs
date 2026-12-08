#![allow(clippy::new_without_default)]
// dev_workspace.rs

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectType {
    Rust,
    Node,
    Python,
    Go,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutPreset {
    Coding,
    Debugging,
    Monitoring,
}

pub struct TerminalMultiplexer {
    pub layout: LayoutPreset,
    pub session_name: String,
}

impl TerminalMultiplexer {
    pub fn new(session_name: &str) -> Self {
        Self {
            layout: LayoutPreset::Coding,
            session_name: session_name.to_string(),
        }
    }
    pub fn set_layout(&mut self, layout: LayoutPreset) {
        self.layout = layout;
    }
    /// Split the tmux session's active window via `tmux split-window`.
    /// Returns false when tmux or the session is unavailable.
    pub fn split_pane(&self) -> bool {
        std::process::Command::new("tmux")
            .args(["split-window", "-t", &self.session_name])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

pub struct GitTuiIntegration {
    pub repository: PathBuf,
}

impl GitTuiIntegration {
    pub fn new(path: &Path) -> Self {
        Self {
            repository: path.to_path_buf(),
        }
    }

    fn git(&self, args: &[&str]) -> std::io::Result<std::process::Output> {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&self.repository)
            .args(args)
            .output()
    }

    /// `git add -A` in the repository.
    pub fn stage_all(&self) -> bool {
        self.git(&["add", "-A"])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// `git commit -m <message>` in the repository.
    pub fn commit(&self, message: &str) -> bool {
        self.git(&[
            "-c",
            "user.email=sigmaos@localhost",
            "-c",
            "user.name=SigmaOS",
            "commit",
            "-m",
            message,
        ])
        .map(|o| o.status.success())
        .unwrap_or(false)
    }
}

pub struct VersionManagerBridge {
    pub active_versions: HashMap<String, String>,
}

impl VersionManagerBridge {
    pub fn new() -> Self {
        Self {
            active_versions: HashMap::new(),
        }
    }
    pub fn set_version(&mut self, lang: &str, version: &str) {
        self.active_versions
            .insert(lang.to_string(), version.to_string());
    }
    pub fn get_version(&self, lang: &str) -> Option<&String> {
        self.active_versions.get(lang)
    }
}

pub struct DiffViewer;
impl DiffViewer {
    /// Return a unified diff for `file`: `git diff HEAD` inside a work
    /// tree, otherwise `git diff --no-index` against /dev/null.
    pub fn view_diff(&self, file: &Path) -> String {
        let parent = file.parent().unwrap_or(Path::new("."));
        let name = file.file_name().unwrap_or_default();
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(parent)
            .args(["diff", "HEAD", "--"])
            .arg(name)
            .output();
        match out {
            Ok(o) if o.status.success() || !o.stdout.is_empty() => {
                String::from_utf8_lossy(&o.stdout).into_owned()
            }
            _ => {
                let out = std::process::Command::new("git")
                    .args(["diff", "--no-index", "--", "/dev/null"])
                    .arg(file)
                    .output();
                match out {
                    Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
                    Err(_) => String::new(),
                }
            }
        }
    }
}

pub struct ProjectDetector;
impl ProjectDetector {
    pub fn detect_project(&self, dir: &Path) -> ProjectType {
        if dir.join("Cargo.toml").exists() {
            ProjectType::Rust
        } else if dir.join("package.json").exists() {
            ProjectType::Node
        } else if dir.join("requirements.txt").exists() {
            ProjectType::Python
        } else if dir.join("go.mod").exists() {
            ProjectType::Go
        } else {
            ProjectType::Unknown
        }
    }
}

pub struct DevContainerSupport;
impl DevContainerSupport {
    pub fn has_devcontainer(&self, dir: &Path) -> bool {
        dir.join(".devcontainer.json").exists()
            || dir.join(".devcontainer/devcontainer.json").exists()
    }
}

/// Run named tasks from the project root: `make <task>` when a
/// Makefile exists, `just <task>` when a justfile exists.
pub struct TaskRunner {
    pub dir: PathBuf,
}
impl TaskRunner {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }

    pub fn run_task(&self, task_name: &str) -> Result<(), String> {
        if task_name.is_empty()
            || !task_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return Err(format!("invalid task name: {task_name}"));
        }
        let (tool, arg) = if self.dir.join("Makefile").is_file() {
            ("make", task_name)
        } else if self.dir.join("justfile").is_file() || self.dir.join("Justfile").is_file() {
            ("just", task_name)
        } else {
            return Err("no Makefile or justfile found".to_string());
        };
        let status = std::process::Command::new(tool)
            .arg(arg)
            .current_dir(&self.dir)
            .status()
            .map_err(|e| format!("failed to run {tool}: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{tool} {task_name} failed: {status}"))
        }
    }
}

/// Case-insensitive substring search over text files under `dir`,
/// skipping VCS/dependency/build directories and large/binary files.
pub struct CodeSearchEngine;
impl CodeSearchEngine {
    const MAX_FILE_SIZE: u64 = 1024 * 1024;
    const MAX_RESULTS: usize = 200;

    pub fn search(&self, query: &str, dir: &Path) -> Vec<String> {
        let needle = query.to_lowercase();
        if needle.is_empty() || !dir.is_dir() {
            return Vec::new();
        }
        let mut results = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for entry in entries.flatten() {
                if results.len() >= Self::MAX_RESULTS {
                    return results;
                }
                let path = entry.path();
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if matches!(
                    name.as_ref(),
                    ".git" | "target" | "node_modules" | ".hg" | ".svn"
                ) {
                    continue;
                }
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_dir() {
                    stack.push(path);
                } else if ft.is_file() {
                    let Ok(meta) = entry.metadata() else {
                        continue;
                    };
                    if meta.len() > Self::MAX_FILE_SIZE {
                        continue;
                    }
                    let Ok(content) = std::fs::read(&path) else {
                        continue;
                    };
                    if content.contains(&0) {
                        continue;
                    }
                    if String::from_utf8_lossy(&content)
                        .to_lowercase()
                        .contains(&needle)
                    {
                        results.push(path.to_string_lossy().into_owned());
                    }
                }
            }
        }
        results
    }
}

pub struct DevWorkspace {
    pub tmux: TerminalMultiplexer,
    pub git_tui: GitTuiIntegration,
    pub version_manager: VersionManagerBridge,
    pub project_detector: ProjectDetector,
}

impl DevWorkspace {
    pub fn new(path: &Path) -> Self {
        Self {
            tmux: TerminalMultiplexer::new("dev"),
            git_tui: GitTuiIntegration::new(path),
            version_manager: VersionManagerBridge::new(),
            project_detector: ProjectDetector,
        }
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multiplexer() {
        let mut mux = TerminalMultiplexer::new("test");
        assert_eq!(mux.layout, LayoutPreset::Coding);
        mux.set_layout(LayoutPreset::Debugging);
        assert_eq!(mux.layout, LayoutPreset::Debugging);
        // No tmux server/session named "test" exists in test envs.
        assert!(!mux.split_pane());
    }

    #[test]
    fn test_git_tui() {
        let dir = std::env::temp_dir().join(format!("git-tui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let git = GitTuiIntegration::new(&dir);
        assert!(!git.stage_all()); // not a git repo yet
        let init = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status();
        if init.map(|s| s.success()).unwrap_or(false) {
            std::fs::write(dir.join("f.txt"), "x").unwrap();
            assert!(git.stage_all());
            assert!(git.commit("init"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_version_manager() {
        let mut vm = VersionManagerBridge::new();
        vm.set_version("rust", "1.70.0");
        assert_eq!(vm.get_version("rust"), Some(&"1.70.0".to_string()));
    }

    #[test]
    fn test_project_detector() {
        let detector = ProjectDetector;
        assert_eq!(
            detector.detect_project(Path::new("/nonexistent")),
            ProjectType::Unknown
        );
    }

    #[test]
    fn test_dev_container() {
        let dc = DevContainerSupport;
        assert!(!dc.has_devcontainer(Path::new("/nonexistent")));
    }

    #[test]
    fn test_diff_viewer() {
        let viewer = DiffViewer;
        let dir = std::env::temp_dir().join(format!("diff-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("new.txt");
        std::fs::write(&f, "line1\nline2\n").unwrap();
        let diff = viewer.view_diff(&f);
        assert!(diff.contains("line1") || diff.contains("new.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_code_search() {
        let engine = CodeSearchEngine;
        let dir = std::env::temp_dir().join(format!("search-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/hit.rs"), "fn needle_fn() {}").unwrap();
        std::fs::write(dir.join("miss.txt"), "nothing here").unwrap();
        let hits = engine.search("needle_fn", &dir);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].ends_with("hit.rs"));
        assert!(engine.search("", &dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
