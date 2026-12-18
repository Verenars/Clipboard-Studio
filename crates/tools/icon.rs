//! Rebuild the icon from the repository root with stable Rust and macOS tools.
//! cargo run --release --locked -p clipboard-tools --bin cs-icon
//!
//! A signed-distance drawing on a 1024-point canvas. The build-time system
//! tools downsample the master, assemble the ICNS file and losslessly compress
//! its PNG representations. Pixel checks run before replacing the asset.
#![forbid(unsafe_code)]

#[path = "icon/compact.rs"]
mod compact;

use std::{
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
};

type Color = [f32; 3];
const WHITE: Color = [255.; 3];

fn color(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b].map(f32::from)
}

fn blend(a: Color, b: Color, alpha: f32) -> Color {
    let t = alpha.clamp(0., 1.);
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}

fn shadow(distance: f32, blur: f32) -> f32 {
    (-0.5 * (distance.max(0.) / blur).powi(2)).exp()
}

// The outer tile uses softened, superelliptic corners. Smaller shapes have
// circular corners. Positive distances are outside each shape.
fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32, power: f32) -> f32 {
    let a = x.abs() - w / 2. + radius;
    let b = y.abs() - h / 2. + radius;
    if a <= 0. || b <= 0. {
        a.max(b) - radius
    } else {
        (a.powf(power) + b.powf(power)).powf(1. / power) - radius
    }
}

fn tile(x: f32, y: f32, d: f32) -> Color {
    let t = (0.25 * x + 0.75 * y - 100.) / 824.;
    let base = blend(color(0x7d69ff), color(0x25228a), t);
    let base = blend(
        base,
        color(0x428aff),
        0.89 * shadow((x - 135.).hypot(y - 333.), 335.),
    );
    let base = blend(
        base,
        color(0x8e4eff),
        0.68 * shadow((x - 910.).hypot(y - 726.), 316.),
    );
    let base = blend(base, color(0x05075b), 0.34 * shadow(-d, 13.) * t);
    let base = blend(base, WHITE, 0.50 * (1. - t) * shadow(-d, 4.));
    blend(base, WHITE, 0.15 * shadow(-d, 1.5))
}

fn board(x: f32, y: f32, base: Color) -> Color {
    let panel = |y| rounded(x - 503., y - 517., 460., 522., 87., 2.3);
    let d = panel(y);
    let t = (0.28 * x + 0.72 * y - 252.) / 510.;
    let mut c = blend(base, color(0x100555), 0.51 * shadow(panel(y - 25.), 30.));
    if panel(y - 11.) <= 0. {
        c = blend(color(0x9badff), color(0x7375db), t);
    }
    if d <= 0. {
        c = blend(WHITE, color(0xdee2ff), t.powi(2));
        c = blend(c, WHITE, 0.84 * shadow(-d, 3.));
    }
    // Dark ink with an inset upper edge and a narrow lower highlight.
    let lines = |y: f32| {
        rounded(x - 503., y - 449., 298., 54., 27., 2.).min(rounded(
            x - 465.,
            y - 555.,
            222.,
            54.,
            27.,
            2.,
        ))
    };
    let line = lines(y);
    if line <= 0. {
        c = blend(color(0x4f52d6), color(0x252697), (x + y - 800.) / 380.);
        c = blend(c, color(0x0f106d), 0.56 * shadow(-lines(y - 4.), 4.));
    } else if lines(y - 4.) <= 0. {
        c = WHITE;
    }
    c
}

fn clasp(x: f32, y: f32, base: Color) -> Color {
    let x = x - 503.;
    let clip = |y: f32| {
        let bar = rounded(x, y - 294., 224., 94., 39., 2.2);
        let arch = x.hypot(y - 259.) - 52.;
        let join = (1. - (arch - bar).abs() / 20.).max(0.);
        arch.min(bar) - 5. * join.powi(2)
    };
    let mut c = blend(base, color(0x11105f), 0.40 * shadow(clip(y - 12.), 11.));
    let d = clip(y);
    if clip(y - 6.) < 9. {
        c = blend(color(0xf3f8ff), color(0xb9bffc), (y - 228.) / 124.);
    }
    if d <= 0. {
        c = blend(
            color(0x777cfe),
            color(0x3032b3),
            (y - 226. + x * 0.14) / 115.,
        );
        c = blend(c, WHITE, 0.28 * shadow(-d, 2.));
        if x.hypot(y - 258.) < 20. {
            c = blend(color(0xc2cafa), WHITE, (y - 238.) / 26.);
        }
    }
    c
}

fn badge(x: f32, y: f32, base: Color) -> Color {
    let (x, y) = (x - 687., y - 685.);
    let d = x.hypot(y) - 126.;
    let mut c = blend(
        base,
        color(0x030651),
        0.49 * shadow(x.hypot(y - 17.) - 126., 21.),
    );
    if x.hypot(y - 7.) < 126. {
        c = color(0x108989);
    }
    if d <= 0. {
        let t = (x * 0.40 + y * 0.75 + 96.) / 198.;
        c = blend(color(0x48efd6), color(0x01aaa6), t);
        c = blend(c, WHITE, (0.62 - t * 0.4) * shadow(-d, 4.));
        // Distance to two joined round-capped segments.
        let tick = |y: f32| {
            let p = ((x + 58. + y - 1.) * 0.5).clamp(0., 39.);
            let q = ((x + 19. - y + 40.) * 0.5).clamp(0., 79.);
            (x + 58. - p)
                .hypot(y - 1. - p)
                .min((x + 19. - q).hypot(y - 40. + q))
                - 20.
        };
        c = blend(c, color(0x007b87), 0.42 * shadow(tick(y - 4.), 4.));
        if tick(y) <= 0. {
            c = WHITE;
        }
    }
    c
}

fn pixel(x: f32, y: f32) -> [u8; 4] {
    let silhouette = |y| rounded(x - 512., y - 512., 824., 824., 230., 2.45);
    let d = silhouette(y);
    if d > 0. {
        let alpha = 63. * shadow(silhouette(y - 16.), 19.);
        return [0, 0, 0, alpha as u8];
    }
    let c = board(x, y, tile(x, y, d));
    let [r, g, b] = badge(x, y, clasp(x, y, c)).map(|v| v.round() as u8);
    [b, g, r, 255]
}

fn master() -> Vec<u8> {
    // Uncompressed, top-down BGRA Targa at twice the maximum output resolution.
    const SIZE: u16 = 2048;
    let mut bytes = Vec::with_capacity(18 + 4 * usize::from(SIZE).pow(2));
    bytes.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(&SIZE.to_le_bytes());
    bytes.extend_from_slice(&SIZE.to_le_bytes());
    bytes.extend_from_slice(&[32, 0x28]);
    let point = |n| (f32::from(n) + 0.5) / 2.;
    for y in 0..SIZE {
        for x in 0..SIZE {
            bytes.extend_from_slice(&pixel(point(x), point(y)));
        }
    }
    bytes
}

fn run(command: &mut Command) -> io::Result<()> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(io::Error::other(format!(
            "{command:?} başarısız oldu. {}",
            String::from_utf8_lossy(&result.stderr)
        )));
    }
    Ok(())
}

fn generate(dir: &Path, target: &Path) -> io::Result<()> {
    let image = dir.join("master.tga");
    let set = dir.join("ClipboardStudio.iconset");
    fs::create_dir(&set)?;
    fs::write(&image, master())?;
    for size in [16, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let pixels = (size * scale).to_string();
            let name = format!("icon_{size}x{size}{suffix}.png");
            run(Command::new("/usr/bin/sips")
                .args(["-s", "format", "png", "-z", &pixels, &pixels])
                .arg(&image)
                .arg("--out")
                .arg(set.join(name)))?;
        }
    }
    let archive = dir.join("assembled.icns");
    run(Command::new("/usr/bin/iconutil")
        .args(["-c", "icns", "-o"])
        .arg(&archive)
        .arg(set))?;
    // iconutil may encode its input again, so compact the final container.
    let original = fs::read(archive)?;
    let compacted = compact::icon(&original, dir)?;
    let verified = dir.join("verified.icns");
    fs::write(&verified, &compacted)?;
    fs::rename(verified, target)?;
    println!(
        "ClipboardStudio.icns  {} → {} bayt",
        original.len(),
        compacted.len()
    );
    Ok(())
}

/// Stage on the same volume as the destination for an atomic final rename.
/// Never reuse or clean a folder left by another process.
fn scratch(assets: &Path) -> io::Result<PathBuf> {
    for attempt in 0..128 {
        let dir = assets.join(format!(".icon-{}-{attempt}", std::process::id()));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("Simge için geçici klasör oluşturulamadı."))
}

fn main() -> io::Result<()> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    fs::create_dir_all(&assets)?;
    let dir = scratch(&assets)?;
    let result = generate(&dir, &assets.join("ClipboardStudio.icns"));
    result.and(fs::remove_dir_all(dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn staging_is_private_and_never_reuses_an_existing_directory() -> io::Result<()> {
        let root = scratch(&std::env::temp_dir())?;
        let result = (|| {
            let first = scratch(&root)?;
            fs::write(first.join("marker"), b"keep")?;
            let second = scratch(&root)?;
            assert_ne!(first, second);
            assert_eq!(second.metadata()?.permissions().mode() & 0o077, 0);
            assert_eq!(second.read_dir()?.count(), 0);
            assert_eq!(fs::read(first.join("marker"))?, b"keep");
            Ok(())
        })();
        result.and(fs::remove_dir_all(root))
    }

    #[test]
    fn icon_has_clear_margins_and_a_soft_shadow() {
        for (x, y) in [(512., 0.), (512., 1024.), (0., 512.), (1024., 512.)] {
            assert_eq!(pixel(x, y)[3], 0);
        }
        assert!((1..255).contains(&pixel(512., 936.)[3]));
    }

    #[test]
    fn ink_paper_and_tick_are_distinct() {
        assert!(pixel(503., 449.)[2] < 100);
        assert!(pixel(503., 496.)[2] > 220);
        assert_eq!(pixel(668., 725.), [255; 4]);
        assert!(pixel(687., 615.)[1] > 180);
    }
}
