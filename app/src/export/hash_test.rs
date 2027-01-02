//! The codes of files as the crate `sha2` gave them before.

use super::files::{hex, sha256_file, Hash};
use rand::{rngs::StdRng, Rng, SeedableRng};
use sha2::{Digest, Sha256};

#[test]
fn codes_are_as_before() {
    let mut r = StdRng::seed_from_u64(8);
    let dir = tempfile::tempdir().unwrap();
    for i in 0..400 {
        let len = if i < 200 { i } else { r.gen_range(0..600_000) };
        let data: Vec<u8> = (0..len).map(|_| r.gen()).collect();
        let (mut new, mut old, mut at) = (Hash::new(), Sha256::new(), 0);
        while at < len {
            let end = (at + r.gen_range(1..1 + len)).min(len);
            new.add(&data[at..end]);
            old.update(&data[at..end]);
            at = end;
        }
        let code = new.end();
        assert_eq!(code, <[u8; 32]>::from(old.clone().finalize()), "{len}");
        assert_eq!(hex(code), format!("{:x}", old.finalize()));
        if i % 20 == 0 {
            let path = dir.path().join("a file");
            std::fs::write(&path, &data).unwrap();
            assert_eq!(sha256_file(&path).unwrap(), code);
        }
    }
    assert_eq!(sha256_file(&dir.path().join("none")).unwrap_err().kind(), std::io::ErrorKind::NotFound);
}
