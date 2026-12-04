//! Telegram engine, split by responsibility.
//! `mod.rs` keeps only shared plumbing: transport calls, module wiring and
//! the re-export every other module imports.

use std::sync::Arc;
use std::path::{Path, PathBuf};

use crate::virtual_tree as vt;

use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use grammers_tl_types as tl;
use tl::{Serializable, Identifiable, RemoteCall};

mod auth;
pub mod credentials;
mod qr_diag;
mod cache;
mod core;
mod paths;
mod settings;
pub(crate) mod support;
mod sync;
pub(crate) mod transfer;

#[cfg(test)]
mod tests;

pub use core::{Engine, FileInfo};
pub(crate) use core::new_cmd;
pub(crate) use paths::*;
pub(crate) use support::*;

/// Telegram rate limits arrive as `FLOOD_WAIT_<seconds>` (or the premium
/// variant). Failing the whole transfer on the first hit loses the file, so the
/// call is retried after the requested pause. Three attempts is the ceiling:
/// beyond that the error is reported instead of hanging forever.
pub(crate) async fn retry_flood<T, E, F, Fut>(mut operation: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    let mut attempt = 0u32;
    loop {
        match operation().await {
            Ok(value) => return Ok(value),
            Err(error) => {
                let message = error.to_string();
                match flood_seconds(&message) {
                    Some(seconds) if attempt < 3 => {
                        let pause = seconds.min(300);
                        tokio::time::sleep(std::time::Duration::from_secs(pause)).await;
                        attempt += 1;
                    }
                    _ => return Err(message),
                }
            }
        }
    }
}

/// `FLOOD_WAIT_42` / `FLOOD_PREMIUM_WAIT_42` -> 42
pub(crate) fn flood_seconds(message: &str) -> Option<u64> {
    // Both spellings occur: FLOOD_WAIT_N and FLOOD_PREMIUM_WAIT_N.
    let start = message.find("FLOOD_WAIT_").map(|index| index + "FLOOD_WAIT_".len())
        .or_else(|| message.find("FLOOD_PREMIUM_WAIT_").map(|index| index + "FLOOD_PREMIUM_WAIT_".len()))?;
    let digits: String = message[start..].chars().take_while(|character| character.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { digits.parse().ok() }
}

pub(crate) fn auth_err(e: impl std::fmt::Display) -> String {
    format!("Telegram yetki doğrulaması başarısız: {}", e)
}

// auth.exportLoginToken#b7e085fe api_id:int api_hash:string except_ids:Vector<long> = auth.LoginToken;
// auth.importLoginToken#95ac5ce4 token:bytes = auth.LoginToken;
// grammers 0.12 does not ship these calls; we declare them from the TL schema.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportLoginToken {
    pub api_id: i32,
    pub api_hash: String,
    pub except_ids: Vec<i64>,
}
impl Identifiable for ExportLoginToken { const CONSTRUCTOR_ID: u32 = 0xb7e085fe; }
impl Serializable for ExportLoginToken {
    fn serialize(&self, sink: &mut impl FnMut(&[u8])) {
        Self::CONSTRUCTOR_ID.serialize(sink);
        self.api_id.serialize(sink);
        self.api_hash.serialize(sink);
        self.except_ids.serialize(sink);
    }
}
impl RemoteCall for ExportLoginToken { type Return = tl::enums::auth::LoginToken; }

#[derive(Debug, Clone, PartialEq)]
pub struct ImportLoginToken { pub token: Vec<u8> }
impl Identifiable for ImportLoginToken { const CONSTRUCTOR_ID: u32 = 0x95ac5ce4; }
impl Serializable for ImportLoginToken {
    fn serialize(&self, sink: &mut impl FnMut(&[u8])) {
        Self::CONSTRUCTOR_ID.serialize(sink);
        self.token.serialize(sink);
    }
}
impl RemoteCall for ImportLoginToken { type Return = tl::enums::auth::LoginToken; }
