#![allow(clippy::new_without_default)]
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct FileManagerAction {
    pub name: String,
    pub command: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct FileTemplate {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileEmblem {
    Important,
    Work,
    Personal,
    Custom(String),
}

pub struct FileManagerExtensions {
    actions: Vec<FileManagerAction>,
    templates: HashMap<String, FileTemplate>,
    emblems: HashMap<PathBuf, Vec<FileEmblem>>,
}

impl FileManagerExtensions {
    pub fn new() -> Self {
        Self {
            actions: Vec::new(),
            templates: HashMap::new(),
            emblems: HashMap::new(),
        }
    }

    pub fn register_action(&mut self, action: FileManagerAction) {
        self.actions.push(action);
    }

    pub fn get_actions_for_file(&self, path: &Path) -> Vec<FileManagerAction> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        self.actions
            .iter()
            .filter(|a| a.extensions.iter().any(|e| e == ext || e == "*"))
            .cloned()
            .collect()
    }

    /// Execute a Nemo action script against the given files.
    ///
    /// `script_name` is resolved as a path when it contains a separator,
    /// otherwise searched in the Nemo actions directories. The script is
    /// run with `sh -c` and the file list appended as positional args.
    pub fn run_nemo_script(&self, script_name: &str, files: &[&Path]) -> Result<(), String> {
        if script_name.is_empty() {
            return Err("Invalid script name".to_string());
        }
        let script = if script_name.contains('/') {
            PathBuf::from(script_name)
        } else {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            let mut candidates = vec![
                home.join(".local/share/nemo/actions").join(script_name),
                PathBuf::from("/usr/share/nemo/actions").join(script_name),
            ];
            for c in &mut candidates {
                if c.extension().is_none() {
                    c.set_extension("sh");
                }
            }
            candidates
                .into_iter()
                .find(|c| c.is_file())
                .ok_or_else(|| format!("Nemo action not found: {script_name}"))?
        };
        if !script.is_file() {
            return Err(format!("Nemo action not found: {}", script.display()));
        }
        // Pick an interpreter: explicit shell scripts via `sh`, other
        // scripts via their shebang, direct exec as a last resort.
        let mut cmd = {
            let head = std::fs::read(&script).unwrap_or_default();
            let shebang = if head.starts_with(b"#!") {
                head.split(|&b| b == b'\n').next().map(|l| {
                    String::from_utf8_lossy(l)
                        .trim_start_matches("#!")
                        .trim()
                        .to_string()
                })
            } else {
                None
            };
            match shebang.as_deref() {
                Some(sb) if sb.contains("python") => {
                    let mut parts = sb.split_whitespace();
                    let mut c = std::process::Command::new(parts.next().unwrap_or("python3"));
                    c.args(parts);
                    c.arg(&script);
                    c
                }
                Some(sb) if sb.contains("sh") || sb.contains("bash") => {
                    let mut c = std::process::Command::new("sh");
                    c.arg(&script);
                    c
                }
                _ => {
                    use std::os::unix::fs::PermissionsExt;
                    let needs_sh = std::fs::metadata(&script)
                        .map(|m| m.permissions().mode() & 0o111 == 0)
                        .unwrap_or(true);
                    if needs_sh {
                        let mut c = std::process::Command::new("sh");
                        c.arg(&script);
                        c
                    } else {
                        std::process::Command::new(&script)
                    }
                }
            }
        };
        for f in files {
            cmd.arg(f);
        }
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run nemo action: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("nemo action exited with {status}"))
        }
    }

    pub fn add_template(&mut self, template: FileTemplate) {
        self.templates.insert(template.name.clone(), template);
    }

    pub fn create_from_template(&self, template_name: &str, dest: &Path) -> Result<(), String> {
        let template = self
            .templates
            .get(template_name)
            .ok_or_else(|| "Template not found".to_string())?;
        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
            }
        }
        std::fs::write(dest, &template.content)
            .map_err(|e| format!("failed to write {}: {e}", dest.display()))
    }

    pub fn tag_file(&mut self, path: PathBuf, emblem: FileEmblem) {
        self.emblems.entry(path).or_default().push(emblem);
    }

    pub fn get_emblems(&self, path: &Path) -> Vec<FileEmblem> {
        self.emblems.get(path).cloned().unwrap_or_default()
    }
}

pub struct BulkRenamer;
impl BulkRenamer {
    /// Rename files by applying a regex `pattern` to each file name and
    /// replacing the first match with `replacement`. Returns the new paths.
    /// Files whose names do not match are returned unchanged.
    pub fn rename_regex(files: &[PathBuf], pattern: &str, replacement: &str) -> Vec<PathBuf> {
        let re = match regex::Regex::new(pattern) {
            Ok(re) => re,
            Err(_) => return files.to_vec(),
        };
        files
            .iter()
            .map(|p| {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let new_name = re.replace(name, replacement).into_owned();
                if new_name == name {
                    p.clone()
                } else {
                    p.with_file_name(new_name)
                }
            })
            .collect()
    }

    pub fn rename_sequential(files: &[PathBuf], prefix: &str) -> Vec<PathBuf> {
        files
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let parent = p.parent().unwrap_or(Path::new(""));
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                parent.join(format!("{}{}.{}", prefix, i + 1, ext))
            })
            .collect()
    }
}

pub struct ArchiveManager;
impl ArchiveManager {
    /// Create an archive at `dest` containing `files`.
    /// `.zip` uses `zip -r`; everything else uses `tar` (`-z` for
    /// `.tar.gz`/`.tgz`).
    pub fn create_archive(files: &[&Path], dest: &Path) -> Result<(), String> {
        if files.is_empty() {
            return Err("no files to archive".to_string());
        }
        for f in files {
            if !f.exists() {
                return Err(format!("file not found: {}", f.display()));
            }
        }
        let name = dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let status = if name.ends_with(".zip") {
            let mut cmd = std::process::Command::new("zip");
            cmd.arg("-r").arg("-q").arg(dest);
            for f in files {
                cmd.arg(f);
            }
            cmd.status()
        } else {
            let mut cmd = std::process::Command::new("tar");
            cmd.arg("-cf").arg(dest);
            if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
                cmd.arg("-z");
            } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
                cmd.arg("-j");
            } else if name.ends_with(".tar.xz") || name.ends_with(".txz") {
                cmd.arg("-J");
            }
            // Archive by basename when all inputs share one parent dir;
            // otherwise pass the paths through relative to the cwd.
            let parents: Vec<&Path> = files
                .iter()
                .map(|f| match f.parent() {
                    Some(p) if !p.as_os_str().is_empty() => p,
                    _ => Path::new("."),
                })
                .collect();
            let same_parent = parents.iter().all(|p| *p == parents[0]);
            if same_parent {
                cmd.arg("-C").arg(parents[0]);
            }
            cmd.arg("--");
            if same_parent {
                for f in files {
                    cmd.arg(f.file_name().unwrap_or_default());
                }
            } else {
                for f in files {
                    cmd.arg(f);
                }
            }
            cmd.status()
        };
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("archive command failed: {s}")),
            Err(e) => Err(format!("archive tool unavailable: {e}")),
        }
    }

    /// Extract `archive` into `dest_dir`, creating it if needed.
    pub fn extract_archive(archive: &Path, dest_dir: &Path) -> Result<(), String> {
        if !archive.is_file() {
            return Err(format!("archive not found: {}", archive.display()));
        }
        std::fs::create_dir_all(dest_dir)
            .map_err(|e| format!("failed to create {}: {e}", dest_dir.display()))?;
        let name = archive
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let status = if name.ends_with(".zip") {
            std::process::Command::new("unzip")
                .arg("-o")
                .arg("-q")
                .arg(archive)
                .arg("-d")
                .arg(dest_dir)
                .status()
        } else {
            std::process::Command::new("tar")
                .arg("-xf")
                .arg(archive)
                .arg("-C")
                .arg(dest_dir)
                .status()
        };
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("extract command failed: {s}")),
            Err(e) => Err(format!("extract tool unavailable: {e}")),
        }
    }
}

pub struct ImageConverter;
impl ImageConverter {
    /// Convert `img` to `format` (file extension without dot, e.g. "png").
    /// Writes `<img>.<format>` next to the source. Tries ImageMagick's
    /// `magick` first, then `convert`.
    pub fn convert(img: &Path, format: &str) -> Result<(), String> {
        if !img.is_file() {
            return Err(format!("image not found: {}", img.display()));
        }
        if format.is_empty() || format.contains('.') || format.contains('/') {
            return Err(format!("invalid format: {format}"));
        }
        let out = img.with_extension(format);
        for tool in ["magick", "convert"] {
            match std::process::Command::new(tool).arg(img).arg(&out).status() {
                Ok(s) if s.success() => return Ok(()),
                Ok(_) => continue,
                Err(_) => continue,
            }
        }
        Err("no image converter available (install ImageMagick)".to_string())
    }
}

pub struct PDFTools;
impl PDFTools {
    /// Merge `pdfs` into `out`. Tries `pdfunite`, then `qpdf`.
    pub fn merge(pdfs: &[&Path], out: &Path) -> Result<(), String> {
        if pdfs.is_empty() {
            return Err("no PDFs to merge".to_string());
        }
        for p in pdfs {
            if !p.is_file() {
                return Err(format!("PDF not found: {}", p.display()));
            }
        }
        if let Ok(s) = std::process::Command::new("pdfunite")
            .args(pdfs.iter().map(|p| p.as_os_str()))
            .arg(out)
            .status()
        {
            if s.success() {
                return Ok(());
            }
        }
        let mut cmd = std::process::Command::new("qpdf");
        cmd.arg("--empty").arg("--pages");
        for p in pdfs {
            cmd.arg(p);
        }
        cmd.arg("--").arg(out);
        match cmd.status() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("pdf merge failed: {s}")),
            Err(e) => Err(format!("no PDF tool available (pdfunite/qpdf): {e}")),
        }
    }
}

pub struct HashVerifier;
impl HashVerifier {
    /// Verify `file` against `hash` (SHA-256 hex, optionally prefixed
    /// with `sha256:`). Uses `sha256sum`.
    pub fn verify(file: &Path, hash: &str) -> Result<bool, String> {
        if !file.is_file() {
            return Err(format!("file not found: {}", file.display()));
        }
        let expected = hash
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or(hash.trim())
            .to_ascii_lowercase();
        if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("invalid sha256 hash: {hash}"));
        }
        let out = std::process::Command::new("sha256sum")
            .arg(file)
            .output()
            .map_err(|e| format!("sha256sum unavailable: {e}"))?;
        if !out.status.success() {
            return Err("sha256sum failed".to_string());
        }
        let actual = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        Ok(actual == expected)
    }
}

pub struct FileSharing;
impl FileSharing {
    /// Discover network shares from `/etc/fstab` (cifs/nfs/sshfs entries)
    /// plus Avahi-advertised SMB services when `avahi-browse` is present.
    pub fn discover_shares() -> Vec<String> {
        let mut shares = Vec::new();
        if let Ok(fstab) = std::fs::read_to_string("/etc/fstab") {
            for line in fstab.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() >= 3
                    && matches!(fields[2], "cifs" | "nfs" | "nfs4" | "sshfs" | "davfs")
                {
                    shares.push(format!("{}:{}", fields[2], fields[0]));
                }
            }
        }
        if let Ok(out) = std::process::Command::new("avahi-browse")
            .args(["-art", "_smb._tcp"])
            .output()
        {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(rest) = line.strip_prefix("=") {
                        if let Some((_, addr)) = rest.split_once("address = ") {
                            let addr = addr.trim();
                            if !addr.is_empty() {
                                shares.push(format!("smb://{addr}"));
                            }
                        }
                    }
                }
            }
        }
        shares.sort();
        shares.dedup();
        shares
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_get_actions() {
        let mut fme = FileManagerExtensions::new();
        fme.register_action(FileManagerAction {
            name: "Resize Image".to_string(),
            command: "mogrify -resize 50% %f".to_string(),
            extensions: vec!["jpg".to_string(), "png".to_string()],
        });
        let actions = fme.get_actions_for_file(Path::new("photo.jpg"));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].name, "Resize Image");
    }

    #[test]
    fn test_get_actions_no_match() {
        let mut fme = FileManagerExtensions::new();
        fme.register_action(FileManagerAction {
            name: "Resize".to_string(),
            command: "cmd".to_string(),
            extensions: vec!["jpg".to_string()],
        });
        let actions = fme.get_actions_for_file(Path::new("doc.txt"));
        assert!(actions.is_empty());
    }

    #[test]
    fn test_templates() {
        let mut fme = FileManagerExtensions::new();
        fme.add_template(FileTemplate {
            name: "Empty Document".to_string(),
            content: "hello".to_string(),
        });
        let dir = std::env::temp_dir().join(format!("fme-test-{}", std::process::id()));
        let dest = dir.join("sub").join("new.txt");
        assert!(fme.create_from_template("Empty Document", &dest).is_ok());
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "hello");
        assert!(fme.create_from_template("Unknown", &dest).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_emblems() {
        let mut fme = FileManagerExtensions::new();
        let path = PathBuf::from("report.pdf");
        fme.tag_file(path.clone(), FileEmblem::Work);
        fme.tag_file(path.clone(), FileEmblem::Important);
        let emblems = fme.get_emblems(&path);
        assert_eq!(emblems.len(), 2);
        assert!(emblems.contains(&FileEmblem::Work));
    }

    #[test]
    fn test_sequential_rename() {
        let files = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let renamed = BulkRenamer::rename_sequential(&files, "doc_");
        assert_eq!(renamed[0].file_name().unwrap(), "doc_1.txt");
        assert_eq!(renamed[1].file_name().unwrap(), "doc_2.txt");
    }

    #[test]
    fn test_archive_manager() {
        let dir = std::env::temp_dir().join(format!("arc-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        std::fs::write(&f, b"data").unwrap();
        let out = dir.join("out.tar");
        assert!(ArchiveManager::create_archive(&[f.as_path()], &out).is_ok());
        assert!(out.is_file());
        let dest = dir.join("extracted");
        assert!(ArchiveManager::extract_archive(&out, &dest).is_ok());
        assert_eq!(std::fs::read_to_string(dest.join("a.txt")).unwrap(), "data");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_run_script() {
        let fme = FileManagerExtensions::new();
        let dir = std::env::temp_dir().join(format!("nemo-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("compress.sh");
        std::fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
        let sp = script.to_str().unwrap();
        assert!(fme.run_nemo_script(sp, &[Path::new("a.txt")]).is_ok());
        assert!(fme.run_nemo_script("", &[Path::new("a.txt")]).is_err());
        assert!(fme
            .run_nemo_script("definitely-missing-action", &[Path::new("a.txt")])
            .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_rename_regex() {
        let files = vec![PathBuf::from("img_001.jpg"), PathBuf::from("doc.txt")];
        let renamed = BulkRenamer::rename_regex(&files, r"_(\d+)", "");
        assert_eq!(renamed[0].file_name().unwrap(), "img.jpg");
        assert_eq!(renamed[1].file_name().unwrap(), "doc.txt");
    }

    #[test]
    fn test_hash_verify() {
        let dir = std::env::temp_dir().join(format!("hash-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("f.bin");
        std::fs::write(&f, b"abc").unwrap();
        let hash = String::from_utf8_lossy(
            &std::process::Command::new("sha256sum")
                .arg(&f)
                .output()
                .unwrap()
                .stdout,
        )
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
        assert_eq!(HashVerifier::verify(&f, &hash), Ok(true));
        assert_eq!(HashVerifier::verify(&f, &"0".repeat(64)), Ok(false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
