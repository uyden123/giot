//! SHA-256 through Windows BCrypt (`BCryptCreateHash`, `BCryptHashData`, `BCryptFinishHash`), no extra crate.

use std::io::Read;
use windows::Win32::Security::Cryptography::{BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE};

const CHUNK_BYTES: usize = 64 * 1024;

/// One running hash; the handle is destroyed on drop.
struct Hasher(BCRYPT_HASH_HANDLE);

impl Hasher {
    fn new() -> Option<Hasher> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        let status = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) };
        (status.is_ok() && !handle.is_invalid()).then_some(Hasher(handle))
    }

    fn update(&mut self, data: &[u8]) -> bool {
        data.is_empty() || unsafe { BCryptHashData(self.0, data, 0) }.is_ok()
    }

    fn finish(self) -> Option<[u8; 32]> {
        let mut out = [0u8; 32];
        unsafe { BCryptFinishHash(self.0, &mut out, 0) }.is_ok().then_some(out)
    }
}

impl Drop for Hasher {
    fn drop(&mut self) {
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

/// SHA-256 of `data`; `None` when BCrypt fails.
pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut hasher = Hasher::new()?;
    hasher.update(data).then_some(())?;
    hasher.finish()
}

/// SHA-256 of a file, streamed in chunks (the exe is a few MB).
pub fn sha256_file(path: &std::path::Path) -> Option<[u8; 32]> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Hasher::new()?;
    let mut chunk = vec![0u8; CHUNK_BYTES];
    loop {
        let read = file.read(&mut chunk).ok()?;
        if read == 0 {
            return hasher.finish();
        }
        hasher.update(&chunk[..read]).then_some(())?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(hash: [u8; 32]) -> String {
        hash.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn known_vectors_hash_the_same_in_memory_and_from_a_file() {
        assert_eq!(hex(sha256(b"").expect("hash")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(sha256(b"abc").expect("hash")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let dir = crate::paths::TempDir::new("hash-file");
        let path = dir.0.join("blob.bin");
        let blob: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &blob).expect("write");
        assert_eq!(sha256_file(&path), sha256(&blob), "chunked and one-shot agree");
        assert_eq!(sha256_file(&dir.0.join("missing.bin")), None);
    }
}
