//! Pixel helpers on tiny-skia pixmaps (premultiplied RGBA8) and the straight RGBA pages they become.

use tiny_skia::Pixmap;

/// An atlas page, straight (not premultiplied) RGBA8, row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Page({}x{})", self.width, self.height)
    }
}

impl Page {
    pub fn from_pixmap(pixmap: &Pixmap) -> Self {
        let rgba = pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();
                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect();
        Self { width: pixmap.width(), height: pixmap.height(), rgba }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba.get(at..at + 4).and_then(|slice| slice.try_into().ok()).unwrap_or([0; 4])
    }

    pub fn png(&self) -> Result<Vec<u8>, png::EncodingError> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        Ok(bytes)
    }
}

/// A single-channel float image, for blurs and alpha sampling.
#[derive(Clone)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl Plane {
    pub fn alpha_of(pixmap: &Pixmap) -> Self {
        let values = pixmap.pixels().iter().map(|pixel| f32::from(pixel.alpha()) / 255.0).collect();
        Self { width: pixmap.width() as usize, height: pixmap.height() as usize, values }
    }

    fn at(&self, x: isize, y: isize) -> f32 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return 0.0;
        }
        self.values.get(y as usize * self.width + x as usize).copied().unwrap_or(0.0)
    }

    /// Bilinear sample with pixel centres at `.5`; transparent outside.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let top = self.at(x0, y0) * (1.0 - fx) + self.at(x0 + 1, y0) * fx;
        let bottom = self.at(x0, y0 + 1) * (1.0 - fx) + self.at(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    /// A Gaussian blur of standard deviation `sigma`, as three box blurs; transparent outside.
    pub fn gaussian_blur(&mut self, sigma: f32) {
        if sigma < 0.1 {
            return;
        }
        for size in boxes_for_gauss(sigma) {
            let radius = (size - 1) / 2;
            self.box_blur(radius, true);
            self.box_blur(radius, false);
        }
    }

    fn box_blur(&mut self, radius: usize, horizontal: bool) {
        let (lines, length) = if horizontal { (self.height, self.width) } else { (self.width, self.height) };
        let index = |line: usize, at: usize| if horizontal { line * self.width + at } else { at * self.width + line };
        let scale = 1.0 / (2 * radius + 1) as f32;
        let mut out = vec![0.0; self.values.len()];
        let mut row = vec![0.0f32; length];
        for line in 0..lines {
            for (at, value) in row.iter_mut().enumerate() {
                *value = self.values.get(index(line, at)).copied().unwrap_or(0.0);
            }
            let mut sum: f32 = row.iter().take(radius + 1).sum();
            for at in 0..length {
                if let Some(slot) = out.get_mut(index(line, at)) {
                    *slot = sum * scale;
                }
                if let Some(entering) = row.get(at + radius + 1) {
                    sum += entering;
                }
                if at >= radius
                    && let Some(leaving) = row.get(at - radius)
                {
                    sum -= leaving;
                }
            }
        }
        self.values = out;
    }
}

/// Box sizes whose three passes approximate a Gaussian (Kutskir's "fastest Gaussian blur").
fn boxes_for_gauss(sigma: f32) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut lower = ideal.floor() as usize;
    if lower.is_multiple_of(2) {
        lower = lower.saturating_sub(1).max(1);
    }
    let upper = lower + 2;
    let l = lower as f32;
    let m = ((12.0 * sigma * sigma - n * l * l - 4.0 * n * l - 3.0 * n) / (-4.0 * l - 4.0)).round();
    [0.0f32, 1.0, 2.0].map(|i| if i < m { lower } else { upper })
}

/// Fills a premultiplied pixmap from an alpha plane in one colour.
pub fn colorize(plane: &Plane, color: crate::color::Rgba) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(plane.width as u32, plane.height as u32)?;
    for (pixel, &alpha) in pixmap.pixels_mut().iter_mut().zip(&plane.values) {
        let a = (alpha * color.a).clamp(0.0, 1.0);
        let channel = |value: f32| (value * a * 255.0 + 0.5) as u8;
        if let Some(premultiplied) =
            tiny_skia::PremultipliedColorU8::from_rgba(channel(color.r), channel(color.g), channel(color.b), (a * 255.0 + 0.5) as u8)
        {
            *pixel = premultiplied;
        }
    }
    Some(pixmap)
}
