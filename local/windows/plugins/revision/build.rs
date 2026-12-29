use std::{env, fs, path::PathBuf};
fn main() {
    let f = PathBuf::from("inputs/files.tsv");
    println!("cargo:rerun-if-changed={}", f.display());
    let mut out = String::from("&[");
    if f.exists() {
        for line in fs::read_to_string(f).unwrap().lines() {
            let bits: Vec<_> = line.split('\t').collect();
            assert_eq!(bits.len(), 3);
            assert!(bits[0].ends_with(".aex") && !bits[0].contains(['/', '\\', ':']));
            assert!(bits[1].len() == 64 && bits[1].bytes().all(|x| x.is_ascii_hexdigit()));
            out.push_str(&format!(
                "({:?},{:?},{}u32),",
                bits[0],
                bits[1],
                bits[2].parse::<u32>().unwrap()
            ));
        }
    }
    out.push_str("] as &[(&str,&str,u32)]");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("pins.rs"),
        out,
    )
    .unwrap();
}
