use crate::protocol::*;
use anyhow::{Context, Result, ensure};
use harfrust::{Buffer, Direction, Feature, ShapeOptions, ShaperFont};
use seccompiler::{BpfProgram, SeccompAction, SeccompFilter};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    string::StringId,
};
use std::io::{Read, Write};
use tiny_skia::*;

struct Pen(PathBuilder);
impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
fn rgb(s: &str) -> Color {
    let n = u32::from_str_radix(&s[1..], 16).unwrap();
    Color::from_rgba8((n >> 16) as u8, (n >> 8) as u8, n as u8, 255)
}
fn shape(font: &ShaperFont, line: &str, p: &Preview) -> Result<Buffer> {
    let mut buf = Buffer::new();
    buf.push_str(line);
    buf.set_direction(if p.direction == "rtl" {
        Direction::RightToLeft
    } else {
        Direction::LeftToRight
    });
    buf.set_language(Some(
        p.language
            .parse()
            .map_err(|_| anyhow::anyhow!("language"))?,
    ));
    buf.guess_segment_properties();
    let features: Vec<_> = p
        .features
        .iter()
        .map(|(k, v)| {
            Feature::new(
                harfrust::Tag::new(k.as_bytes().try_into().unwrap()),
                *v as u32,
                ..,
            )
        })
        .collect();
    harfrust::shape(font, &mut buf, ShapeOptions::new().features(&features))?;
    Ok(buf)
}
fn raster(bytes: Vec<u8>, p: &Preview, mark: &str) -> Result<Vec<u8>> {
    let source = harfrust::Font::new(bytes.clone(), 0).context("face")?;
    let face = FontRef::new(&bytes)?;
    let location = face
        .axes()
        .location(p.axes.iter().map(|(tag, v)| (tag.as_str(), *v)));
    // Normalize once, including avar, for both advances and outlines.
    let instance = source
        .instance_builder()
        .normalized_coords(location.coords().iter().copied())
        .build();
    let font = ShaperFont::new(&instance);
    let outlines = face.outline_glyphs();
    let upem = face
        .metrics(Size::unscaled(), LocationRef::default())
        .units_per_em as f32;
    ensure!(upem > 0.);
    let mut image = Pixmap::new(p.width_px, p.height_px).context("dimensions")?;
    image.fill(rgb(&p.background));
    let mut paint = Paint::default();
    paint.set_color(rgb(&p.foreground));
    let mut missing = false;
    let size = p.size_px as f32;
    let baseline =
        (p.height_px as f32 - size * p.line_height * (p.text.split('\n').count() - 1) as f32) / 2.
            + size * 0.34;
    for (i, line) in p
        .text
        .split('\n')
        .chain((!mark.is_empty()).then_some(mark))
        .enumerate()
    {
        let watermark = i >= p.text.split('\n').count();
        let px = if watermark { 14. } else { size };
        let scale = px / upem;
        let buf = shape(&font, line, p)?;
        let info = buf.glyph_infos();
        let pos = buf.glyph_positions();
        let advance = |j: usize| {
            pos[j].x_advance as f32 * scale
                + if !watermark
                    && info
                        .get(j + 1)
                        .is_some_and(|g| g.cluster != info[j].cluster)
                {
                    p.tracking
                } else {
                    0.
                }
        };
        let width: f32 = (0..info.len()).map(advance).sum();
        let mut x = match if watermark { "right" } else { &p.align } {
            "center" => (p.width_px as f32 - width) / 2.,
            "right" => p.width_px as f32 - width - 16.,
            _ => 16.,
        };
        let y = if watermark {
            p.height_px as f32 - 10.
        } else {
            baseline + i as f32 * size * p.line_height
        };
        for (j, g) in info.iter().enumerate() {
            missing |= g.glyph_id == 0;
            let mut pen = Pen(PathBuilder::new());
            outlines
                .get(skrifa::GlyphId::new(g.glyph_id))
                .context("outline")?
                .draw(DrawSettings::unhinted(Size::new(px), &location), &mut pen)?;
            if let Some(path) = pen.0.finish() {
                image.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::from_row(
                        1.,
                        0.,
                        0.,
                        -1.,
                        x + pos[j].x_offset as f32 * scale,
                        y - pos[j].y_offset as f32 * scale,
                    ),
                    None,
                );
            }
            x += advance(j);
        }
    }
    let mut out = vec![missing as u8];
    out.extend(image.encode_png()?);
    Ok(out)
}

fn inspect(bytes: &[u8]) -> Result<Vec<u8>> {
    ensure!(bytes.starts_with(b"OTTO") || bytes.starts_with(&[0, 1, 0, 0]));
    let face = FontRef::new(bytes)?;
    ensure!(face.outline_glyphs().format().is_some());
    let name = |id| {
        face.localized_strings(id)
            .english_or_first()
            .map(|s| s.to_string())
    };
    let axes: Vec<_> = face
        .axes()
        .iter()
        .map(|axis| Axis {
            tag: axis.tag().to_string(),
            min: axis.min_value(),
            default: axis.default_value(),
            max: axis.max_value(),
        })
        .collect();
    let instances: Vec<_> = face
        .named_instances()
        .iter()
        .filter_map(|instance| {
            Some(Instance {
                name: name(instance.subfamily_name_id())?,
                axes: axes
                    .iter()
                    .map(|a| a.tag.clone())
                    .zip(instance.user_coords())
                    .collect(),
            })
        })
        .collect();
    Ok(serde_json::to_vec(
        &serde_json::json!({"axes":axes,"instances":instances,"family":name(StringId::FAMILY_NAME),"style":name(StringId::SUBFAMILY_NAME),"version":name(StringId::VERSION_STRING),"glyphs":face.metrics(Size::unscaled(),LocationRef::default()).glyph_count}),
    )?)
}

fn jail() -> Result<()> {
    use libc::*;
    for (kind, n) in [(RLIMIT_AS, 256 << 20), (RLIMIT_CPU, 4), (RLIMIT_CORE, 0)] {
        let bound = rlimit {
            rlim_cur: n,
            rlim_max: n,
        };
        // SAFETY: valid pointer to a live rlimit. Changes affect only this worker.
        ensure!(unsafe { setrlimit(kind, &bound) } == 0);
    }
    let calls = [
        SYS_read,
        SYS_write,
        SYS_close,
        SYS_brk,
        SYS_mmap,
        SYS_mremap,
        SYS_munmap,
        SYS_mprotect,
        SYS_madvise,
        SYS_futex,
        SYS_clock_gettime,
        SYS_getrandom,
        SYS_rt_sigreturn,
        SYS_rt_sigaction,
        SYS_rt_sigprocmask,
        SYS_sigaltstack,
        SYS_exit,
        SYS_exit_group,
    ];
    let program: BpfProgram = SeccompFilter::new(
        calls.into_iter().map(|n| (n, vec![])).collect(),
        SeccompAction::KillProcess,
        SeccompAction::Allow,
        std::env::consts::ARCH.try_into()?,
    )?
    .try_into()?;
    seccompiler::apply_filter(&program)?;
    Ok(())
}
pub fn worker() -> Result<()> {
    jail()?;
    let mut input = Vec::new();
    std::io::stdin().take(17 << 20).read_to_end(&mut input)?;
    let split = input.iter().position(|c| *c == 10).context("frame")?;
    let job: Option<(Preview, String)> = serde_json::from_slice(&input[..split])?;
    let font = input.split_off(split + 1);
    let output = match job {
        Some((p, m)) => raster(font, &p, &m)?,
        None => inspect(&font)?,
    };
    std::io::stdout().write_all(&output)?;
    Ok(())
}
pub async fn run(font: Vec<u8>, job: Option<(&Preview, &str)>, ms: u64) -> Result<Vec<u8>> {
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    tokio::time::timeout(std::time::Duration::from_millis(ms), async {
        let mut child = tokio::process::Command::new("/proc/self/exe")
            .arg("worker")
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        input.write_all(&serde_json::to_vec(&job)?).await?;
        input.write_all(b"\n").await?;
        input.write_all(&font).await?;
        drop(input);
        let mut output = vec![];
        child
            .stdout
            .take()
            .unwrap()
            .take(10 << 20)
            .read_to_end(&mut output)
            .await?;
        ensure!(
            child.wait().await?.success() && !output.is_empty() && output.len() < 10 << 20,
            "worker rejected font or settings"
        );
        Ok(output)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    const SANS: &[u8] = include_bytes!("../fixtures/v1/DejaVuSans.ttf");
    fn sample(text: &str) -> Preview {
        serde_json::from_value(serde_json::json!({"family_id":"sans","style_id":"regular","text":text,"width_px":400,"height_px":100})).unwrap()
    }
    #[test]
    fn shaping() {
        let f = harfrust::Font::new(SANS.to_vec(), 0).unwrap();
        let font = ShaperFont::new(&f);
        let mut p = sample("office");
        let latin = shape(&font, "office", &p).unwrap();
        p.features.insert("liga".into(), false);
        assert!(
            latin.glyph_infos().len() < shape(&font, "office", &p).unwrap().glyph_infos().len()
        );
        p.direction = "rtl".into();
        p.language = "ar".into();
        let arabic = shape(&font, "سلام", &p).unwrap();
        let info = arabic.glyph_infos();
        assert!(
            info.len() < 4
                && info.iter().all(|g| g.glyph_id != 0)
                && info[0].cluster > info.last().unwrap().cluster
        );
    }
    #[test]
    fn golden() {
        for (name, p) in [
            ("latin", sample("Office · café")),
            (
                "arabic",
                Preview {
                    direction: "rtl".into(),
                    language: "ar".into(),
                    ..sample("سلام")
                },
            ),
        ] {
            let data = raster(SANS.to_vec(), &p, "").unwrap();
            assert_eq!(data[0], 0);
            let path = format!("fixtures/v1/{name}.png");
            if std::env::var_os("UPDATE_GOLDEN").is_some() {
                std::fs::write(&path, &data[1..]).unwrap();
            }
            let expected = Pixmap::load_png(path).unwrap();
            let actual = Pixmap::decode_png(&data[1..]).unwrap();
            assert_eq!(
                (expected.width(), expected.height()),
                (actual.width(), actual.height())
            );
            let difference: u64 = expected
                .data()
                .iter()
                .zip(actual.data())
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum();
            assert!(difference < actual.data().len() as u64 / 4);
        }
    }
    #[test]
    fn malformed_font() {
        assert!(inspect(b"ttcf").is_err());
        assert!(inspect(b"OTTO").is_err());
    }
}
