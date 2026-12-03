//! WinFsp çekirdek sürücüsünü doğrudan kumanda eden motor.
//!
//! `winfsp-rs` sarmalayıcısı kullanılmaz: `read_directory` marker'ı ve tampon
//! yaşam süresi oradaki yorum hataları yüzünden çalışmıyordu. Burada
//! `FSP_FILE_SYSTEM_INTERFACE` doğrudan doldurulur.
//!
//! Atomik yapı: her dosya tek sorumluluk.
//!   wide.rs      — UTF-16 ve NTSTATUS yardımcıları
//!   state.rs     — callback'lerin paylaştığı durum
//!   host.rs      — birim bağlama, dispatcher, kaldırma
//!   interface/   — callback tabloları

mod dll;
mod host;
mod interface;
mod params;
mod state;
mod wide;

pub use host::NativeHost;
pub use state::FsState;
pub use wide::STATUS_SUCCESS;
