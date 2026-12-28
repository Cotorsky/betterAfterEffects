use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut blob = vec![1u8, 0, 0, 0, 0, 0];
    let fields: [(&[u8; 4], Vec<u8>); 12] = [
        (b"kind", 0x65464b54u32.to_le_bytes().to_vec()),
        (b"name", b"\x05Bokeh".to_vec()),
        (b"catg", b"\x0aCROSSPHERE".to_vec()),
        (b"8664", b"CotorskyMain\0".to_vec()),
        (b"ePVR", 2u32.to_le_bytes().to_vec()),
        (b"eSVR", 0x001b000du32.to_le_bytes().to_vec()),
        (b"eVER", 0x000a0001u32.to_le_bytes().to_vec()),
        (b"eINF", vec![0, 0]),
        (b"eGLO", 0x06000021u32.to_le_bytes().to_vec()),
        (b"eGL2", 0x08201480u32.to_le_bytes().to_vec()),
        (b"eMNA", b"\x10CROSSPHERE_Bokeh".to_vec()),
        (b"aeFL", vec![0; 4]),
    ];
    blob.extend_from_slice(&(fields.len() as u32).to_le_bytes());
    for (key, mut data) in fields {
        blob.extend_from_slice(b"MIB8");
        blob.extend(key.iter().rev());
        blob.extend_from_slice(&0u32.to_le_bytes());
        let n = if key == b"eINF" {
            2
        } else {
            data.len().next_multiple_of(4)
        };
        blob.extend_from_slice(&(n as u32).to_le_bytes());
        data.resize(n.next_multiple_of(4), 0);
        blob.extend_from_slice(&data);
    }
    fs::write(dir.join("abi.bin"), blob).unwrap();
    fs::write(dir.join("effect.rc"), "16000 PiPL \"abi.bin\"\n").unwrap();
    assert!(
        Command::new("rc.exe")
            .current_dir(&dir)
            .args(["/nologo", "/foeffect.res", "effect.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-cdylib-link-arg={}",
        dir.join("effect.res").display()
    );
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=cuda/bokeh.cu");
    println!("cargo:rerun-if-changed=cuda/compile.py");
    let bin = dir.join("bokeh.cubin");
    assert!(
        Command::new("python")
            .args(["-X", "utf8", "cuda/compile.py"])
            .arg(&bin)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-env=BAE_CUDA_KERNEL={}", bin.display());
}
