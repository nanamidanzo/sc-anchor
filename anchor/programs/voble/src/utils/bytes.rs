//! Byte Array Utilities
//!
//! Provides helper functions for converting between strings and fixed-size byte arrays.
//! Used primarily for period_id storage and retrieval from on-chain accounts.

/// Convert a string to a fixed-size byte array, padding with zeros.
/// Used for period_id storage in accounts.
/// 
/// # Example
/// ```
/// let bytes: [u8; 20] = string_to_bytes("D123");
/// // bytes = [68, 49, 50, 51, 0, 0, 0, ...]
/// ```
pub fn string_to_bytes<const N: usize>(s: &str) -> [u8; N] {
    let mut bytes = [0u8; N];
    let src = s.as_bytes();
    let len = src.len().min(N);
    bytes[..len].copy_from_slice(&src[..len]);
    bytes
}

/// Convert a byte array to a String, trimming null terminators.
/// Used for reading period_id from accounts.
/// 
/// # Example
/// ```
/// let s = bytes_to_string(&[68, 49, 50, 51, 0, 0]);
/// // s = "D123"
/// ```
pub fn bytes_to_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end_matches('\0').to_string()
}
