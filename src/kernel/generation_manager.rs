#![allow(clippy::new_without_default)]
#![allow(clippy::manual_memcpy)]
#![allow(clippy::manual_strip)]
#![allow(clippy::type_complexity)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(dead_code)]
#![allow(clippy::items_after_test_module)]
#![allow(clippy::doc_lazy_continuation)]
#![allow(clippy::empty_line_after_doc_comments)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::collapsible_if)]
#![allow(clippy::collapsible_match)]
#![allow(clippy::unnecessary_lazy_evaluations)]

// NixOS-Style: Atomic Inode Pointer-Swap Generation Manager
// In monolithic systems, updates copy gigabytes of files, leading to fragmentation and potential boot failures.
// SigmaOS achieves sub-millisecond, zero-copy system rollbacks by storing configurations as content-addressed nodes and swapping directory inodes.

// (no_std only applicable at crate root - removed)

use std::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    pub id: u32,
    pub root_inode: u64,
    pub created_at: u64,
}

/// Represents a purely functional content-addressed derivation.
///
/// `output_path` is a deterministic content address: SHA-256 over the
/// derivation name, sorted inputs, and builder script, rendered as
/// `/nix/store/<hash>-<name>` — same inputs always produce the same path.
#[derive(Debug, Clone)]
pub struct NixDerivation {
    pub name: &'static str,
    pub inputs: Vec<&'static str>,    // Input derivation hashes/paths
    pub builder_script: &'static str, // Build instructions
    pub output_path: String,          // Computed unique content-addressed path
}

impl NixDerivation {
    pub fn new(
        name: &'static str,
        inputs: Vec<&'static str>,
        builder_script: &'static str,
    ) -> Self {
        use sha2::Digest;
        let mut hasher = sha2::Sha256::new();
        hasher.update(name.as_bytes());
        let mut sorted = inputs.clone();
        sorted.sort_unstable();
        for input in &sorted {
            hasher.update(input.as_bytes());
            hasher.update([0u8]);
        }
        hasher.update(builder_script.as_bytes());
        let digest = hasher.finalize();
        let hash: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Self {
            name,
            inputs,
            builder_script,
            output_path: format!("/nix/store/{}-{}", &hash[..32], name),
        }
    }
}

pub struct GenerationManager {
    generations: Vec<Generation>,
    active_generation_idx: Option<usize>,
}

impl GenerationManager {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            generations: Vec::new(),
            active_generation_idx: None,
        }
    }

    /// Registers a new immutable configuration snapshot node
    pub fn create_generation(
        &mut self,
        root_inode: u64,
        timestamp: u64,
    ) -> Result<u32, &'static str> {
        let next_id = (self.generations.len() + 1) as u32;
        let gen = Generation {
            id: next_id,
            root_inode,
            created_at: timestamp,
        };
        self.generations.push(gen);
        Ok(next_id)
    }

    /// Perform a sub-millisecond, zero-copy atomic update/rollback by swapping root pointers
    pub fn swap_active_generation(&mut self, generation_id: u32) -> Result<u64, &'static str> {
        for (idx, gen) in self.generations.iter().enumerate() {
            if gen.id == generation_id {
                self.active_generation_idx = Some(idx);
                return Ok(gen.root_inode); // New root filesystem sector mapped
            }
        }
        Err("Target system generation not found")
    }

    /// Retrieve the currently active system generation info
    pub fn get_active_generation(&self) -> Option<&Generation> {
        self.active_generation_idx.map(|idx| &self.generations[idx])
    }

    /// Get the total number of generations
    pub fn generation_count(&self) -> usize {
        self.generations.len()
    }

    /// Remove old generations to reclaim space (keeps last N generations)
    pub fn cleanup_old_generations(&mut self, keep_count: usize) {
        while self.generations.len() > keep_count {
            self.generations.remove(0);
            if let Some(idx) = self.active_generation_idx {
                if idx > 0 {
                    self.active_generation_idx = Some(idx - 1);
                }
            }
        }
    }
}

impl Default for GenerationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nixos_atomic_generation_swap() {
        let mut manager = GenerationManager::new();
        // Create Generation 1 (Early Boot Node)
        assert_eq!(manager.create_generation(0x1000, 1718900000).unwrap(), 1);
        // Create Generation 2 (Post-Update Node)
        assert_eq!(manager.create_generation(0x2000, 1718910000).unwrap(), 2);

        // Perform transactional update (active = Gen 2)
        let active_inode = manager.swap_active_generation(2).unwrap();
        assert_eq!(active_inode, 0x2000);
        assert_eq!(manager.get_active_generation().unwrap().id, 2);

        // Instant sub-millisecond rollback (active = Gen 1)
        let rollback_inode = manager.swap_active_generation(1).unwrap();
        assert_eq!(rollback_inode, 0x1000);
        assert_eq!(manager.get_active_generation().unwrap().id, 1);
    }

    #[test]
    fn test_generation_cleanup() {
        let mut manager = GenerationManager::new();

        // Create 5 generations
        for i in 1..=5 {
            manager
                .create_generation(i * 0x1000, 1718900000 + i)
                .unwrap();
        }

        assert_eq!(manager.generation_count(), 5);

        // Keep only 3 generations
        manager.cleanup_old_generations(3);

        assert_eq!(manager.generation_count(), 3);
    }

    #[test]
    fn test_invalid_generation_swap() {
        let mut manager = GenerationManager::new();
        manager.create_generation(0x1000, 1718900000).unwrap();

        // Try to swap to non-existent generation
        let result = manager.swap_active_generation(999);
        assert!(result.is_err());
    }

    #[test]
    fn test_nix_derivation_deterministic_content_address() {
        let deriv = NixDerivation::new(
            "neofetch",
            vec!["/nix/store/glibc-hash", "/nix/store/bash-hash"],
            "make install",
        );

        assert_eq!(deriv.name, "neofetch");
        assert_eq!(deriv.inputs.len(), 2);
        assert!(deriv.output_path.starts_with("/nix/store/"));
        assert!(deriv.output_path.ends_with("-neofetch"));

        // Same inputs (any order) + script → identical content address
        let deriv2 = NixDerivation::new(
            "neofetch",
            vec!["/nix/store/bash-hash", "/nix/store/glibc-hash"],
            "make install",
        );
        assert_eq!(deriv.output_path, deriv2.output_path);

        // Different inputs → different address
        let deriv3 = NixDerivation::new("neofetch", vec!["/nix/store/other"], "make install");
        assert_ne!(deriv.output_path, deriv3.output_path);
    }
}
