//! Account security primitives for Halite apps, with no storage or web framework of
//! their own (each app keeps its users its own way):
//!
//! - [`password`]: Argon2id hashing with OWASP's recommended parameters;
//! - [`totp`]: time-based one-time codes (RFC 6238) for two-factor sign-in, each code
//!   usable once;
//! - [`token`]: random secrets stored only as hashes, constant-time comparison;
//! - [`limit`]: lockout with exponential backoff after repeated failures.
//!
//! Moved here from halite-deploy (then halite-cicd) for Halite ID (its story E1-S1); both apps use it.

pub mod limit;
pub mod password;
pub mod token;
pub mod totp;
