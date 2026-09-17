//! Token Authority Handshake program.
//!
//! Turns a one-step `SetAuthority` into a handshake: the holder proposes,
//! the receiver acknowledges, the holder executes. The program never holds
//! an authority; every authority update is a CPI signed by the holder.
//!
//! The instruction processors land in a later step; this build is a stub
//! that rejects every instruction, so the toolchain, ELF and test harness
//! can be verified first.

#![no_std]

mod entrypoint;
mod processor;
