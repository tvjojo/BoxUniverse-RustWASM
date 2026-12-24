//! Adobe `.cube` 3D LUT parser (adapted from BoxUniverse V601).
//!
//! Honest scope: `LUT_3D_SIZE` 2..=64, default `DOMAIN_MIN/MAX` (0..1),
//! three floats per texel in red-fastest order. `LUT_1D_SIZE` and non-default
//! domains are rejected explicitly. Values are clamped to 0..1 and stored as
//! RGBA8 in x-fastest order for direct `texImage3D` upload.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lut3D {
    pub size: u32,
    /// `size^3 * 4` bytes, red fastest, alpha 255.
    pub rgba: Vec<u8>,
}

/// Parse `.cube` text into an RGB8/RGBA8 3D LUT.
pub fn parse_cube(text: &str) -> Result<Lut3D, String> {
    let mut size: Option<u32> = None;
    let mut data: Vec<[f32; 3]> = Vec::new();
    let mut domain_min = [0.0f32; 3];
    let mut domain_max = [1.0f32; 3];

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("TITLE") {
            continue;
        }
        if upper.starts_with("LUT_1D_SIZE") {
            return Err("不支持 1D LUT（本工作流仅 3D）".into());
        }
        if let Some(rest) = upper.strip_prefix("LUT_3D_SIZE") {
            let n: u32 = rest
                .trim()
                .parse()
                .map_err(|_| format!("第 {} 行 LUT_3D_SIZE 非法: {line}", line_no + 1))?;
            if !(2..=64).contains(&n) {
                return Err(format!("LUT_3D_SIZE 须在 2..=64（给 {n}）"));
            }
            if size.is_some() {
                return Err("重复的 LUT_3D_SIZE".into());
            }
            size = Some(n);
            continue;
        }
        if upper.starts_with("DOMAIN_MIN") || upper.starts_with("DOMAIN_MAX") {
            let vals = parse_triple(line.split_whitespace().skip(1), line_no)?;
            if upper.starts_with("DOMAIN_MIN") {
                domain_min = vals;
            } else {
                domain_max = vals;
            }
            continue;
        }
        data.push(parse_triple(line.split_whitespace(), line_no)?);
    }

    let size = size.ok_or("缺少 LUT_3D_SIZE 声明")?;
    if domain_min != [0.0, 0.0, 0.0] || domain_max != [1.0, 1.0, 1.0] {
        return Err("不支持非默认 DOMAIN（须 0..1）".into());
    }
    let expect = (size * size * size) as usize;
    if data.len() != expect {
        return Err(format!(
            "数据行数 {} ≠ size³={expect}（size={size}）",
            data.len()
        ));
    }
    let mut rgba = Vec::with_capacity(expect * 4);
    for [r, g, b] in data {
        for v in [r, g, b] {
            if !v.is_finite() {
                return Err("数据含非有限值（NaN/Inf）".into());
            }
            rgba.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        rgba.push(255);
    }
    Ok(Lut3D { size, rgba })
}

fn parse_triple<'a>(
    mut it: impl Iterator<Item = &'a str>,
    line_no: usize,
) -> Result<[f32; 3], String> {
    let mut out = [0.0f32; 3];
    for slot in &mut out {
        let tok = it
            .next()
            .ok_or_else(|| format!("第 {} 行数据不足三列", line_no + 1))?;
        *slot = tok
            .parse()
            .map_err(|_| format!("第 {} 行非法浮点: {tok}", line_no + 1))?;
    }
    if it.next().is_some() {
        return Err(format!("第 {} 行数据超过三列", line_no + 1));
    }
    Ok(out)
}

/// Procedural LUT generator used by the built-in filter presets.
pub fn generate_lut(
    size: u32,
    f: impl Fn(f32, f32, f32) -> [f32; 3],
) -> Lut3D {
    let n = size.clamp(2, 64);
    let mut rgba = Vec::with_capacity((n * n * n * 4) as usize);
    let inv = 1.0 / (n - 1) as f32;
    for bi in 0..n {
        for gi in 0..n {
            for ri in 0..n {
                let (r, g, b) = (ri as f32 * inv, gi as f32 * inv, bi as f32 * inv);
                let [ro, go, bo] = f(r, g, b);
                rgba.push((ro.clamp(0.0, 1.0) * 255.0).round() as u8);
                rgba.push((go.clamp(0.0, 1.0) * 255.0).round() as u8);
                rgba.push((bo.clamp(0.0, 1.0) * 255.0).round() as u8);
                rgba.push(255);
            }
        }
    }
    Lut3D { size: n, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY_2: &str = "\
# comment
TITLE \"identity\"
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 1.0 1.0
";

    #[test]
    fn parse_identity_2() {
        let lut = parse_cube(IDENTITY_2).expect("identity");
        assert_eq!(lut.size, 2);
        assert_eq!(lut.rgba.len(), 8 * 4);
        assert_eq!(&lut.rgba[..4], &[0, 0, 0, 255]);
        assert_eq!(&lut.rgba[4..8], &[255, 0, 0, 255]);
        assert_eq!(&lut.rgba[28..32], &[255, 255, 255, 255]);
    }

    #[test]
    fn rejects_bad_shapes_and_domains() {
        assert!(parse_cube("LUT_3D_SIZE 2\n0 0 0\n").is_err());
        assert!(parse_cube("0 0 0\n").is_err());
        assert!(parse_cube("LUT_1D_SIZE 4\n0 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 1\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 65\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\nDOMAIN_MIN 0.1 0 0\n").is_err());
    }

    #[test]
    fn clamps_out_of_range_and_rejects_non_finite() {
        let text = format!("LUT_3D_SIZE 2\n{}", "1.5 -0.2 0.5\n".repeat(8));
        let lut = parse_cube(&text).expect("clamped");
        assert_eq!(&lut.rgba[..4], &[255, 0, 128, 255]);
        let nan = format!("LUT_3D_SIZE 2\n{}", "NaN 0 0\n".repeat(8));
        assert!(parse_cube(&nan).is_err());
    }
}
