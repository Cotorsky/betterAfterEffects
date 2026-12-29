use std::{env, fs, path::PathBuf};
fn main() {
    let f = PathBuf::from("inputs/witness.tsv");
    println!("cargo:rerun-if-changed={}", f.display());
    let mut names = String::from("Preset");
    let mut values = String::new();
    if f.exists() {
        let input = fs::read_to_string(f).unwrap();
        for line in input.lines() {
            let cells: Vec<_> = line.split('\t').collect();
            assert_eq!(cells.len(), 9);
            let title = cells[0];
            assert!(
                title.is_ascii() && !title.contains(['|', '\0', '"', '\\']) && !title.is_empty()
            );
            names.push('|');
            names.push_str(title);
            let nums: Vec<_> = cells[1..]
                .iter()
                .map(|s| s.parse::<f64>().unwrap())
                .collect();
            assert!(nums.iter().all(|v| v.is_finite()) && [1., 2.].contains(&nums[4]));
            values.push_str(&format!(
                "({:?},{:?},{:?},{:?},{},{:?},{:?},{:?}),",
                nums[0], nums[1], nums[2], nums[3], nums[4] as i32, nums[5], nums[6], nums[7]
            ));
        }
    }
    let code =
        format!("static ENTRIES: &CStr = c{names:?};\nstatic STYLES:&[Style]=&[{values}];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("styles.rs"),
        code,
    )
    .unwrap();
}
