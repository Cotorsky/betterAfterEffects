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
        for pixels in src.chunks_exact_mut(row) {
            for pix in pixels[..w as usize * bytes].chunks_exact_mut(bytes) {
                if bytes == 4 {
                    pix.copy_from_slice(&[255, 120, 80, 60])
                } else {
                    pix.copy_from_slice(&[0, 128, 0, 60, 0, 40, 0, 30])
                }
            }
        }
        let (_, dst, _) = draw(w, h, bytes, &lens, |v| v.copy_from_slice(&src)).unwrap();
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
        let error = draw(w, h, bytes, &lens, |v| v.copy_from_slice(&src)).unwrap_err();
        assert!(error.contains("transparent"));
    }
    kernel::reset();
}

#[test]
#[ignore = "Requires a visible SM 120 card"]
fn concurrent_staging_is_bounded() {
    use std::sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    let peak = AtomicUsize::new(0);
    let active = AtomicUsize::new(0);
    let start = Barrier::new(8);
    let lens = Aperture::new(5., 6, 90., 2.).unwrap();
    let tight = std::env::var_os("BAE_TEST_LOW_VRAM").is_some()
        || std::env::var_os("BAE_TEST_LOW_RAM").is_some();
    std::thread::scope(|s| {
        let mut jobs = Vec::new();
        for _ in 0..8 {
            jobs.push(s.spawn(|| {
                start.wait();
                let (_, plane, limited) = draw(640, 360, 8, &lens, |plane| {
                    let n = active.fetch_add(1, SeqCst) + 1;
                    peak.fetch_max(n, SeqCst);
                    // Overlap the copies so an unbounded implementation is visible.
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    for pixel in plane.as_chunks_mut::<8>().0 {
                        pixel.copy_from_slice(&[0, 128, 0, 60, 0, 40, 0, 30]);
                    }
                    active.fetch_sub(1, SeqCst);
                })
                .unwrap();
                if tight {
                    assert!(limited);
                }
                plane
            }));
        }
        let reference = jobs.pop().unwrap().join().unwrap();
        for job in jobs {
            assert!(reference == job.join().unwrap());
        }
    });
    eprintln!("Concurrent staging peak {}", peak.load(SeqCst));
    assert!((1..=if tight { 1 } else { 2 }).contains(&peak.load(SeqCst)));
    assert_eq!(active.load(SeqCst), 0);
    kernel::reset();
}
