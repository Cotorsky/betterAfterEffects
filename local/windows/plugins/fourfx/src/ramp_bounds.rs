//! YY_Ramp+ can fill the nominal layer outside the incoming pixel bounds.
//! Include that domain for every full-resolution request, even a bounds-only
//! query. Clipping the result to the smaller rectangle would discard pixels.
use super::ae;

fn include_layer(rect: &mut ae::PF_LRect, width: i32, height: i32) {
    if width > 0 && height > 0 && rect.left < rect.right && rect.top < rect.bottom {
        rect.left = rect.left.min(0);
        rect.top = rect.top.min(0);
        rect.right = rect.right.max(width);
        rect.bottom = rect.bottom.max(height);
    }
}

pub(super) fn apply(input: &ae::PF_InData, out: &mut ae::PF_PreRenderOutput) {
    // BAE maps its input origin and verifies a smaller resident tile itself.
    // Expanding its maximum would make that exact-size fast path miss.
    static HOST: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::current_exe().is_ok_and(|p| {
            p.file_name().is_some_and(|v| {
                [
                    "AfterFX.exe",
                    "AfterFX.com",
                    "aerendercore.exe",
                    "aerender.exe",
                ]
                .iter()
                .any(|name| v.eq_ignore_ascii_case(name))
            })
        })
    });
    if !*HOST {
        return;
    }
    let (x, y) = (input.downsample_x, input.downsample_y);
    if x.num > 0 && y.num > 0 && x.num as u32 == x.den && y.num as u32 == y.den {
        include_layer(&mut out.max_result_rect, input.width, input.height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds([left, top, right, bottom]: [i32; 4]) -> [i32; 4] {
        let mut rect = ae::PF_LRect {
            left,
            top,
            right,
            bottom,
        };
        include_layer(&mut rect, 760, 1044);
        [rect.left, rect.top, rect.right, rect.bottom]
    }

    #[test]
    fn same_maximum_for_offset_input_and_full_frame() {
        // The same layer returned the two different maxima for tiles and
        // full frames. The rightmost 15 pixels belong to the gradient.
        let shifted = bounds([-16, 6, 745, 1051]);
        assert_eq!(shifted, [-16, 0, 760, 1051]);
        assert_eq!(shifted, bounds([-16, 0, 760, 1051]));
    }

    #[test]
    fn keep_empty_or_larger_worlds() {
        for r in [[0, 0, 0, 0], [-45, -7, 790, 1100], [0, 0, 760, 1044]] {
            assert_eq!(bounds(r), r);
        }
    }
}
