//! ProRes movies of BAE's own encoder ([`bae_media::mov_animation`]), read again: on macOS by the
//! system's decoder, on Windows by BAE's. (Elsewhere the component reads ProRes.)
#![cfg(any(windows, target_vendor = "apple"))]

mod common;

use bae_media::export::{AudioEncodeSettings, EncoderFormat as _};
use bae_media::mov_animation::AnimationFormat;
use bae_media::{
    AlphaMode, AudioBuffer, AudioSource as _, ColorInfo, ColorPrimaries, CpuFrame, EncodeSettings,
    FileAudio, FrameRate, FrameRequest, MatrixCoefficients, MediaFormats, OpenOptions, PixelAspect,
    PixelFormat, ProResProfile, TransferFunction, VideoCodec,
};
use common::pattern::{code_pixel, frame_of};

const PROFILES: [(ProResProfile, &str); 6] = [
    (ProResProfile::Proxy, "prores422proxy"),
    (ProResProfile::Lt, "prores422lt"),
    (ProResProfile::Standard, "prores422"),
    (ProResProfile::Hq, "prores422hq"),
    (ProResProfile::P4444, "prores4444"),
    (ProResProfile::P4444Xq, "prores4444xq"),
];
const FRAMES: u32 = 7;

/// Frame `n` as bar code, 16 bit; the alpha rises from the left to the right.
fn coded_frame(n: u32, [width, height]: [u32; 2]) -> CpuFrame {
    let mut data = Vec::new();
    for _ in 0..height {
        for x in 0..width {
            let [r, g, b, _] = code_pixel(n, x, width).map(|v| u16::from(v) * 257);
            let alpha = (x * 65535 / width.max(2).saturating_sub(1)).min(65535) as u16;
            data.extend([r, g, b, alpha].into_iter().flat_map(u16::to_ne_bytes));
        }
    }
    CpuFrame {
        width,
        height,
        format: PixelFormat::Rgba16,
        data,
        alpha: AlphaMode::Straight,
        color: ColorInfo::srgb(),
        pixel_aspect: PixelAspect::SQUARE,
    }
}

#[test]
fn every_profile_is_read_with_its_alpha_tags_and_sound() {
    let dir = tempfile::tempdir().unwrap();
    // (Odd ones, too: the last macroblocks hang over.)
    for (size, rate) in [
        ([128, 64], FrameRate::FPS_25),
        ([131, 77], FrameRate::FPS_29_97),
    ] {
        for (profile, name) in PROFILES {
            let path = dir.path().join(format!("{name} {}.mov", size[0]));
            let [width, height] = size;
            let codec = VideoCodec::ProRes(profile);
            let mut settings = EncodeSettings::new(path.clone(), codec, width, height, rate);
            settings.color.primaries = ColorPrimaries::Bt2020;
            settings.color.transfer = TransferFunction::Pq;
            settings.color.matrix = MatrixCoefficients::Bt2020Ncl;
            let deep = profile.supports_alpha();
            if deep {
                settings = settings.with_alpha(AlphaMode::Straight);
            }
            let sound = AudioEncodeSettings {
                sample_rate: 48_000,
                channels: 2,
                codec: "pcm_s16le".into(),
            };
            settings.audio = Some(sound);
            let mut encoder = AnimationFormat.create(&settings).unwrap();
            for n in 0..FRAMES {
                encoder.push_frame_owned(coded_frame(n, size)).unwrap();
            }
            let samples = (0..2 * 9600).map(|i| (i as f32 * 0.02).sin() * 0.5);
            let sound = AudioBuffer {
                sample_rate: 48_000,
                channels: 2,
                samples: samples.collect(),
            };
            encoder.push_audio(&sound).unwrap();
            let output = encoder.finish().unwrap();
            assert_eq!(output.frames, u64::from(FRAMES), "{name}");

            let mut movie = MediaFormats::builtin()
                .open(&path, &OpenOptions::default())
                .unwrap();
            let video = movie.info().video.clone().unwrap();
            assert_eq!(video.codec, name);
            assert_eq!([video.width, video.height], size, "{name}");
            assert_eq!(video.frame_rate, Some(rate), "{name}");
            assert_eq!(video.frame_count, Some(FRAMES.into()), "{name}");
            let color = &video.color;
            assert_eq!(color.primaries, ColorPrimaries::Bt2020, "{name}");
            assert_eq!(color.transfer, TransferFunction::Pq, "{name}");
            for n in [3, 0, 6, 1, 5] {
                let frame = movie.decode_cpu(&FrameRequest::new(n)).unwrap();
                let y = height / 2;
                let shown = frame_of(width, |x| {
                    let [r, g, b, _] = frame.pixel_f32(x, y);
                    [r, g, b, 1.0]
                });
                assert_eq!(i64::from(shown), n, "{name}");
                for x in (0..width).step_by(9) {
                    let (alpha, wanted) = (frame.pixel_f32(x, y)[3], x as f32 / (width - 1) as f32);
                    let wanted = if deep { wanted } else { 1.0 };
                    assert!((alpha - wanted).abs() < 1e-3, "{name} {x}: {alpha}");
                }
            }
            let mut sound = FileAudio::open(&path).unwrap();
            let heard = sound.read(0, 20_000).unwrap();
            assert_eq!((heard.sample_rate, heard.channels), (48_000, 2), "{name}");
            assert_eq!(heard.frames(), 9600, "{name}");
            let far = |(a, b): (&f32, f32)| (a - b).abs();
            let wanted = (0..2 * 9600).map(|i| (i as f32 * 0.02).sin() * 0.5);
            let most = heard
                .samples
                .iter()
                .zip(wanted)
                .map(far)
                .fold(0.0, f32::max);
            assert!(most < 1e-3, "{name}: {most}");
        }
    }
}
