use super::python_string_repr;

pub const MAX_N: i64 = 10;
pub const MIN_SIZE_EDGE: u32 = 256;
pub const MAX_SIZE_EDGE: u32 = 3_840;
pub const SIZE_ALIGNMENT: u32 = 16;
pub const MIN_IMAGE_PIXELS: u64 = 655_360;
pub const MAX_IMAGE_PIXELS: u64 = 8_294_400;
pub const MAX_IMAGE_ASPECT_RATIO: f64 = 3.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SizeTier {
    Unknown,
    Small,
    OneK,
    TwoK,
    FourK,
}

pub fn parse_size(size: &str) -> Option<(u32, u32)> {
    let normalized = size.trim().to_ascii_lowercase();
    let (width, height) = normalized.split_once('x')?;
    if width.is_empty()
        || height.is_empty()
        || width.contains('x')
        || height.contains('x')
        || !width.bytes().all(|byte| byte.is_ascii_digit())
        || !height.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some((width.parse().ok()?, height.parse().ok()?))
}

pub fn size_tier(size: &str) -> SizeTier {
    let Some((width, height)) = parse_size(size) else {
        return SizeTier::Unknown;
    };
    match width.max(height) {
        0..=1_023 => SizeTier::Small,
        1_024..=1_599 => SizeTier::OneK,
        1_600..=2_999 => SizeTier::TwoK,
        _ => SizeTier::FourK,
    }
}

/// Returns the normalized `WxH` text, or the first public limit `raw` breaks.
pub fn validate_size(raw: &str) -> Result<String, String> {
    let Some((width, height)) = parse_size(raw) else {
        return Err(format!(
            "size 格式错误：必须是 'WxH'（如 '1024x1024'），收到 {}",
            python_string_repr(raw)
        ));
    };
    if width == 0 || height == 0 {
        return Err(format!("size W/H 必须为正数，收到 {raw}"));
    }
    if width < MIN_SIZE_EDGE || height < MIN_SIZE_EDGE {
        return Err(format!("size 边长太小（最小 {MIN_SIZE_EDGE}），收到 {raw}"));
    }
    if width > MAX_SIZE_EDGE || height > MAX_SIZE_EDGE {
        return Err(format!("size 边长太大（最大 {MAX_SIZE_EDGE}），收到 {raw}"));
    }
    if width % SIZE_ALIGNMENT != 0 || height % SIZE_ALIGNMENT != 0 {
        return Err(format!(
            "size W/H 必须是 {SIZE_ALIGNMENT} 的倍数，收到 {raw}"
        ));
    }
    let ratio = f64::from(width.max(height)) / f64::from(width.min(height));
    if ratio > MAX_IMAGE_ASPECT_RATIO {
        return Err(format!(
            "size 长宽比不能超过 {}:1，收到 {raw}",
            MAX_IMAGE_ASPECT_RATIO as u32
        ));
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels < MIN_IMAGE_PIXELS {
        return Err(format!(
            "size 总像素太少（最小 {}），收到 {raw}",
            format_with_commas(MIN_IMAGE_PIXELS)
        ));
    }
    if pixels > MAX_IMAGE_PIXELS {
        return Err(format!(
            "size 总像素太多（最大 {}），收到 {raw}",
            format_with_commas(MAX_IMAGE_PIXELS)
        ));
    }
    Ok(format!("{width}x{height}"))
}

pub fn validate_n(value: i64) -> Result<(), String> {
    if value < 1 {
        return Err(format!("n 必须 ≥ 1，收到 {value}"));
    }
    if value > MAX_N {
        return Err(format!(
            "n 必须 ≤ {MAX_N}，收到 {value}（防止意外 burn quota）"
        ));
    }
    Ok(())
}

pub fn round_to_alignment(value: u32) -> u32 {
    let quotient = value / SIZE_ALIGNMENT;
    let remainder = value % SIZE_ALIGNMENT;
    let rounded_quotient = if remainder < SIZE_ALIGNMENT / 2 {
        quotient
    } else if remainder > SIZE_ALIGNMENT / 2 || quotient % 2 == 1 {
        quotient.saturating_add(1)
    } else {
        quotient
    };
    SIZE_ALIGNMENT.max(rounded_quotient.saturating_mul(SIZE_ALIGNMENT))
}

fn format_with_commas(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, byte) in digits.bytes().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(char::from(byte));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_contract_accepts_and_normalizes_documented_values() {
        assert_eq!(parse_size("  2048X1152  "), Some((2048, 1152)));
        assert_eq!(validate_size("  1024X1024 "), Ok("1024x1024".into()));
        assert_eq!(size_tier("1599x1000"), SizeTier::OneK);
        assert_eq!(size_tier("1600x1000"), SizeTier::TwoK);
        assert_eq!(size_tier("3000x1000"), SizeTier::FourK);
    }

    #[test]
    fn size_contract_rejects_each_public_limit_with_chinese_reason() {
        for (size, marker) in [
            ("128x128", "太小"),
            ("4096x2160", "太大"),
            ("1920x1080", "16"),
            ("3840x1024", "长宽比"),
            ("3840x3840", "总像素太多"),
            ("512x512", "总像素太少"),
        ] {
            let result = validate_size(size);
            assert!(
                result.as_ref().is_err_and(|text| text.contains(marker)),
                "{size}: {result:?}"
            );
        }
    }

    #[test]
    fn n_and_alignment_match_the_reference_literals() {
        assert_eq!(validate_n(0), Err("n 必须 ≥ 1，收到 0".into()));
        assert_eq!(
            validate_n(11),
            Err("n 必须 ≤ 10，收到 11（防止意外 burn quota）".into())
        );
        assert_eq!(validate_n(5), Ok(()));
        assert_eq!(round_to_alignment(1080), 1088);
        assert_eq!(round_to_alignment(1000), 992);
    }
}
