//! Image logos for terminals that speak the kitty graphics or sixel protocol.
//!
//! The module decodes PNG (8-bit, non-interlaced) and binary PPM (P6) images,
//! scales them to a cell box, and renders either a kitty graphics escape
//! sequence or a sixel bitmap. Kitty terminals receive the original PNG bytes
//! (or raw RGB for PPM); sixel terminals receive a quantised bitmap.

/// A decoded image in RGBA order, four bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Graphics protocol used for an image logo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Kitty,
    Sixel,
    Ascii,
}

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Resolves the protocol from an explicit setting and the environment.
pub fn resolve_protocol(explicit: &str, is_tty: bool) -> Protocol {
    detect_protocol(
        explicit,
        is_tty,
        std::env::var_os("KITTY_WINDOW_ID").is_some(),
        &std::env::var("TERM").unwrap_or_default(),
        &std::env::var("TERM_PROGRAM").unwrap_or_default(),
    )
}

/// Pure protocol detection, split out so it can be tested without touching
/// the process environment.
pub fn detect_protocol(
    explicit: &str,
    is_tty: bool,
    kitty_window: bool,
    term: &str,
    term_program: &str,
) -> Protocol {
    match explicit.trim().to_ascii_lowercase().as_str() {
        "kitty" => return Protocol::Kitty,
        "sixel" => return Protocol::Sixel,
        "ascii" | "none" | "off" => return Protocol::Ascii,
        _ => {}
    }

    if !is_tty {
        return Protocol::Ascii;
    }

    let term = term.to_ascii_lowercase();
    let program = term_program.to_ascii_lowercase();

    if kitty_window
        || term.contains("kitty")
        || term.contains("ghostty")
        || program.contains("wezterm")
        || program.contains("ghostty")
        || program.contains("kitty")
    {
        return Protocol::Kitty;
    }

    if term.contains("sixel")
        || term.contains("foot")
        || term.contains("mlterm")
        || term.contains("contour")
        || term.contains("yaft")
        || program.contains("wezterm")
        || program.contains("foot")
        || program.contains("mlterm")
        || program.contains("contour")
        || program.contains("iterm")
    {
        return Protocol::Sixel;
    }

    Protocol::Ascii
}

/// Terminal size in cells, from `COLUMNS`/`LINES`, the tty ioctl, or 80x24.
pub fn terminal_size() -> (usize, usize) {
    if let (Ok(cols), Ok(rows)) = (std::env::var("COLUMNS"), std::env::var("LINES"))
        && let (Ok(cols), Ok(rows)) = (cols.parse::<usize>(), rows.parse::<usize>())
        && cols > 0
        && rows > 0
    {
        return (cols, rows);
    }

    #[cfg(unix)]
    {
        let mut size: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: ioctl writes the window size into the provided struct.
        let result = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) };
        if result == 0 && size.ws_col > 0 && size.ws_row > 0 {
            return (size.ws_col as usize, size.ws_row as usize);
        }
    }

    (80, 24)
}

/// Chooses a cell box for the image that leaves room for the info column.
pub fn cell_size(image: &Image, term_cols: usize, term_rows: usize) -> (usize, usize) {
    let max_cols = (term_cols / 3)
        .clamp(16, 40)
        .min(term_cols.saturating_sub(2));
    let max_rows = term_rows.saturating_sub(2).clamp(8, 24);
    let aspect = image.height as f64 / (2.0 * image.width as f64);

    let mut cols = max_cols.max(1);
    let mut rows = (cols as f64 * aspect).round().max(1.0) as usize;
    if rows > max_rows {
        rows = max_rows;
        cols = (rows as f64 / aspect).round().max(1.0) as usize;
        cols = cols.clamp(1, max_cols.max(1));
    }
    (cols.max(1), rows.max(1))
}

/// Decodes a PNG or binary PPM image.
pub fn decode_image(bytes: &[u8]) -> Result<Image, String> {
    if bytes.starts_with(PNG_SIGNATURE) {
        decode_png(bytes)
    } else if bytes.starts_with(b"P6") {
        decode_ppm(bytes)
    } else {
        Err("unsupported image format (expected PNG or PPM P6)".to_string())
    }
}

/// Encodes a kitty graphics command that transmits and displays the image
/// without moving the cursor (`C=1`).
pub fn encode_kitty(
    bytes: &[u8],
    image: &Image,
    cols: usize,
    rows: usize,
) -> Result<String, String> {
    let (format, payload): (u32, Vec<u8>) = if bytes.starts_with(PNG_SIGNATURE) {
        (100, bytes.to_vec())
    } else {
        let mut rgb = Vec::with_capacity(image.width * image.height * 3);
        for pixel in image.rgba.as_chunks::<4>().0 {
            rgb.extend_from_slice(&pixel[..3]);
        }
        (24, rgb)
    };

    let encoded = base64_encode(&payload);
    let chunks: Vec<&str> = encoded
        .as_bytes()
        .chunks(4096)
        .map(|chunk| std::str::from_utf8(chunk).expect("base64 is ASCII"))
        .collect();
    if chunks.is_empty() {
        return Err("image has no pixel data".to_string());
    }

    let mut out = String::new();
    for (index, chunk) in chunks.iter().enumerate() {
        let last = index + 1 == chunks.len();
        if index == 0 {
            let mut keys = format!("a=T,f={format},t=d,q=2,C=1,c={cols},r={rows}");
            if format == 24 {
                keys.push_str(&format!(",s={},v={}", image.width, image.height));
            }
            if !last {
                keys.push_str(",m=1");
            }
            out.push_str(&format!("\x1b_G{keys};{chunk}\x1b\\"));
        } else {
            let more = if last { 0 } else { 1 };
            out.push_str(&format!("\x1b_Gm={more};{chunk}\x1b\\"));
        }
    }
    Ok(out)
}

/// Scales the image to fit a cell box and encodes it as sixel.
pub fn encode_sixel_fit(image: &Image, max_cols: usize, max_rows: usize) -> (String, usize, usize) {
    let scaled = scale_to_fit(image, max_cols * 8, max_rows * 16);
    let cols = scaled.width.div_ceil(8).max(1);
    let rows = scaled.height.div_ceil(16).max(1);
    (encode_sixel(&scaled), cols, rows)
}

/// Encodes an RGBA image as a sixel bitmap using a 6x6x6 colour cube plus a
/// 24-step grey ramp.
pub fn encode_sixel(image: &Image) -> String {
    let width = image.width;
    let height = image.height;
    let mut out = String::new();
    out.push_str("\x1bPq");
    out.push_str(&format!("\"1;1;{width};{height}"));

    let mut indices: Vec<Option<u8>> = Vec::with_capacity(width * height);
    let mut used = [false; 240];
    for pixel in image.rgba.as_chunks::<4>().0 {
        if pixel[3] < 128 {
            indices.push(None);
            continue;
        }
        let index = quantize(pixel[0], pixel[1], pixel[2]);
        used[index as usize] = true;
        indices.push(Some(index));
    }

    for (index, is_used) in used.iter().enumerate() {
        if *is_used {
            let (r, g, b) = palette_color(index as u8);
            out.push_str(&format!(
                "#{index};2;{};{};{}",
                r as u32 * 100 / 255,
                g as u32 * 100 / 255,
                b as u32 * 100 / 255
            ));
        }
    }

    let bands = height.div_ceil(6);
    for band in 0..bands {
        let mut colors: Vec<u8> = Vec::new();
        for x in 0..width {
            for row in 0..6 {
                let y = band * 6 + row;
                if y < height
                    && let Some(index) = indices[y * width + x]
                    && !colors.contains(&index)
                {
                    colors.push(index);
                }
            }
        }

        for (position, color) in colors.iter().enumerate() {
            out.push_str(&format!("#{color}"));
            let mut run_char = 0u8;
            let mut run_len = 0usize;
            for x in 0..width {
                let mut mask = 0u8;
                for row in 0..6 {
                    let y = band * 6 + row;
                    if y < height && indices[y * width + x] == Some(*color) {
                        mask |= 1 << row;
                    }
                }
                let ch = 63 + mask;
                if ch == run_char {
                    run_len += 1;
                } else {
                    flush_run(&mut out, run_char, run_len);
                    run_char = ch;
                    run_len = 1;
                }
            }
            flush_run(&mut out, run_char, run_len);
            if position + 1 < colors.len() {
                out.push('$');
            }
        }
        if band + 1 < bands {
            out.push('-');
        }
    }

    out.push_str("\x1b\\");
    out
}

fn flush_run(out: &mut String, ch: u8, len: usize) {
    if len == 0 {
        return;
    }
    if len > 3 {
        out.push_str(&format!("!{len}{}", ch as char));
    } else {
        for _ in 0..len {
            out.push(ch as char);
        }
    }
}

fn quantize(r: u8, g: u8, b: u8) -> u8 {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 16 {
        let luma = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
        let step = ((luma * 23 + 127) / 255) as u8;
        return 216 + step.min(23);
    }
    let level = |value: u8| -> u8 { ((value as u32 + 25) / 51).min(5) as u8 };
    level(r) * 36 + level(g) * 6 + level(b)
}

fn palette_color(index: u8) -> (u8, u8, u8) {
    if index < 216 {
        let r = (index / 36) % 6 * 51;
        let g = (index / 6) % 6 * 51;
        let b = index % 6 * 51;
        (r, g, b)
    } else {
        let step = index - 216;
        let value = (step as u32 * 255 / 23) as u8;
        (value, value, value)
    }
}

fn scale_to_fit(image: &Image, max_width: usize, max_height: usize) -> Image {
    if image.width <= max_width && image.height <= max_height {
        return image.clone();
    }
    let scale = (max_width as f64 / image.width as f64)
        .min(max_height as f64 / image.height as f64)
        .min(1.0);
    let width = ((image.width as f64 * scale).round() as usize).max(1);
    let height = ((image.height as f64 * scale).round() as usize).max(1);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let source_y = (y * image.height / height).min(image.height - 1);
        for x in 0..width {
            let source_x = (x * image.width / width).min(image.width - 1);
            let offset = (source_y * image.width + source_x) * 4;
            rgba.extend_from_slice(&image.rgba[offset..offset + 4]);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    if bytes.len() < 8 || !bytes.starts_with(PNG_SIGNATURE) {
        return Err("not a PNG".to_string());
    }

    let mut pos = 8;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut transparency: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_header = false;

    while pos + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        pos += 8;
        if pos + length + 4 > bytes.len() {
            return Err("truncated PNG chunk".to_string());
        }
        let data = &bytes[pos..pos + length];
        pos += length + 4;

        match kind {
            b"IHDR" => {
                if length < 13 {
                    return Err("invalid PNG IHDR".to_string());
                }
                width = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
                height = u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize;
                bit_depth = data[8];
                color_type = data[9];
                if data[10] != 0 || data[11] != 0 {
                    return Err("unsupported PNG compression or filter method".to_string());
                }
                interlace = data[12];
                seen_header = true;
            }
            b"PLTE" => {
                for chunk in data.as_chunks::<3>().0 {
                    palette.push([chunk[0], chunk[1], chunk[2]]);
                }
            }
            b"tRNS" => transparency = data.to_vec(),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }

    if !seen_header || width == 0 || height == 0 {
        return Err("PNG is missing a valid IHDR".to_string());
    }
    if bit_depth != 8 {
        return Err(format!(
            "unsupported PNG bit depth {bit_depth} (only 8-bit PNG is supported)"
        ));
    }
    if interlace != 0 {
        return Err("interlaced PNG is not supported".to_string());
    }

    let channels = match color_type {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        other => return Err(format!("unsupported PNG color type {other}")),
    };

    let raw = inflate_zlib(&idat)?;
    let stride = width * channels;
    let expected = height * (stride + 1);
    if raw.len() < expected {
        return Err("PNG pixel data is truncated".to_string());
    }

    let mut pixels = vec![0u8; height * stride];
    let mut previous = vec![0u8; stride];
    for y in 0..height {
        let row_start = y * (stride + 1);
        let filter = raw[row_start];
        let source = &raw[row_start + 1..row_start + 1 + stride];
        let mut row = vec![0u8; stride];
        for x in 0..stride {
            let left = if x >= channels { row[x - channels] } else { 0 };
            let up = previous[x];
            let up_left = if x >= channels {
                previous[x - channels]
            } else {
                0
            };
            let value = match filter {
                0 => source[x],
                1 => source[x].wrapping_add(left),
                2 => source[x].wrapping_add(up),
                3 => source[x].wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => source[x].wrapping_add(paeth(left, up, up_left)),
                other => return Err(format!("unsupported PNG filter {other}")),
            };
            row[x] = value;
        }
        pixels[y * stride..(y + 1) * stride].copy_from_slice(&row);
        previous = row;
    }

    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let offset = y * stride + x * channels;
            let (r, g, b, a) = match color_type {
                0 => {
                    let gray = pixels[offset];
                    (gray, gray, gray, 255)
                }
                2 => (pixels[offset], pixels[offset + 1], pixels[offset + 2], 255),
                3 => {
                    let index = pixels[offset] as usize;
                    let [r, g, b] = *palette
                        .get(index)
                        .ok_or_else(|| "PNG palette index out of range".to_string())?;
                    let alpha = transparency.get(index).copied().unwrap_or(255);
                    (r, g, b, alpha)
                }
                4 => {
                    let gray = pixels[offset];
                    (gray, gray, gray, pixels[offset + 1])
                }
                6 => (
                    pixels[offset],
                    pixels[offset + 1],
                    pixels[offset + 2],
                    pixels[offset + 3],
                ),
                _ => unreachable!(),
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }

    Ok(Image {
        width,
        height,
        rgba,
    })
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let pa = (p - a as i16).abs();
    let pb = (p - b as i16).abs();
    let pc = (p - c as i16).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn decode_ppm(bytes: &[u8]) -> Result<Image, String> {
    let mut pos = 0;
    let mut tokens: Vec<&str> = Vec::new();
    while tokens.len() < 4 {
        while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b'#') {
            if bytes[pos] == b'#' {
                while pos < bytes.len() && bytes[pos] != b'\n' {
                    pos += 1;
                }
            } else {
                pos += 1;
            }
        }
        let start = pos;
        while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'#' {
            pos += 1;
        }
        if start == pos {
            return Err("invalid PPM header".to_string());
        }
        let token = std::str::from_utf8(&bytes[start..pos])
            .map_err(|_| "invalid PPM header".to_string())?;
        tokens.push(token);
    }

    if tokens[0] != "P6" {
        return Err("unsupported PPM format (expected P6)".to_string());
    }
    let width: usize = tokens[1]
        .parse()
        .map_err(|_| "invalid PPM width".to_string())?;
    let height: usize = tokens[2]
        .parse()
        .map_err(|_| "invalid PPM height".to_string())?;
    let maxval: u32 = tokens[3]
        .parse()
        .map_err(|_| "invalid PPM maxval".to_string())?;
    if width == 0 || height == 0 || maxval == 0 || maxval > 255 {
        return Err("unsupported PPM dimensions or maxval".to_string());
    }
    if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return Err("invalid PPM header terminator".to_string());
    }
    pos += 1;

    let needed = width * height * 3;
    if bytes.len() < pos + needed {
        return Err("PPM pixel data is truncated".to_string());
    }
    let scale = |value: u8| -> u8 {
        if maxval == 255 {
            value
        } else {
            ((value as u32 * 255 + maxval / 2) / maxval) as u8
        }
    };
    let mut rgba = Vec::with_capacity(width * height * 4);
    for chunk in bytes[pos..pos + needed].as_chunks::<3>().0 {
        rgba.extend_from_slice(&[scale(chunk[0]), scale(chunk[1]), scale(chunk[2]), 255]);
    }

    Ok(Image {
        width,
        height,
        rgba,
    })
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn read_bits(&mut self, count: u32) -> Result<u32, String> {
        while self.bit_count < count {
            let byte = *self
                .data
                .get(self.pos)
                .ok_or_else(|| "unexpected end of deflate stream".to_string())?;
            self.pos += 1;
            self.bit_buf |= (byte as u32) << self.bit_count;
            self.bit_count += 8;
        }
        let value = if count == 0 {
            0
        } else {
            self.bit_buf & ((1u32 << count) - 1)
        };
        self.bit_buf >>= count;
        self.bit_count -= count;
        Ok(value)
    }

    fn read_bit(&mut self) -> Result<u32, String> {
        self.read_bits(1)
    }

    fn align_byte(&mut self) {
        self.bit_buf = 0;
        self.bit_count = 0;
    }

    fn read_u16_le(&mut self) -> Result<u16, String> {
        let low = self.read_bits(8)? as u16;
        let high = self.read_bits(8)? as u16;
        Ok(low | (high << 8))
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            if length as usize >= 16 {
                return Err("invalid Huffman code length".to_string());
            }
            counts[length as usize] += 1;
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for length in 1..16 {
            offsets[length] = total;
            total += counts[length] as usize;
        }
        let mut symbols = vec![0u16; total];
        let mut next = offsets;
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                symbols[next[length as usize]] = symbol as u16;
                next[length as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for length in 1..=15 {
            code |= reader.read_bit()? as i32;
            let count = self.counts[length] as i32;
            if code - count < first {
                let symbol_index = index + (code - first) as usize;
                return self
                    .symbols
                    .get(symbol_index)
                    .copied()
                    .ok_or_else(|| "invalid Huffman symbol".to_string());
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid Huffman code".to_string())
    }
}

fn fixed_tables() -> (Huffman, Huffman) {
    let mut literal_lengths = [0u8; 288];
    for length in literal_lengths.iter_mut().take(144) {
        *length = 8;
    }
    for length in literal_lengths.iter_mut().take(256).skip(144) {
        *length = 9;
    }
    for length in literal_lengths.iter_mut().take(280).skip(256) {
        *length = 7;
    }
    for length in literal_lengths.iter_mut().skip(280) {
        *length = 8;
    }
    let distance_lengths = [5u8; 32];
    (
        Huffman::new(&literal_lengths).expect("fixed literal table"),
        Huffman::new(&distance_lengths).expect("fixed distance table"),
    )
}

fn dynamic_tables(reader: &mut BitReader) -> Result<(Huffman, Huffman), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;

    let mut code_lengths = [0u8; 19];
    for &index in ORDER.iter().take(hclen) {
        code_lengths[index] = reader.read_bits(3)? as u8;
    }
    let code_table = Huffman::new(&code_lengths)?;

    let mut lengths = vec![0u8; hlit + hdist];
    let mut index = 0;
    while index < lengths.len() {
        let symbol = code_table.decode(reader)?;
        match symbol {
            0..=15 => {
                lengths[index] = symbol as u8;
                index += 1;
            }
            16 => {
                if index == 0 {
                    return Err("invalid repeat code at start of lengths".to_string());
                }
                let previous = lengths[index - 1];
                let repeat = reader.read_bits(2)? as usize + 3;
                for _ in 0..repeat {
                    if index >= lengths.len() {
                        return Err("Huffman length repeat overflows table".to_string());
                    }
                    lengths[index] = previous;
                    index += 1;
                }
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                for _ in 0..repeat {
                    if index >= lengths.len() {
                        return Err("Huffman zero repeat overflows table".to_string());
                    }
                    lengths[index] = 0;
                    index += 1;
                }
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                for _ in 0..repeat {
                    if index >= lengths.len() {
                        return Err("Huffman long zero repeat overflows table".to_string());
                    }
                    lengths[index] = 0;
                    index += 1;
                }
            }
            _ => return Err("invalid code-length symbol".to_string()),
        }
    }

    let literal = Huffman::new(&lengths[..hlit])?;
    let distance = Huffman::new(&lengths[hlit..])?;
    Ok((literal, distance))
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn inflate_block(
    reader: &mut BitReader,
    literal: &Huffman,
    distance: &Huffman,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    loop {
        let symbol = literal.decode(reader)?;
        if symbol < 256 {
            out.push(symbol as u8);
        } else if symbol == 256 {
            return Ok(());
        } else {
            let index = (symbol - 257) as usize;
            if index >= LENGTH_BASE.len() {
                return Err("invalid deflate length symbol".to_string());
            }
            let length = LENGTH_BASE[index] as usize
                + reader.read_bits(LENGTH_EXTRA[index] as u32)? as usize;
            let distance_symbol = distance.decode(reader)? as usize;
            if distance_symbol >= DISTANCE_BASE.len() {
                return Err("invalid deflate distance symbol".to_string());
            }
            let back = DISTANCE_BASE[distance_symbol] as usize
                + reader.read_bits(DISTANCE_EXTRA[distance_symbol] as u32)? as usize;
            if back == 0 || back > out.len() {
                return Err("invalid deflate back-reference".to_string());
            }
            for _ in 0..length {
                let byte = out[out.len() - back];
                out.push(byte);
            }
        }
    }
}

fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 2 {
        return Err("zlib stream is too short".to_string());
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0f != 8 {
        return Err("unsupported zlib compression method".to_string());
    }
    if !(((cmf as u16) << 8 | flg as u16).is_multiple_of(31)) {
        return Err("invalid zlib header".to_string());
    }
    let mut start = 2;
    if flg & 0x20 != 0 {
        start += 4;
    }
    if start > data.len() {
        return Err("truncated zlib header".to_string());
    }

    let mut reader = BitReader::new(&data[start..]);
    let mut out = Vec::new();
    loop {
        let final_block = reader.read_bits(1)? == 1;
        let block_type = reader.read_bits(2)?;
        match block_type {
            0 => {
                reader.align_byte();
                let length = reader.read_u16_le()? as usize;
                let complement = reader.read_u16_le()? as usize;
                if length != (!complement & 0xffff) {
                    return Err("invalid stored deflate block length".to_string());
                }
                for _ in 0..length {
                    out.push(reader.read_bits(8)? as u8);
                }
            }
            1 => {
                let (literal, distance) = fixed_tables();
                inflate_block(&mut reader, &literal, &distance, &mut out)?;
            }
            2 => {
                let (literal, distance) = dynamic_tables(&mut reader)?;
                inflate_block(&mut reader, &literal, &distance, &mut out)?;
            }
            _ => return Err("invalid deflate block type".to_string()),
        }
        if final_block {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY_PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6,
        0, 0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 12, 25, 24, 254, 131, 1, 0, 73, 200, 9, 247, 20, 99, 50, 157, 0, 0, 0, 0, 73, 69, 78,
        68, 174, 66, 96, 130,
    ];

    fn tiny_ppm() -> Vec<u8> {
        let mut ppm = b"P6\n2 2\n255\n".to_vec();
        ppm.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        ppm
    }

    #[test]
    fn decodes_png_and_ppm_pixels() {
        let png = decode_image(TINY_PNG).expect("decode PNG");
        assert_eq!((png.width, png.height), (2, 2));
        assert_eq!(&png.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&png.rgba[4..8], &[0, 255, 0, 255]);
        assert_eq!(&png.rgba[8..12], &[0, 0, 255, 255]);
        assert_eq!(&png.rgba[12..16], &[255, 255, 255, 255]);

        let ppm = decode_image(&tiny_ppm()).expect("decode PPM");
        assert_eq!(ppm, png);
    }

    #[test]
    fn rejects_unknown_image_data() {
        assert!(decode_image(b"not an image").is_err());
        assert!(decode_image(b"P6\n2 2\n255\n\xff").is_err());
    }

    #[test]
    fn base64_matches_rfc_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn kitty_sequence_carries_png_and_control_keys() {
        let image = decode_image(TINY_PNG).unwrap();
        let sequence = encode_kitty(TINY_PNG, &image, 10, 5).unwrap();
        assert!(sequence.starts_with("\x1b_Ga=T,f=100,t=d,q=2,C=1,c=10,r=5;"));
        assert!(sequence.ends_with("\x1b\\"));
        assert!(sequence.contains("iVBORw0KGgo"), "PNG payload is base64");

        let ppm = tiny_ppm();
        let image = decode_image(&ppm).unwrap();
        let sequence = encode_kitty(&ppm, &image, 10, 5).unwrap();
        assert!(sequence.contains("f=24"));
        assert!(sequence.contains("s=2,v=2"));
    }

    #[test]
    fn kitty_chunks_long_payloads() {
        let image = Image {
            width: 100,
            height: 100,
            rgba: vec![255; 100 * 100 * 4],
        };
        let bytes = b"P6\n100 100\n255\n".to_vec();
        let sequence = encode_kitty(&bytes, &image, 10, 5).unwrap();
        assert!(sequence.contains("m=1;"));
        assert!(sequence.matches("\x1b_G").count() > 1);
        assert!(sequence.contains("\x1b_Gm=0;"));
    }

    #[test]
    fn sixel_sequence_has_palette_and_terminator() {
        let image = decode_image(TINY_PNG).unwrap();
        let sequence = encode_sixel(&image);
        assert!(sequence.starts_with("\x1bPq\"1;1;2;2"));
        assert!(sequence.contains("#"));
        assert!(sequence.ends_with("\x1b\\"));
    }

    #[test]
    fn sixel_fit_scales_to_the_cell_box() {
        let image = Image {
            width: 64,
            height: 64,
            rgba: vec![255; 64 * 64 * 4],
        };
        let (sequence, cols, rows) = encode_sixel_fit(&image, 4, 4);
        assert!(cols <= 4 && rows <= 4);
        assert!(sequence.starts_with("\x1bPq"));
    }

    #[test]
    fn detects_protocols_from_environment() {
        assert_eq!(
            detect_protocol("kitty", false, false, "", ""),
            Protocol::Kitty
        );
        assert_eq!(
            detect_protocol("sixel", false, false, "", ""),
            Protocol::Sixel
        );
        assert_eq!(
            detect_protocol("ascii", true, true, "xterm-kitty", ""),
            Protocol::Ascii
        );
        assert_eq!(
            detect_protocol("auto", true, true, "xterm-256color", ""),
            Protocol::Kitty
        );
        assert_eq!(
            detect_protocol("auto", true, false, "xterm-256color", "WezTerm"),
            Protocol::Kitty
        );
        assert_eq!(
            detect_protocol("auto", true, false, "foot", ""),
            Protocol::Sixel
        );
        assert_eq!(
            detect_protocol("auto", true, false, "xterm-256color", "iTerm.app"),
            Protocol::Sixel
        );
        assert_eq!(
            detect_protocol("auto", false, true, "xterm-kitty", ""),
            Protocol::Ascii
        );
        assert_eq!(
            detect_protocol("auto", true, false, "xterm-256color", ""),
            Protocol::Ascii
        );
    }

    #[test]
    fn cell_size_keeps_room_for_the_info_column() {
        let image = Image {
            width: 100,
            height: 100,
            rgba: vec![0; 100 * 100 * 4],
        };
        let (cols, rows) = cell_size(&image, 120, 40);
        assert!(cols <= 40);
        assert!(rows <= 24);
        assert!(cols >= 1 && rows >= 1);
    }
}
