//! The engine-neutral BMFont description, its two writers (AngelCode XML and text) and a reader
//! for both, the way FontsCraft's `exporters/` write them.

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Info {
    pub face: String,
    pub size: i32,
    pub bold: bool,
    pub italic: bool,
    pub padding: [i32; 4],
    pub spacing: [i32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Common {
    pub line_height: i32,
    pub base: i32,
    pub scale_w: u32,
    pub scale_h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageFile {
    pub id: u32,
    pub file: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BitmapChar {
    pub id: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub xoffset: i32,
    pub yoffset: i32,
    pub xadvance: i32,
    pub page: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kerning {
    pub first: u32,
    pub second: u32,
    pub amount: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitmapFontData {
    pub info: Info,
    pub common: Common,
    pub pages: Vec<PageFile>,
    pub chars: Vec<BitmapChar>,
    pub kernings: Vec<Kerning>,
}

fn flag(value: bool) -> u8 {
    u8::from(value)
}

fn list<const N: usize>(values: [i32; N]) -> String {
    values.map(|value| value.to_string()).join(",")
}

fn attr(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// The character itself as a comment, for people reading the file; `--` may not appear in one.
fn note(id: u32) -> String {
    match char::from_u32(id) {
        Some(c) if id >= 0x21 && c != '-' => format!("<!-- {c} -->"),
        _ => String::new(),
    }
}

/// AngelCode BMFont XML, the form most engines' loaders read (PixiJS, Phaser, three.js loaders, …).
pub fn write_xml(data: &BitmapFontData) -> String {
    let (info, common) = (&data.info, &data.common);
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_string(),
        "<font>".into(),
        format!(
            r#"  <info face="{}" size="{}" bold="{}" italic="{}" charset="" unicode="1" stretchH="100" smooth="1" aa="1" padding="{}" spacing="{}" outline="0"/>"#,
            attr(&info.face),
            info.size,
            flag(info.bold),
            flag(info.italic),
            list(info.padding),
            list(info.spacing)
        ),
        format!(
            r#"  <common lineHeight="{}" base="{}" scaleW="{}" scaleH="{}" pages="{}" packed="0" alphaChnl="0" redChnl="4" greenChnl="4" blueChnl="4"/>"#,
            common.line_height,
            common.base,
            common.scale_w,
            common.scale_h,
            data.pages.len()
        ),
        "  <pages>".into(),
    ];
    lines.extend(data.pages.iter().map(|page| format!(r#"    <page id="{}" file="{}"/>"#, page.id, attr(&page.file))));
    lines.push("  </pages>".into());
    lines.push(format!(r#"  <chars count="{}">"#, data.chars.len()));
    lines.extend(data.chars.iter().map(|c| {
        format!(
            r#"    <char id="{}" x="{}" y="{}" width="{}" height="{}" xoffset="{}" yoffset="{}" xadvance="{}" page="{}" chnl="15"/>{}"#,
            c.id,
            c.x,
            c.y,
            c.width,
            c.height,
            c.xoffset,
            c.yoffset,
            c.xadvance,
            c.page,
            note(c.id)
        )
    }));
    lines.push("  </chars>".into());
    if !data.kernings.is_empty() {
        lines.push(format!(r#"  <kernings count="{}">"#, data.kernings.len()));
        lines.extend(data.kernings.iter().map(|k| format!(r#"    <kerning first="{}" second="{}" amount="{}"/>"#, k.first, k.second, k.amount)));
        lines.push("  </kernings>".into());
    }
    lines.push("</font>".into());
    lines.join("\n") + "\n"
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace(['"', '\r', '\n'], ""))
}

/// AngelCode BMFont text (`.fnt`). Its channel fields are written as FontsCraft writes them (0),
/// unlike the XML writer's 4.
pub fn write_text(data: &BitmapFontData) -> String {
    let (info, common) = (&data.info, &data.common);
    let mut lines = vec![
        format!(
            "info face={} size={} bold={} italic={} charset=\"\" unicode=1 stretchH=100 smooth=1 aa=1 padding={} spacing={} outline=0",
            quoted(&info.face),
            info.size,
            flag(info.bold),
            flag(info.italic),
            list(info.padding),
            list(info.spacing)
        ),
        format!(
            "common lineHeight={} base={} scaleW={} scaleH={} pages={} packed=0 alphaChnl=0 redChnl=0 greenChnl=0 blueChnl=0",
            common.line_height,
            common.base,
            common.scale_w,
            common.scale_h,
            data.pages.len()
        ),
    ];
    lines.extend(data.pages.iter().map(|page| format!("page id={} file={}", page.id, quoted(&page.file))));
    lines.push(format!("chars count={}", data.chars.len()));
    lines.extend(data.chars.iter().map(|c| {
        format!(
            "char id={} x={} y={} width={} height={} xoffset={} yoffset={} xadvance={} page={} chnl=15",
            c.id, c.x, c.y, c.width, c.height, c.xoffset, c.yoffset, c.xadvance, c.page
        )
    }));
    if !data.kernings.is_empty() {
        lines.push(format!("kernings count={}", data.kernings.len()));
        lines.extend(data.kernings.iter().map(|k| format!("kerning first={} second={} amount={}", k.first, k.second, k.amount)));
    }
    lines.join("\n") + "\n"
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("not a BMFont file")]
    NotBmFont,
    #[error("bad value {value:?} for {key} on line {line}")]
    BadValue { line: usize, key: String, value: String },
}

fn unescape(value: &str) -> String {
    value.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// `key=value` and `key="value"` pairs after a tag name.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let mut rest = text.trim_start();
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().rsplit(char::is_whitespace).next().unwrap_or_default().to_string();
        let after = &rest[eq + 1..];
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            match quoted.find('"') {
                Some(end) => (&quoted[..end], &quoted[end + 1..]),
                None => (quoted, ""),
            }
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            (&after[..end], &after[end..])
        };
        result.push((key, unescape(value)));
        rest = next;
    }
    result
}

/// A tag's line, name and attributes.
type Tag = (usize, String, Vec<(String, String)>);

/// Reads a BMFont file in either form.
pub fn parse(text: &str) -> Result<BitmapFontData, ParseError> {
    let xml = text.trim_start().starts_with('<');
    let mut tags: Vec<Tag> = Vec::new();
    if xml {
        let mut line = 1;
        let mut rest = text;
        while let Some(open) = rest.find('<') {
            line += rest[..open].matches('\n').count();
            let after = &rest[open + 1..];
            if let Some(comment) = after.strip_prefix("!--") {
                let Some(end) = comment.find("-->") else { break };
                line += comment[..end].matches('\n').count();
                rest = &comment[end + 3..];
                continue;
            }
            let mut quoted = false;
            let Some(close) = after.char_indices().find(|&(_, c)| {
                quoted ^= c == '"';
                c == '>' && !quoted
            }) else {
                break;
            };
            let close = close.0;
            let body = after[..close].trim_end_matches('/');
            if !body.starts_with(['?', '!', '/']) {
                let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
                tags.push((line, body[..name_end].to_string(), pairs(&body[name_end..])));
            }
            line += after[..close].matches('\n').count();
            rest = &after[close + 1..];
        }
    } else {
        for (index, raw) in text.lines().enumerate() {
            let raw = raw.trim();
            let name_end = raw.find(char::is_whitespace).unwrap_or(raw.len());
            if name_end > 0 {
                tags.push((index + 1, raw[..name_end].to_string(), pairs(&raw[name_end..])));
            }
        }
    }
    if !tags.iter().any(|(_, name, _)| name == "common") {
        return Err(ParseError::NotBmFont);
    }
    let mut data = BitmapFontData::default();
    for (line, name, values) in tags {
        let get = |key: &str| values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let bad = |key: &str, value: &str| ParseError::BadValue { line, key: key.into(), value: value.into() };
        let int = |key: &str| -> Result<i32, ParseError> {
            match get(key) {
                Some(value) => value.trim().parse().map_err(|_| bad(key, value)),
                None => Ok(0),
            }
        };
        let uint = |key: &str| -> Result<u32, ParseError> {
            match get(key) {
                Some(value) => value.trim().parse().map_err(|_| bad(key, value)),
                None => Ok(0),
            }
        };
        let ints = |key: &str| -> Result<Vec<i32>, ParseError> {
            get(key)
                .unwrap_or_default()
                .split(',')
                .filter(|part| !part.trim().is_empty())
                .map(|part| part.trim().parse().map_err(|_| bad(key, part)))
                .collect()
        };
        match name.as_str() {
            "info" => {
                let padding = ints("padding")?;
                let spacing = ints("spacing")?;
                data.info = Info {
                    face: get("face").unwrap_or_default().into(),
                    size: int("size")?,
                    bold: int("bold")? != 0,
                    italic: int("italic")? != 0,
                    padding: [0, 1, 2, 3].map(|i| padding.get(i).copied().unwrap_or(0)),
                    spacing: [0, 1].map(|i| spacing.get(i).copied().unwrap_or(0)),
                };
            }
            "common" => {
                data.common = Common { line_height: int("lineHeight")?, base: int("base")?, scale_w: uint("scaleW")?, scale_h: uint("scaleH")? };
            }
            "page" => data.pages.push(PageFile { id: uint("id")?, file: get("file").unwrap_or_default().into() }),
            "char" => data.chars.push(BitmapChar {
                id: uint("id")?,
                x: uint("x")?,
                y: uint("y")?,
                width: uint("width")?,
                height: uint("height")?,
                xoffset: int("xoffset")?,
                yoffset: int("yoffset")?,
                xadvance: int("xadvance")?,
                page: uint("page")?,
            }),
            "kerning" => data.kernings.push(Kerning { first: uint("first")?, second: uint("second")?, amount: int("amount")? }),
            _ => {}
        }
    }
    Ok(data)
}
