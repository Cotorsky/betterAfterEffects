//! A folder as one `.baeplugin` file to be given away.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use bae_update::signature::measure;
use zip::write::SimpleFileOptions;

use crate::{Problem, Staged};

/// The extension of a package.
pub const EXTENSION: &str = "baeplugin";

/// A package that was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    pub file: PathBuf,
    pub size: u64,
    pub sha256: String,
}

/// Writes the package that was looked at to `to`, or into that folder as `<id>-<version>`. The
/// same files make the same package, byte for byte.
pub fn pack(staged: &Staged, to: &Path) -> Result<Packed, Problem> {
    let to = match to.is_dir() {
        true => to.join(format!(
            "{}-{}.{EXTENSION}",
            staged.id(),
            staged.package.version()
        )),
        false => to.to_owned(),
    };
    let part = to.with_extension("part");
    let written = write(staged, &part).and_then(|()| fs::rename(&part, &to));
    if let Err(error) = written {
        let _ = fs::remove_file(&part);
        return Err(Problem::from(error).at(to.parent().unwrap_or(&to)));
    }
    let (size, sha256) = measure(&to)?;
    Ok(Packed {
        file: to,
        size,
        sha256,
    })
}

fn write(staged: &Staged, to: &Path) -> io::Result<()> {
    let mut zip = zip::ZipWriter::new(fs::File::create(to)?);
    // (Without a time: it would be another package every time.)
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    for (name, path) in &staged.files {
        zip.start_file(name.as_str(), options)
            .map_err(io::Error::other)?;
        zip.write_all(&fs::read(path)?)?;
    }
    zip.finish().map_err(io::Error::other)?.sync_all()
}
