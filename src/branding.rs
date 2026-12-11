//! Display identity for the Lite edition. Storage and IPC use their existing identifiers.

#[cfg(feature = "lite")]
pub const NAME: &str = "Nhevio";
#[cfg(not(feature = "lite"))]
pub const NAME: &str = "ctdozlite";

#[cfg(feature = "lite")]
pub const VERSION: &str = "0.1.7-rc.1";
#[cfg(not(feature = "lite"))]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
