use hmod_load::{load_hmod, load_hmod_file};
use sha2::{Digest, Sha512};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use zip::write::FileOptions;
use zip::ZipWriter;

#[test]
fn a_well_formed_package_passes_and_a_bad_hash_does_not() {
    let wasm = fake_wasm();
    let good = pack(&wasm, &sha512(&wasm));
    let report = load_hmod(&good).expect("pacote válido");
    assert_eq!(report.id, "create_lite");
    assert!(report.wasm_bytes > 8);

    let bad = pack(&wasm, &"ab".repeat(64));
    let error = load_hmod(&bad).expect_err("hash trocado");
    assert!(error.0.contains("SHA-512"), "{error}");
}

#[test]
fn the_built_hmod_is_what_the_dedicated_server_would_open() {
    let path = dist_hmod();
    if !path.is_file() {
        eprintln!(
            "sem {}; gere com HORIZON_SRC=<fork f1bb66f> bash scripts/build-hmod.sh",
            path.display()
        );
        return;
    }
    let report = load_hmod_file(&path).unwrap_or_else(|err| {
        panic!(
            "o .hmod em {} não carregaria no Horizon: {err}",
            path.display()
        )
    });
    assert_eq!(report.id, "create_lite");
    assert!(report.wasm_bytes > 8);
}

fn dist_hmod() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dist/create_lite.hmod")
}

fn sha512(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(128);
    for byte in Sha512::digest(bytes) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn fake_wasm() -> Vec<u8> {
    let mut wasm = b"\0asm\x01\x00\x00\x00".to_vec();
    for name in ["horizon_layout", "horizon_in", "horizon_hook"] {
        wasm.extend(name.as_bytes());
    }
    wasm
}

fn pack(wasm: &[u8], hash: &str) -> Vec<u8> {
    let manifest = format!(
        "id = \"create_lite\"\nname = \"Create Lite\"\nversion = \"0.1.0\"\napi = \"0.2\"\nside = \"both\"\n\n[wasm]\nsha512 = \"{hash}\"\ntoolchain = \"1.99.1\"\n"
    );
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("horizon-mod.toml", options).unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.start_file("mod.wasm", options).unwrap();
        zip.write_all(wasm).unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}
