#[path = "../src/kernel.rs"]
mod kernel;
use kernel::{Aperture, draw, stride};
#[test]
fn reject_invalid_controls() {
    for r in [0.0, -0.1, 48.01, f64::NAN, f64::INFINITY] {
        assert!(Aperture::new(r, 6, 90., 10.).is_none());
    }
    for n in [0, 2, 11] {
        assert!(Aperture::new(20., n, 90., 10.).is_none());
    }
    for e in [-1., 17., f64::NAN] {
        assert!(Aperture::new(20., 6, 90., e).is_none());
    }
    for r in [0.25, 48.] {
        assert!(Aperture::new(r, 3, 90., 10.).is_some());
    }
}
#[test]
#[ignore = "Requires a visible SM 120 card"]
fn validate_pixels() {
    let lens = Aperture::new(5., 6, 90., 2.).unwrap();
    for bytes in [4, 8] {
        let (w, h) = (293, 73);
        let row = stride(w, bytes);
        let mut src = vec![0; row * h as usize];
        let mut dst = vec![0; src.len()];
        for pixels in src.chunks_exact_mut(row) {
            for pix in pixels[..w as usize * bytes].chunks_exact_mut(bytes) {
                if bytes == 4 {
                    pix.copy_from_slice(&[255, 120, 80, 60])
                } else {
                    pix.copy_from_slice(&[0, 128, 0, 60, 0, 40, 0, 30])
                }
            }
        }
        draw(w, h, bytes, &mut src, &mut dst, &lens, false).unwrap();
        for (a, b) in src.chunks_exact(row).zip(dst.chunks_exact(row)) {
            for (v, o) in a[..w as usize * bytes]
                .chunks_exact(bytes)
                .zip(b.chunks_exact(bytes))
            {
                if bytes == 4 {
                    assert_eq!(v, o)
                } else {
                    for (i, j) in v.as_chunks::<2>().0.iter().zip(o.as_chunks::<2>().0) {
                        assert!(
                            u16::from_le_bytes([i[0], i[1]])
                                .abs_diff(u16::from_le_bytes([j[0], j[1]]))
                                <= 1
                        );
                    }
                }
            }
        }
        src[bytes / 4 - 1] = 0;
        let error = draw(w, h, bytes, &mut src, &mut dst, &lens, false).unwrap_err();
        assert!(error.contains("transparent"));
    }
    kernel::reset();
}
