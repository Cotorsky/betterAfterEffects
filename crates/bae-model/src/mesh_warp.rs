//! AE Mesh Warp patch decoding, shared by import and legacy project playback.

type P = [f64; 2];
/// BAE's grid, sampled from the AE mesh `data`; `None` when it is not one.
pub fn grid(data: &[u8]) -> Option<Vec<u8>> {
    sample(data, false)
}

// Older BAE imports interpreted the two dimensions as columns then rows.
fn sample(data: &[u8], legacy: bool) -> Option<Vec<u8>> {
    let be = |i: usize| -> Option<u32> {
        Some(u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?))
    };
    let (rows, cols) = (be(0)? as usize, be(4)? as usize);
    let (cols, rows) = if legacy { (rows, cols) } else { (cols, rows) };
    if !(2..=32).contains(&cols) || !(2..=32).contains(&rows) || data.len() != 20 + cols * rows * 40
    {
        return None;
    }
    let f = |i: usize| {
        f64::from(f32::from_be_bytes(
            data[20 + i * 4..24 + i * 4].try_into().expect("4 bytes"),
        ))
    };
    // Vertex (r, c): point k (0 vertex, 1 up, 2 right, 3 down, 4 left).
    let point = |r: usize, c: usize, k: usize| -> P {
        let i = (r * cols + c) * 10 + k * 2;
        [f(i), f(i + 1)]
    };
    let bezier = |a: P, b: P, c: P, d: P, t: f64| -> P {
        let s = 1.0 - t;
        std::array::from_fn(|k| {
            s * s * s * a[k] + 3.0 * s * s * t * b[k] + 3.0 * s * t * t * c[k] + t * t * t * d[k]
        })
    };
    const N: usize = 32;
    let mut out = vec![N as u8, N as u8];
    for j in 0..N {
        for i in 0..N {
            let (u, v) = (i as f64 / (N - 1) as f64, j as f64 / (N - 1) as f64);
            let x = u * (cols - 1) as f64;
            let y = v * (rows - 1) as f64;
            let (c, r) = ((x as usize).min(cols - 2), (y as usize).min(rows - 2));
            let (s, t) = (x - c as f64, y - r as f64);
            let (p00, p10, p01, p11) = (
                point(r, c, 0),
                point(r, c + 1, 0),
                point(r + 1, c, 0),
                point(r + 1, c + 1, 0),
            );
            let top = bezier(p00, point(r, c, 2), point(r, c + 1, 4), p10, s);
            let bottom = bezier(p01, point(r + 1, c, 2), point(r + 1, c + 1, 4), p11, s);
            let left = bezier(p00, point(r, c, 3), point(r + 1, c, 1), p01, t);
            let right = bezier(p10, point(r, c + 1, 3), point(r + 1, c + 1, 1), p11, t);
            let at: P = std::array::from_fn(|k| {
                (1.0 - t) * top[k] + t * bottom[k] + (1.0 - s) * left[k] + s * right[k]
                    - ((1.0 - s) * (1.0 - t) * p00[k]
                        + s * (1.0 - t) * p10[k]
                        + (1.0 - s) * t * p01[k]
                        + s * t * p11[k])
            });
            for (k, rest) in [u, v].into_iter().enumerate() {
                out.extend_from_slice(&((at[k] - rest) as f32).to_le_bytes());
            }
        }
    }
    Some(out)
}

/// Recover an unedited static mesh in an older project. Never reinterpret
/// an authored displacement field or infer topology from an unrelated grid.
pub fn repair_original(data: &[u8], field: &[u8], rows: usize, cols: usize) -> Option<Vec<u8>> {
    if rows == cols
        || !(1..=31).contains(&rows)
        || !(1..=31).contains(&cols)
        || data.get(0..4)? != (rows as u32 + 1).to_be_bytes()
        || data.get(4..8)? != (cols as u32 + 1).to_be_bytes()
        || sample(data, true)? != field
    {
        return None;
    }
    grid(data)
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
        let g = grid(&input).unwrap();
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
        let mut old = sample(&bytes, true).unwrap();
        let correct = grid(&bytes).unwrap();
        assert_ne!(old, correct);
        assert_eq!(repair_original(&bytes, &old, 17, 8), Some(correct.clone()));
        assert_eq!(repair_original(&bytes, &correct, 17, 8), None);
        assert_eq!(repair_original(&bytes, &old, 8, 17), None);
        assert_eq!(repair_original(&bytes[..60], &old, 17, 8), None);
        old[37] ^= 1;
        assert_eq!(repair_original(&bytes, &old, 17, 8), None);
    }
}
