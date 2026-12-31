//! Qué aplicaciones suenan en Linux, qué micrófonos hay, y cómo escuchar solo uno de ellos.
//!
//! Habla el protocolo de PulseAudio, que PipeWire también atiende: sirve en Pop!_OS, en Ubuntu
//! y en sistemas más antiguos, sin depender de la versión de PipeWire.

#[cfg(target_os = "linux")]
mod desktop;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", test))]
mod mix;
#[cfg(target_os = "linux")]
mod programs;
#[cfg(target_os = "linux")]
mod pulse;
#[cfg(target_os = "linux")]
pub use linux::LinuxCatalog;
