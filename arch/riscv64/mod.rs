//! SigmaOS — RISC-V 64-bit Architecture Module
//! SPDX-License-Identifier: GPL-3.0-or-later
//! Inspired by Linux arch/riscv/ and FreeBSD sys/riscv/
#![allow(dead_code, unused)]

pub mod trap;

/// Initialize all RISC-V 64-bit subsystems.
/// Called once from kernel_main after early boot.
pub fn initialize() {
    trap::init();
}
