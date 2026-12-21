---
name: sigmaos-kernel-maintenance
description: Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-kernel.
---

# SigmaOS-kernel — Component Maintenance Skill

Use this skill whenever modifying `SigmaOS-kernel` code, tests, manifests, or documentation.

## 1. Component Identity

| Field | Value |
|-------|-------|
| **Name** | `SigmaOS-kernel` |
| **Kebab** | `kernel` |
| **Description** | SigmaOS kernel core: scheduler, VFS, syscall gate, memory, plus the migrated Rust module tree (desktop, filesystem, network, security research modules) |
| **Version** | 0.1.0 |
| **Kind** | component |
| **Category** | Platform |
| **Language** | rust |
| **License** | GPL-3.0-or-later |
| **Tier** | Tier 1 |
| **Provides** | "kernel", "scheduler", "vfs", "syscall-gate", "memory" |
| **Depends on** | None declared |

## 2. Current Status

- **Working State:** Implemented — see STATUS.md
- **Maturity:** See STATUS.md
- **Test Evidence:** 3 cargo #[test] cases; see STATUS.md for verification evidence
- **Next Milestone:** See STATUS.md §1 and wiki REMAINING_WORK.md backlog
- **CI Workflows:** see .github/workflows/
- **Git State:** `main` @ 030e6c2; uncommitted changes present

## 3. Rules & Guidelines

### 3.1 Non-Negotiable Directives (all SigmaOS repos)

- **SigmaOS Identity Only:** No upstream distro names, trademarks, or project references in shipped code, CLI output, comments, or UI strings. Internal skills and gap matrices may name competitors for benchmarking only.
- **No Demo, No Stub:** Every scaffold, `todo!()`, `unimplemented!()`, or dummy output must be real, tested, production-ready code before the work is considered done.
- **No Unsafe Code:** Rust crates enforce `#![forbid(unsafe_code)]` at the crate root. Exceptions only for kernel/driver/FFI crates with explicit, justified, reviewed `unsafe` blocks.
- **GPL-3.0-or-later:** All SigmaOS components carry `GPL-3.0-or-later`. Never introduce an incompatible license or strip license headers.
- **Zero Hardcoded Secrets:** No API keys, tokens, passwords, or private keys in source, configuration files, or logs. Use environment variables or `SigmaOS-secret-manager`.

### 3.2 Component-Specific Rules

### Kernel-Specific Rules
- **Memory Safety:** `#![forbid(unsafe_code)]` at crate root. Exceptions only for arch-specific code with explicit, justified `unsafe` blocks.
- **Syscall Interface:** Stable syscall numbers; never break userspace ABI.
- **Boot Verification:** QEMU boot test in CI for every kernel change.
- **Module Isolation:** Each subsystem (scheduler, VFS, network, security) is a separate module with clear boundaries.

### 3.3 Build & Test Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## 4. Competitor Gap Analysis

Compare this component against open-source operating system equivalents. Never surface competitor names in shipped code or UI — use them only in internal skills, gap matrices, and wiki benchmarks.

| Competitor OS | Equivalent Feature | SigmaOS Status | Gap | Action |
|---------------|-------------------|----------------|-----|--------|
| Arch Linux (archiso, mkinitcpio) | Live ISO build & installer | SigmaOS-ISO exists | Verify BIOS + UEFI boot, QEMU verification | Add QEMU boot verification to CI |
| Debian (live-build, mmdebstrap) | Debian live image build | Partial | Cross-arch QEMU staging, reproducible builds | Complete ISO-build integration |
| NixOS (nixos-rebuild, flakes) | Atomic generation rollback | SigmaOS-generations partial | Complete bootloader hook | Add bootloader rollback integration |

## 5. Verification Gate (before any commit)

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

For `[contract]` (`provides` / `depends_on`) changes, also run:
```sh
make verify   # in sigmaos-work/SigmaOS/
```

## 6. Fleet Sync Requirements

- Keep `COMPONENT.toml` truthful: `description` must not be a placeholder, `provides` and `depends_on` must be accurate.
- Keep `AGENTS.md` current — must reference this skill and build/test commands.
- Keep `tools-sigmaos.sh` functional (`info`, `test`, `build`, `check`, `status` commands).
- Keep `wiki/` free of `$comp` placeholders; sync to GitHub Wiki (`SigmaOS.wiki.git`).
- Keep `STATUS.md` dated and accurate.
- Run `make verify` in `sigmaos-work/SigmaOS/` when `[contract]` fields change.

## 7. How to Apply This Skill

AI agents must load this skill before modifying `SigmaOS-kernel`:

```
Load: ~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md
Load: ~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md
Load: .agents/skills/sigmaos-kernel-maintenance/SKILL.md
Load: skills/sigmaos-kernel-maintenance/SKILL.md   (alternate path)
```

For domain-specific rules (Debian packaging, kernel development, desktop GUI, network protocols, security/auth, storage/filesystem), also load the matching domain skill from `~/.agents/skills/`.
