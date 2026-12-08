use std::format;
use std::string::{String, ToString};
use std::vec::Vec;
// SigmaOS Package Importer Framework
// Facilitates importing and translating packages from Debian (.deb), RPM (Fedora/RHEL),
// and Pacman (Arch Linux) formats into native SigmaOS package recipes.

use crate::sigpkg::{BuildSystem, PackageRecipe, Version};

/// OOP Package Importer Trait
pub trait PackageImporter {
    fn importer_name(&self) -> &'static str;
    fn translate_metadata(&self, raw_metadata: &str) -> Result<PackageRecipe, &'static str>;
}

/// Debian .deb Control File Importer
pub struct DebPackageImporter;

impl DebPackageImporter {
    pub fn new() -> Self {
        DebPackageImporter
    }
}

impl PackageImporter for DebPackageImporter {
    fn importer_name(&self) -> &'static str {
        "Debian Control Importer"
    }

    fn translate_metadata(&self, raw_metadata: &str) -> Result<PackageRecipe, &'static str> {
        let mut name = String::new();
        let mut version_str = String::new();
        let mut description = String::new();
        let mut depends = Vec::new();

        for line in raw_metadata.lines() {
            let parts: Vec<&str> = line.splitn(2, ':').map(|s| s.trim()).collect();
            if parts.len() < 2 {
                continue;
            }

            match parts[0] {
                "Package" => name = parts[1].to_string(),
                "Version" => version_str = parts[1].to_string(),
                "Description" => description = parts[1].to_string(),
                "Depends" => {
                    let deps: Vec<&str> = parts[1].split(',').map(|d| d.trim()).collect();
                    for dep in deps {
                        // Split off versions like "libc6 (>= 2.15)"
                        let dep_name = dep.split_whitespace().next().unwrap_or(dep);
                        depends.push(dep_name.to_string());
                    }
                }
                _ => {}
            }
        }

        if name.is_empty() {
            return Err("Missing 'Package' name in DEB control file");
        }

        // Clean up Debian revision parts if any (e.g. 1.0.0-1 -> 1.0.0)
        let cleaned_ver = version_str.split('-').next().unwrap_or("1.0.0");
        let parsed_version = Version::parse(cleaned_ver).unwrap_or(Version::new(1, 0, 0));

        let mut recipe = PackageRecipe::new(name, parsed_version)
            .with_description(description)
            .with_build_system(BuildSystem::Make)
            .with_build_command("make".to_string());

        // A Debian control file carries no source location or checksum —
        // those live in the .dsc/.changes files. Leave them empty so the
        // caller must supply real values via `with_source` before the
        // recipe can pass `validate()`.

        // We can add translated dependencies to build commands for verification
        for dep in depends {
            let cmd = format!("# depends: {}", dep);
            recipe = recipe.with_install_command(cmd);
        }

        Ok(recipe)
    }
}

/// RedHat .rpm SPEC File Importer
pub struct RpmPackageImporter;

impl RpmPackageImporter {
    pub fn new() -> Self {
        RpmPackageImporter
    }
}

impl PackageImporter for RpmPackageImporter {
    fn importer_name(&self) -> &'static str {
        "RPM SPEC Importer"
    }

    fn translate_metadata(&self, raw_metadata: &str) -> Result<PackageRecipe, &'static str> {
        let mut name = String::new();
        let mut version_str = String::new();
        let mut summary = String::new();
        let mut requires = Vec::new();
        let mut sources: Vec<String> = Vec::new();

        for line in raw_metadata.lines() {
            let parts: Vec<&str> = line.splitn(2, ':').map(|s| s.trim()).collect();
            if parts.len() < 2 {
                continue;
            }

            match parts[0] {
                "Name" => name = parts[1].to_string(),
                "Version" => version_str = parts[1].to_string(),
                "Summary" => summary = parts[1].to_string(),
                "Requires" => {
                    let reqs: Vec<&str> = parts[1].split_whitespace().collect();
                    for req in reqs {
                        requires.push(req.to_string());
                    }
                }
                // SPEC `Source:` / `SourceN:` tags carry the real upstream URL
                key if key == "Source"
                    || (key.starts_with("Source")
                        && key[6..].chars().all(|c| c.is_ascii_digit())) =>
                {
                    sources.push(parts[1].to_string());
                }
                _ => {}
            }
        }

        if name.is_empty() {
            return Err("Missing 'Name' tag in RPM SPEC file");
        }

        let parsed_version = Version::parse(&version_str).unwrap_or(Version::new(1, 0, 0));

        let mut recipe = PackageRecipe::new(name, parsed_version)
            .with_description(summary)
            .with_build_system(BuildSystem::CMake)
            .with_build_command("cmake . && make".to_string());

        // SPEC files name upstream sources but carry no checksums — record
        // the first source URL and leave the hash empty for the caller to
        // fill from the SRPM/repodata.
        if let Some(src) = sources.into_iter().next() {
            recipe = recipe.with_source(src, String::new());
        }

        for req in requires {
            let cmd = format!("# requires: {}", req);
            recipe = recipe.with_install_command(cmd);
        }

        Ok(recipe)
    }
}

/// Arch Linux Pacman PKGBUILD File Importer
pub struct PacmanPackageImporter;

impl PacmanPackageImporter {
    pub fn new() -> Self {
        PacmanPackageImporter
    }
}

impl PackageImporter for PacmanPackageImporter {
    fn importer_name(&self) -> &'static str {
        "Pacman PKGBUILD Importer"
    }

    fn translate_metadata(&self, raw_metadata: &str) -> Result<PackageRecipe, &'static str> {
        let mut name = String::new();
        let mut version_str = String::new();
        let mut description = String::new();
        let mut pkgrel = 1;
        let mut sources: Vec<String> = Vec::new();
        let mut sha256sums: Vec<String> = Vec::new();

        // PKGBUILD arrays (`source=(...)`, `sha256sums=(...)`) may span
        // multiple lines — accumulate quoted values until the closing ')'.
        let mut array_key: Option<&'static str> = None;
        let mut array_buf = String::new();

        for line in raw_metadata.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }

            if let Some(key) = array_key {
                array_buf.push(' ');
                array_buf.push_str(trimmed);
                if trimmed.contains(')') {
                    let values = parse_quoted_values(&array_buf);
                    match key {
                        "source" => sources = values,
                        "sha256sums" => sha256sums = values,
                        _ => {}
                    }
                    array_key = None;
                    array_buf.clear();
                }
                continue;
            }

            let parts: Vec<&str> = trimmed.splitn(2, '=').map(|s| s.trim()).collect();
            if parts.len() < 2 {
                continue;
            }

            // Remove double quotes or single quotes from values
            let val = parts[1].trim_matches(|c| c == '"' || c == '\'');

            match parts[0] {
                "pkgname" => name = val.to_string(),
                "pkgver" => version_str = val.to_string(),
                "pkgdesc" => description = val.to_string(),
                "pkgrel" => pkgrel = val.parse::<u32>().unwrap_or(1),
                "source" | "sha256sums" if parts[1].contains('(') => {
                    if parts[1].contains(')') {
                        let values = parse_quoted_values(parts[1]);
                        match parts[0] {
                            "source" => sources = values,
                            _ => sha256sums = values,
                        }
                    } else {
                        array_key = Some(if parts[0] == "source" {
                            "source"
                        } else {
                            "sha256sums"
                        });
                        array_buf = parts[1].to_string();
                    }
                }
                _ => {}
            }
        }

        // Handle an unterminated array at EOF
        if let Some(key) = array_key {
            let values = parse_quoted_values(&array_buf);
            match key {
                "source" => sources = values,
                "sha256sums" => sha256sums = values,
                _ => {}
            }
        }

        if name.is_empty() {
            return Err("Missing 'pkgname' variable in PKGBUILD");
        }

        let parsed_version = Version::parse(&version_str).unwrap_or(Version::new(1, 0, 0));

        let mut recipe = PackageRecipe::new(name, parsed_version)
            .with_description(description)
            .with_build_system(BuildSystem::Cargo)
            .with_build_command("cargo build --release".to_string())
            .with_pkgrel(pkgrel.to_string());

        // Use the real upstream source URL and checksum from the PKGBUILD
        // when present; leave them empty for the caller otherwise.
        if let Some(src) = sources.into_iter().next() {
            recipe = recipe.with_source(src, sha256sums.into_iter().next().unwrap_or_default());
        }

        Ok(recipe)
    }
}

/// Extract double- or single-quoted values from a PKGBUILD array literal
/// such as `("url1" 'url2')`. Unquoted tokens are ignored.
fn parse_quoted_values(array_literal: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = array_literal.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            out.push(String::from_utf8_lossy(&bytes[start..i]).into_owned());
        }
        i += 1;
    }
    out
}
