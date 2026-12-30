//! Compatibility for unedited rectangular grids from earlier imports.
//! New meshes, keyframes and grid interpolation use the core Mesh implementation.
use crate::effect::mesh::Mesh;

/// Recover an unedited static mesh in an older project. Never reinterpret
/// an authored displacement field or infer topology from an unrelated grid.
pub fn repair_original(data: &[u8], field: &[u8], rows: usize, cols: usize) -> Option<Vec<u8>> {
    if rows == cols
        || !(1..=31).contains(&rows)
        || !(1..=31).contains(&cols)
        || data.get(0..4)? != (rows as u32 + 1).to_be_bytes()
        || data.get(4..8)? != (cols as u32 + 1).to_be_bytes()
    {
        return None;
    }
    let mut mesh = Mesh::read(data)?;
    if mesh.grid() != field {
        return None;
    }
    mesh.size.swap(0, 1);
    Some(mesh.grid())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// An AE mesh of `cols` × `rows` vertices, undistorted, then `edit`ed.
    fn mesh(cols: usize, rows: usize, edit: impl Fn(usize, usize, &mut [f32; 10])) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&(rows as u32).to_be_bytes());
        data.extend_from_slice(&(cols as u32).to_be_bytes());
        data.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0d, 0x0d]);
        let (dx, dy) = (1.0 / (cols - 1) as f32, 1.0 / (rows - 1) as f32);
        for r in 0..rows {
            for c in 0..cols {
                let (x, y) = (c as f32 * dx, r as f32 * dy);
                let mut v = [
                    x,
                    y,
                    x,
                    y - dy / 3.0,
                    x + dx / 3.0,
                    y,
                    x,
                    y + dy / 3.0,
                    x - dx / 3.0,
                    y,
                ];
                edit(r, c, &mut v);
                for f in v {
                    data.extend_from_slice(&f.to_be_bytes());
                }
            }
        }
        data
    }

    fn node(grid: &[u8], i: usize, j: usize) -> [f32; 2] {
        let at = 2 + (j * 32 + i) * 8;
        [0, 4].map(|k| f32::from_le_bytes(grid[at + k..at + k + 4].try_into().unwrap()))
    }

    #[test]
    fn rows_precede_columns_and_each_row_runs_horizontally() {
        let input = mesh(9, 18, |_, _, _| {});
        let field = Mesh::read(&input).unwrap().grid();
        let g = repair_original(&input, &field, 17, 8).unwrap();
        for j in 0..32 {
            for i in 0..32 {
                let [x, y] = node(&g, i, j);
                assert!(x.abs() < 1e-5 && y.abs() < 1e-5, "{i},{j} moved by {x},{y}");
            }
        }
    }

    #[test]
    fn only_rebuild_verified_legacy_imports() {
        let bytes = mesh(9, 18, |r, c, v| {
            if (r, c) == (4, 4) {
                v[0] += 0.08
            }
        });
        let mut old = Mesh::read(&bytes).unwrap().grid();
        let mut original = Mesh::read(&bytes).unwrap();
        original.size.swap(0, 1);
        let correct = original.grid();
        assert_ne!(old, correct);
        assert_eq!(repair_original(&bytes, &old, 17, 8), Some(correct.clone()));
        assert_eq!(repair_original(&bytes, &correct, 17, 8), None);
        assert_eq!(repair_original(&bytes, &old, 8, 17), None);
        assert_eq!(repair_original(&bytes[..60], &old, 17, 8), None);
        old[37] ^= 1;
        assert_eq!(repair_original(&bytes, &old, 17, 8), None);
    }
}
