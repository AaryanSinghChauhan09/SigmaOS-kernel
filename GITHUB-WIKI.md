# SigmaOS kernel — repository Wiki fallback

This page is the repository-hosted documentation because the dedicated GitHub Wiki is not initialized. It describes the code currently present on GitHub `main`.

## Current status

- Maturity should be treated as scaffold/early alpha until kernel functionality is wired into the build and validated on a target.
- The current executable implements a small in-memory start/stop state and three unit tests.
- The component manifest claims kernel-core, scheduler, and syscall-entry capabilities, but the current CI-tested target does not demonstrate those capabilities. Treat that contract and its maturity evidence as a gap to reconcile.
- Formatting, clippy with warnings denied, and the three executable tests pass on the current main after the CI repair.
- This repository is not yet evidence of a bootable or hardware-tested operating system kernel.

## Architecture and boundaries

Keep the intended kernel architecture layered: architecture-specific entry and interrupt code, memory and process primitives, scheduler, syscall boundary, and filesystem/device interfaces. Do not expose hardware details through high-level policy APIs. No kernel subsystem should be described as implemented until it is compiled into a target and covered by deterministic tests.

## Connections

- Fleet component registry and integration scripts: [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS).
- The manifest is [`COMPONENT.toml`](COMPONENT.toml); current code and tests define the implemented behavior.
- Keep driver, boot, memory, scheduler, and userland interfaces replaceable and explicitly versioned before other repositories depend on them.

## Rules for future agents

1. Read `AGENTS.md`, `COMPONENT.toml`, and this page before changing kernel contracts.
2. Do not report stubs, plans, test names, or manifest declarations as working kernel features.
3. Keep low-level code isolated behind small interfaces; document invariants at every hardware boundary.
4. Use fail-fast typed errors for invalid state and deterministic tests for transition, interrupt, and failure paths.
5. Keep unsafe code forbidden unless a separately reviewed hardware boundary makes it essential and records its safety invariants.
6. Keep architecture, device policy, and scheduler policy separated. Avoid blocking work in interrupt context and prove concurrency assumptions.
7. Require reproducible builds and target-specific CI before claiming cross-compilation or device support.
8. Update the component manifest, status, tests, changelog, connector registry, and this page together when the contract changes.
9. Preserve GPL-3.0-or-later and one remote `main` branch; merge tested feature branches only after their CI passes.

## Development roadmap

1. Align `COMPONENT.toml` maturity and provides with executable, compiled functionality.
2. Integrate a minimal kernel library and boot path into the actual build, replacing demonstration state code with working subsystem code.
3. Add target and emulator CI for boot, memory, scheduling, syscall, and device boundaries before expanding declared support.

## Verification evidence

The current main passed `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` (three executable tests) in the merged CI repair.
