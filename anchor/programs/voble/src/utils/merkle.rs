use solana_program::keccak;
use anchor_lang::prelude::*;

/// Hash a player pubkey WITH their index as a Merkle tree leaf
/// This prevents winner manipulation by binding position to identity
/// leaf = keccak(index_le_bytes || pubkey_bytes)
pub fn hash_leaf_with_index(index: u32, pubkey: &Pubkey) -> [u8; 32] {
    let mut data = [0u8; 36];
    data[..4].copy_from_slice(&index.to_le_bytes());
    data[4..].copy_from_slice(pubkey.as_ref());
    keccak::hash(&data).to_bytes()
}

/// Verify a Merkle proof for inclusion
/// 
/// # Arguments
/// * `proof` - Array of sibling hashes from leaf to root
/// * `root` - The Merkle root to verify against
/// * `leaf` - The leaf hash to verify
/// 
/// # Returns
/// * `true` if the proof is valid, `false` otherwise
pub fn verify_proof(proof: &[[u8; 32]], root: &[u8; 32], leaf: [u8; 32]) -> bool {
    let mut computed = leaf;
    let mut buf = [0u8; 64];

    for node in proof {
        // Sort the pair to ensure consistent hashing order
        if computed <= *node {
            buf[..32].copy_from_slice(&computed);
            buf[32..].copy_from_slice(node);
        } else {
            buf[..32].copy_from_slice(node);
            buf[32..].copy_from_slice(&computed);
        }
        computed = keccak::hash(&buf).to_bytes();
    }

    computed == *root
}

#[cfg(test)]
mod tests {
    use super::*;
    use anchor_lang::prelude::Pubkey;

    #[test]
    fn test_hash_leaf_with_index() {
        let pubkey = Pubkey::new_unique();
        let hash = hash_leaf_with_index(0, &pubkey);
        assert_eq!(hash.len(), 32);
        // Different index produces different hash
        let hash2 = hash_leaf_with_index(1, &pubkey);
        assert_ne!(hash, hash2);
    }
}
