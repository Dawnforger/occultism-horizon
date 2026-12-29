// Occultism's textures that are one of Minecraft's in other colours. The package may not carry
// Minecraft's pictures, also not recoloured, so it has only the colours (recolour_data.rs, written by
// tools/recolour.py) and, at the texture's place, the pixels that are Occultism's own: the sprite is made
// when the atlases load, from the texture the player's game has.
//
// Knows nothing of the game (tests/logic tests it); lib.rs answers the atlases' entries with it.

/// One texture of Occultism's.
pub struct Recolour {
    /// Its sprite, without the namespace: `block/cut_silver`.
    pub name: &'static str,
    /// Minecraft's texture: `block/cut_copper`.
    pub base: &'static str,
    /// Minecraft's colour, and Occultism's with its alpha.
    pub swap: &'static [(u32, u32)],
    /// Whether its file, textures/<name>.png, has pixels to draw over it.
    pub own: bool,
}

/// RGBA pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The largest side a texture is read at: a resource pack's is up to this.
const MAX_SIDE: u32 = 4096;

/// The sprite: `base` with its colours swapped, `own` over it. A resource pack's `base` may have colours
/// Minecraft's hasn't: each takes the swap of the nearest one. An animated `base` gives its first frame, for
/// a made sprite can't move.
pub fn make(base: &Picture, swap: &[(u32, u32)], own: Option<&Picture>) -> Picture {
    let (width, height) = (base.width, if base.height > base.width { base.width } else { base.height });
    let mut rgba = base.rgba[..(width * height * 4) as usize].to_vec();
    if !swap.is_empty() {
        for p in rgba.chunks_exact_mut(4).filter(|p| p[3] != 0) {
            let far = |c: u32| {
                let d = |shift: u32, v: u8| (((c >> shift) & 0xFF) as i32 - v as i32).pow(2);
                d(16, p[0]) + d(8, p[1]) + d(0, p[2])
            };
            if let Some((_, to)) = swap.iter().min_by_key(|(from, _)| far(*from)) {
                p.copy_from_slice(&to.to_be_bytes());
            }
        }
    }
    if let Some(own) = own.filter(|o| o.width > 0 && o.height > 0) {
        for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % width * own.width / width, i as u32 / width * own.height / height);
            let at = ((y * own.width + x) * 4) as usize;
            match own.rgba[at + 3] {
                0 => {}
                // A pixel Minecraft's has and Occultism's hasn't.
                1 => p.fill(0),
                _ => p.copy_from_slice(&own.rgba[at..at + 4]),
            }
        }
    }
    Picture { width, height, rgba }
}

/// Reads a PNG as Minecraft's and resource packs' textures are: any colour type, not interlaced.
pub fn read_png(file: &[u8]) -> Option<Picture> {
    let mut rest = file.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let (mut head, mut palette, mut clear, mut packed): (&[u8], &[u8], &[u8], Vec<u8>) = (&[], &[], &[], Vec::new());
    while rest.len() >= 12 {
        let length = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let body = rest.get(8..8usize.checked_add(length)?)?;
        match &rest[4..8] {
            b"IHDR" => head = body,
            b"PLTE" => palette = body,
            b"tRNS" => clear = body,
            b"IDAT" => packed.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        rest = rest.get(length + 12..)?;
    }
    if head.len() != 13 || head[12] != 0 {
        return None;
    }
    let side = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (width, height, depth, kind) = (side(0), side(4), head[8] as usize, head[9]);
    let samples = match kind { 0 | 3 => 1, 2 => 3, 4 => 2, 6 => 4, _ => return None };
    let depths: &[usize] = match kind { 0 => &[1, 2, 4, 8, 16], 3 => &[1, 2, 4, 8], _ => &[8, 16] };
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) || !depths.contains(&depth) {
        return None;
    }
    let row = (width as usize * samples * depth).div_ceil(8);
    let data = inflate(packed.get(2..)?, (row + 1) * height as usize)?;
    let step = (samples * depth / 8).max(1);
    let mut above = vec![0u8; row];
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for line in data.chunks_exact(row + 1) {
        let mut now = line[1..].to_vec();
        for i in 0..row {
            let left = if i >= step { now[i - step] } else { 0 };
            let corner = if i >= step { above[i - step] } else { 0 };
            let add = match line[0] {
                0 => 0,
                1 => left,
                2 => above[i],
                3 => ((left as u16 + above[i] as u16) / 2) as u8,
                4 => {
                    let p = left as i32 + above[i] as i32 - corner as i32;
                    let (a, b, c) = ((p - left as i32).abs(), (p - above[i] as i32).abs(), (p - corner as i32).abs());
                    if a <= b && a <= c { left } else if b <= c { above[i] } else { corner }
                }
                _ => return None,
            };
            now[i] = now[i].wrapping_add(add);
        }
        // A sample as it is stored; of 16 bits, the upper 8.
        let raw = |n: usize| match depth {
            8 => now[n],
            16 => now[n * 2],
            _ => (now[n * depth / 8] >> (8 - depth - n * depth % 8)) & ((1 << depth) - 1),
        };
        // `tRNS` of a picture without a palette: the one clear colour, two bytes a sample.
        let is_clear = |x: usize| clear.len() >= samples * 2 && (0..samples).all(|s| {
            let n = x * samples + s;
            let value = if depth == 16 { [now[n * 2], now[n * 2 + 1]] } else { [0, raw(n)] };
            clear[s * 2..s * 2 + 2] == value
        });
        for x in 0..width as usize {
            let s = |n: usize| raw(x * samples + n);
            rgba.extend_from_slice(&match kind {
                0 => {
                    let grey = if depth < 8 { (s(0) as u32 * 255 / ((1 << depth) - 1)) as u8 } else { s(0) };
                    [grey, grey, grey, if is_clear(x) { 0 } else { 255 }]
                }
                2 => [s(0), s(1), s(2), if is_clear(x) { 0 } else { 255 }],
                3 => {
                    let i = s(0) as usize;
                    let c = palette.get(i * 3..i * 3 + 3)?;
                    [c[0], c[1], c[2], clear.get(i).copied().unwrap_or(255)]
                }
                4 => [s(0), s(0), s(0), s(1)],
                _ => [s(0), s(1), s(2), s(3)],
            });
        }
        above = now;
    }
    Some(Picture { width, height, rgba })
}

/// Undoes DEFLATE (RFC 1951) into exactly `size` bytes.
fn inflate(data: &[u8], size: usize) -> Option<Vec<u8>> {
    struct Bits<'a> { data: &'a [u8], at: usize }
    impl Bits<'_> {
        fn take(&mut self, count: usize) -> Option<usize> {
            let mut value = 0;
            for n in 0..count {
                value |= (*self.data.get(self.at / 8)? as usize >> (self.at % 8) & 1) << n;
                self.at += 1;
            }
            Some(value)
        }
    }
    /// How many codes have each length, and the symbols in the order of their codes.
    struct Codes { counts: [usize; 16], symbols: Vec<usize> }
    impl Codes {
        fn new(lengths: &[usize]) -> Self {
            let mut counts = [0; 16];
            lengths.iter().for_each(|&l| counts[l] += 1);
            counts[0] = 0;
            let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] > 0).collect();
            symbols.sort_by_key(|&s| (lengths[s], s));
            Self { counts, symbols }
        }
        fn read(&self, bits: &mut Bits<'_>) -> Option<usize> {
            let (mut code, mut first, mut index) = (0, 0, 0);
            for length in 1..16 {
                code |= bits.take(1)?;
                let count = self.counts[length];
                if code < first + count {
                    return self.symbols.get(index + code - first).copied();
                }
                index += count;
                first = (first + count) << 1;
                code <<= 1;
            }
            None
        }
    }
    const LENGTH: [usize; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LENGTH_BITS: [usize; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const BACK: [usize; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut bits = Bits { data, at: 0 };
    let mut out = Vec::with_capacity(size);
    loop {
        let last = bits.take(1)? == 1;
        let (symbols, backs) = match bits.take(2)? {
            0 => {
                let from = bits.at.div_ceil(8);
                let length = u16::from_le_bytes(data.get(from..from + 2)?.try_into().ok()?) as usize;
                out.extend_from_slice(data.get(from + 4..from + 4 + length)?);
                bits.at = (from + 4 + length) * 8;
                if out.len() > size {
                    return None;
                }
                if last { break } else { continue }
            }
            1 => {
                let lengths: Vec<usize> = (0..288).map(|s| match s { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect();
                (Codes::new(&lengths), Codes::new(&[5; 30]))
            }
            2 => {
                let (literals, distances, coded) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                let mut lengths = [0; 19];
                for &at in &ORDER[..coded] {
                    lengths[at] = bits.take(3)?;
                }
                let codes = Codes::new(&lengths);
                let mut lengths = Vec::new();
                while lengths.len() < literals + distances {
                    let (value, times) = match codes.read(&mut bits)? {
                        16 => (*lengths.last()?, 3 + bits.take(2)?),
                        17 => (0, 3 + bits.take(3)?),
                        18 => (0, 11 + bits.take(7)?),
                        length => (length, 1),
                    };
                    lengths.resize(lengths.len() + times, value);
                }
                if lengths.len() > literals + distances {
                    return None;
                }
                (Codes::new(&lengths[..literals]), Codes::new(&lengths[literals..]))
            }
            _ => return None,
        };
        loop {
            match symbols.read(&mut bits)? {
                byte @ 0..=255 => out.push(byte as u8),
                256 => break,
                symbol => {
                    let n = symbol - 257;
                    let length = LENGTH.get(n)? + bits.take(LENGTH_BITS[n])?;
                    let n = backs.read(&mut bits)?;
                    let back = BACK.get(n)? + bits.take((n / 2).saturating_sub(1))?;
                    let from = out.len().checked_sub(back)?;
                    (0..length).for_each(|i| out.push(out[from + i]));
                }
            }
            if out.len() > size {
                return None;
            }
        }
        if last {
            break;
        }
    }
    (out.len() == size).then_some(out)
}
