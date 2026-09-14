//! Token Authority Handshake program.
//!
//! Turns a one-step `SetAuthority` into a handshake: the holder proposes,
//! the receiver acknowledges, the holder executes. The program never holds
//! an authority; every authority update is a CPI signed by the holder.

#![no_std]

extern crate alloc;

mod acknowledge;
mod cancel;
mod entrypoint;
mod execute;
mod expire;
mod processor;
mod propose;
mod record;
mod token;
