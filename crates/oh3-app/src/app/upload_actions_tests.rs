//! What the Website tab's upload section asks of the app (ADR 0027): saving, testing and trusting. No test reaches the
//! keychain or the network: the password save and the connection test are parameters, and each fake can be held until
//! a test releases it, to see the states in between.

mod common;
mod page;
mod password;
mod save;
mod testing;
mod trust;
