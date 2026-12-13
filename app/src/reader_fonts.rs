use readwise_core::settings::ReaderFont;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct ReaderFontFace {
    pub path: String,
    pub weight: f32,
}

#[derive(Clone)]
pub struct ReaderFontFiles {
    pub regular: ReaderFontFace,
    pub italic: ReaderFontFace,
    pub bold: ReaderFontFace,
    pub bold_italic: ReaderFontFace,
}

#[derive(Clone)]
struct SourceFace {
    path: PathBuf,
    index: u32,
    weight: f32,
}

fn face(path: &Path, index: u32) -> SourceFace {
    SourceFace {
        path: path.to_path_buf(),
        index,
        weight: 0.0,
    }
}

fn weighted_face(path: &Path, weight: f32) -> SourceFace {
    SourceFace {
        path: path.to_path_buf(),
        index: 0,
        weight,
    }
}

fn u16_be(bytes: &[u8], offset: usize) -> Option<usize> {
    Some(u16::from_be_bytes(bytes.get(offset..offset + 2)?.try_into().ok()?) as usize)
}

fn u32_be(bytes: &[u8], offset: usize) -> Option<usize> {
    Some(u32::from_be_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?) as usize)
}

/// Makepad currently loads face 0 of a TTC. Materialize the requested face as
/// an sfnt in the user's temporary directory; system font bytes stay local.
fn extract_collection_face(bytes: &[u8], index: u32) -> Option<Vec<u8>> {
    if bytes.get(..4)? != b"ttcf" {
        return (index == 0).then(|| bytes.to_vec());
    }
    let count = u32_be(bytes, 8)?;
    if index as usize >= count {
        return None;
    }
    let start = u32_be(bytes, 12 + index as usize * 4)?;
    let tables = u16_be(bytes, start + 4)?;
    let directory_end = start.checked_add(12 + tables * 16)?;
    let mut output = bytes.get(start..directory_end)?.to_vec();
    for table in 0..tables {
        let record = start + 12 + table * 16;
        let offset = u32_be(bytes, record + 8)?;
        let length = u32_be(bytes, record + 12)?;
        let table_bytes = bytes.get(offset..offset.checked_add(length)?)?;
        let new_offset = (output.len() + 3) & !3;
        output.resize(new_offset, 0);
        let output_record = 12 + table * 16 + 8;
        output[output_record..output_record + 4]
            .copy_from_slice(&(new_offset as u32).to_be_bytes());
        output.extend_from_slice(table_bytes);
    }
    Some(output)
}

/// Reads the OpenType PostScript name (nameID = 6) of a face inside an sfnt or TTC.
#[cfg(any(target_os = "ios", test))]
fn font_face_postscript_name(bytes: &[u8], face_start: usize) -> Option<String> {
    let tables = u16_be(bytes, face_start + 4)?;
    let mut name_offset = None;
    let mut name_len = 0usize;
    for table in 0..tables {
        let record = face_start + 12 + table * 16;
        if bytes.get(record..record + 4)? == b"name" {
            name_offset = u32_be(bytes, record + 8);
            name_len = u32_be(bytes, record + 12)?;
            break;
        }
    }
    let name_offset = name_offset?;
    let name_table = bytes.get(name_offset..name_offset.checked_add(name_len)?)?;
    let count = u16_be(name_table, 2)?;
    let string_offset = u16_be(name_table, 4)?;
    let mut mac_fallback = None;
    for idx in 0..count {
        let rec = 6 + idx * 12;
        let platform_id = u16_be(name_table, rec)?;
        let name_id = u16_be(name_table, rec + 6)?;
        if name_id != 6 {
            continue;
        }
        let len = u16_be(name_table, rec + 8)?;
        let off = u16_be(name_table, rec + 10)?;
        let raw = name_table.get(string_offset + off..string_offset + off + len)?;
        if platform_id == 3 || platform_id == 0 {
            let units: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            return Some(String::from_utf16_lossy(&units));
        }
        if platform_id == 1 && mac_fallback.is_none() {
            mac_fallback = Some(String::from_utf8_lossy(raw).into_owned());
        }
    }
    mac_fallback
}

/// Finds the TTC face index matching a PostScript name (case-insensitive).
#[cfg(any(target_os = "ios", test))]
fn find_ttc_face_index(path: &Path, postscript_names: &[&str]) -> Option<u32> {
    let bytes = fs::read(path).ok()?;
    if bytes.get(..4) != Some(b"ttcf") {
        return Some(0);
    }
    let count = u32_be(&bytes, 8)?;
    let mut names = Vec::with_capacity(count);
    for idx in 0..count {
        let start = u32_be(&bytes, 12 + idx * 4)?;
        names.push((idx as u32, font_face_postscript_name(&bytes, start)));
    }
    for wanted in postscript_names {
        if let Some((idx, _)) = names.iter().find(|(_, ps)| {
            ps.as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
        }) {
            return Some(*idx);
        }
    }
    None
}

fn prepare_face(font: ReaderFont, role: &str, source: SourceFace) -> Option<ReaderFontFace> {
    if !source.path.is_file() {
        return None;
    }
    let is_ttc = source
        .path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ttc"));
    let path = if is_ttc {
        let cache = std::env::temp_dir().join("readwise-reader-fonts");
        fs::create_dir_all(&cache).ok()?;
        let target = cache.join(format!("{}-{role}-{}.ttf", font.as_str(), source.index));
        if !target.is_file() {
            let bytes = fs::read(&source.path).ok()?;
            let extracted = extract_collection_face(&bytes, source.index)?;
            let staging = cache.join(format!(
                "{}-{role}-{}.tmp",
                font.as_str(),
                std::process::id()
            ));
            fs::write(&staging, extracted).ok()?;
            fs::rename(&staging, &target).ok()?;
        }
        target
    } else {
        source.path
    };
    Some(ReaderFontFace {
        path: path.to_string_lossy().into_owned(),
        weight: source.weight,
    })
}

fn prepare_quad(font: ReaderFont, faces: [SourceFace; 4]) -> Option<ReaderFontFiles> {
    let [regular, italic, bold, bold_italic] = faces;
    Some(ReaderFontFiles {
        regular: prepare_face(font, "regular", regular)?,
        italic: prepare_face(font, "italic", italic)?,
        bold: prepare_face(font, "bold", bold)?,
        bold_italic: prepare_face(font, "bold-italic", bold_italic)?,
    })
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    fn system_font(name: &str) -> PathBuf {
        Path::new("/System/Library/Fonts").join(name)
    }

    fn supplemental_font(name: &str) -> PathBuf {
        system_font(&format!("Supplemental/{name}"))
    }

    fn apple_font_asset(name: &str) -> Option<PathBuf> {
        let root = Path::new("/System/Library/AssetsV2/com_apple_MobileAsset_Font8");
        fs::read_dir(root)
            .ok()?
            .flatten()
            .map(|entry| entry.path().join("AssetData").join(name))
            .find(|path| path.is_file())
    }

    fn source_faces(font: ReaderFont) -> Option<[SourceFace; 4]> {
        let (path, indices) = match font {
            ReaderFont::Canela => (apple_font_asset("CanelaText.ttc")?, [0, 2, 1, 3]),
            ReaderFont::Athelas => (supplemental_font("Athelas.ttc"), [0, 1, 3, 2]),
            ReaderFont::AvenirNext => (system_font("Avenir Next.ttc"), [7, 4, 0, 1]),
            ReaderFont::Charter => (supplemental_font("Charter.ttc"), [0, 1, 3, 2]),
            ReaderFont::Iowan => (supplemental_font("Iowan Old Style.ttc"), [0, 2, 1, 3]),
            ReaderFont::Palatino => (system_font("Palatino.ttc"), [0, 1, 2, 3]),
            ReaderFont::ProximaNova => (apple_font_asset("ProximaNova.ttc")?, [0, 1, 2, 3]),
            ReaderFont::Publico => (apple_font_asset("PublicoText.ttc")?, [0, 1, 2, 3]),
            ReaderFont::Seravek => (supplemental_font("Seravek.ttc"), [0, 1, 9, 8]),
            ReaderFont::Georgia => {
                let root = Path::new("/System/Library/Fonts/Supplemental");
                return Some([
                    face(&root.join("Georgia.ttf"), 0),
                    face(&root.join("Georgia Italic.ttf"), 0),
                    face(&root.join("Georgia Bold.ttf"), 0),
                    face(&root.join("Georgia Bold Italic.ttf"), 0),
                ]);
            }
            ReaderFont::TimesNewRoman => {
                let root = Path::new("/System/Library/Fonts/Supplemental");
                return Some([
                    face(&root.join("Times New Roman.ttf"), 0),
                    face(&root.join("Times New Roman Italic.ttf"), 0),
                    face(&root.join("Times New Roman Bold.ttf"), 0),
                    face(&root.join("Times New Roman Bold Italic.ttf"), 0),
                ]);
            }
            ReaderFont::SanFrancisco => {
                let regular = system_font("SFNS.ttf");
                let italic = system_font("SFNSItalic.ttf");
                return Some([
                    weighted_face(&regular, 400.0),
                    weighted_face(&italic, 400.0),
                    weighted_face(&regular, 700.0),
                    weighted_face(&italic, 700.0),
                ]);
            }
            ReaderFont::NewYork => {
                let regular = system_font("NewYork.ttf");
                let italic = system_font("NewYorkItalic.ttf");
                return Some([
                    weighted_face(&regular, 400.0),
                    weighted_face(&italic, 400.0),
                    weighted_face(&regular, 700.0),
                    weighted_face(&italic, 700.0),
                ]);
            }
            ReaderFont::Original => return None,
        };
        Some(indices.map(|index| face(&path, index)))
    }

    pub fn prepare(font: ReaderFont) -> Option<ReaderFontFiles> {
        prepare_quad(font, source_faces(font)?)
    }
}

#[cfg(target_os = "ios")]
mod ios {
    use super::*;
    use makepad_apple_sys::*;
    use std::ffi::c_void;

    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        static kCTFontURLAttribute: ObjcId;
        fn CTFontDescriptorCreateWithNameAndSize(name: ObjcId, size: f64) -> ObjcId;
        fn CTFontDescriptorCopyAttribute(descriptor: ObjcId, attribute: ObjcId) -> ObjcId;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    fn coretext_font_path(postscript_name: &str) -> Option<PathBuf> {
        unsafe {
            let name = str_to_nsstring(postscript_name);
            let desc = CTFontDescriptorCreateWithNameAndSize(name, 12.0);
            if desc == nil {
                return None;
            }
            let url = CTFontDescriptorCopyAttribute(desc, kCTFontURLAttribute);
            CFRelease(desc as *const c_void);
            if url == nil {
                return None;
            }
            let path_ns: ObjcId = msg_send![url, path];
            let path = if path_ns != nil {
                Some(PathBuf::from(nsstring_to_string(path_ns)))
            } else {
                None
            };
            CFRelease(url as *const c_void);
            path.filter(|p| p.is_file())
        }
    }

    fn resolve_postscript_face(candidates: &[&str]) -> Option<SourceFace> {
        for &ps in candidates {
            if let Some(path) = coretext_font_path(ps) {
                let index = find_ttc_face_index(&path, &[ps]).unwrap_or(0);
                return Some(face(&path, index));
            }
        }
        None
    }

    fn resolve_quad_by_ps(
        reg: &[&str],
        ita: &[&str],
        bld: &[&str],
        bi: &[&str],
    ) -> Option<[SourceFace; 4]> {
        let regular = resolve_postscript_face(reg)?;
        let italic = resolve_postscript_face(ita).unwrap_or_else(|| regular.clone());
        let bold = resolve_postscript_face(bld).unwrap_or_else(|| regular.clone());
        let bold_italic = resolve_postscript_face(bi).unwrap_or_else(|| bold.clone());
        Some([regular, italic, bold, bold_italic])
    }

    fn ios_core_font(file: &str) -> Option<PathBuf> {
        for dir in [
            "/System/Library/Fonts/Core",
            "/System/Library/Fonts/CoreUI",
            "/System/Library/Fonts/CoreAddition",
            "/System/Library/Fonts/AppFonts",
        ] {
            let candidate = Path::new(dir).join(file);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    fn resolve_variable_pair(regular_file: &str, italic_file: &str) -> Option<[SourceFace; 4]> {
        let regular = ios_core_font(regular_file)?;
        let italic = ios_core_font(italic_file).unwrap_or_else(|| regular.clone());
        Some([
            weighted_face(&regular, 400.0),
            weighted_face(&italic, 400.0),
            weighted_face(&regular, 700.0),
            weighted_face(&italic, 700.0),
        ])
    }

    fn resolve_ttc_quad(
        file: &str,
        reg: &[&str],
        ita: &[&str],
        bld: &[&str],
        bi: &[&str],
    ) -> Option<[SourceFace; 4]> {
        let path = ios_core_font(file)?;
        let r = find_ttc_face_index(&path, reg).unwrap_or(0);
        let i = find_ttc_face_index(&path, ita).unwrap_or(r);
        let b = find_ttc_face_index(&path, bld).unwrap_or(r);
        let bi = find_ttc_face_index(&path, bi).unwrap_or(b);
        Some([
            face(&path, r),
            face(&path, i),
            face(&path, b),
            face(&path, bi),
        ])
    }

    fn source_faces(font: ReaderFont) -> Option<[SourceFace; 4]> {
        match font {
            ReaderFont::Original => None,
            ReaderFont::SanFrancisco => resolve_variable_pair("SFUI.ttf", "SFUIItalic.ttf"),
            ReaderFont::NewYork => resolve_variable_pair("NewYork.ttf", "NewYorkItalic.ttf"),
            ReaderFont::TimesNewRoman => {
                if let (Some(r), Some(i), Some(b), Some(bi)) = (
                    ios_core_font("TimesNewRoman.ttf"),
                    ios_core_font("TimesNewRomanItalic.ttf"),
                    ios_core_font("TimesNewRomanBold.ttf"),
                    ios_core_font("TimesNewRomanBoldItalic.ttf"),
                ) {
                    Some([face(&r, 0), face(&i, 0), face(&b, 0), face(&bi, 0)])
                } else {
                    resolve_quad_by_ps(
                        &["TimesNewRomanPSMT"],
                        &["TimesNewRomanPS-ItalicMT"],
                        &["TimesNewRomanPS-BoldMT"],
                        &["TimesNewRomanPS-BoldItalicMT"],
                    )
                }
            }
            ReaderFont::AvenirNext => resolve_ttc_quad(
                "AvenirNext.ttc",
                &["AvenirNext-Regular"],
                &["AvenirNext-Italic"],
                &["AvenirNext-Bold", "AvenirNext-DemiBold"],
                &["AvenirNext-BoldItalic", "AvenirNext-DemiBoldItalic"],
            )
            .or_else(|| {
                resolve_quad_by_ps(
                    &["AvenirNext-Regular"],
                    &["AvenirNext-Italic"],
                    &["AvenirNext-Bold"],
                    &["AvenirNext-BoldItalic"],
                )
            }),
            ReaderFont::Iowan => resolve_ttc_quad(
                "IowanOldStyle.ttc",
                &["IowanOldStyle-Roman"],
                &["IowanOldStyle-Italic"],
                &["IowanOldStyle-Bold"],
                &["IowanOldStyle-BoldItalic"],
            )
            .or_else(|| {
                resolve_quad_by_ps(
                    &["IowanOldStyle-Roman"],
                    &["IowanOldStyle-Italic"],
                    &["IowanOldStyle-Bold"],
                    &["IowanOldStyle-BoldItalic"],
                )
            }),
            ReaderFont::Georgia => resolve_quad_by_ps(
                &["Georgia"],
                &["Georgia-Italic"],
                &["Georgia-Bold"],
                &["Georgia-BoldItalic"],
            )
            .or_else(|| source_faces(ReaderFont::NewYork)),
            ReaderFont::Palatino => resolve_quad_by_ps(
                &["Palatino-Roman"],
                &["Palatino-Italic"],
                &["Palatino-Bold"],
                &["Palatino-BoldItalic"],
            )
            .or_else(|| {
                resolve_ttc_quad(
                    "Baskerville.ttc",
                    &["Baskerville"],
                    &["Baskerville-Italic"],
                    &["Baskerville-Bold"],
                    &["Baskerville-BoldItalic"],
                )
            }),
            ReaderFont::Charter => resolve_quad_by_ps(
                &["Charter-Roman"],
                &["Charter-Italic"],
                &["Charter-Bold"],
                &["Charter-BoldItalic"],
            )
            .or_else(|| source_faces(ReaderFont::Iowan)),
            ReaderFont::Athelas => resolve_quad_by_ps(
                &["Athelas-Regular"],
                &["Athelas-Italic"],
                &["Athelas-Bold"],
                &["Athelas-BoldItalic"],
            )
            .or_else(|| {
                resolve_ttc_quad(
                    "Baskerville.ttc",
                    &["Baskerville"],
                    &["Baskerville-Italic"],
                    &["Baskerville-Bold"],
                    &["Baskerville-BoldItalic"],
                )
            }),
            ReaderFont::Seravek => resolve_quad_by_ps(
                &["Seravek"],
                &["Seravek-Italic"],
                &["Seravek-Bold"],
                &["Seravek-BoldItalic"],
            )
            .or_else(|| {
                resolve_ttc_quad(
                    "HelveticaNeue.ttc",
                    &["HelveticaNeue"],
                    &["HelveticaNeue-Italic"],
                    &["HelveticaNeue-Bold"],
                    &["HelveticaNeue-BoldItalic"],
                )
            }),
            ReaderFont::Canela => resolve_quad_by_ps(
                &["CanelaText-Regular", "Canela-Regular"],
                &["CanelaText-RegularItalic", "Canela-RegularItalic"],
                &["CanelaText-Medium", "CanelaText-Bold"],
                &["CanelaText-MediumItalic", "CanelaText-BoldItalic"],
            )
            .or_else(|| source_faces(ReaderFont::NewYork)),
            ReaderFont::Publico => resolve_quad_by_ps(
                &["PublicoText-Roman"],
                &["PublicoText-Italic"],
                &["PublicoText-Bold"],
                &["PublicoText-BoldItalic"],
            )
            .or_else(|| source_faces(ReaderFont::Iowan)),
            ReaderFont::ProximaNova => resolve_quad_by_ps(
                &["ProximaNova-Regular"],
                &["ProximaNova-RegularIt", "ProximaNova-Italic"],
                &["ProximaNova-Bold"],
                &["ProximaNova-BoldIt", "ProximaNova-BoldItalic"],
            )
            .or_else(|| source_faces(ReaderFont::AvenirNext)),
        }
    }

    pub fn prepare(font: ReaderFont) -> Option<ReaderFontFiles> {
        prepare_quad(font, source_faces(font)?)
    }
}

#[cfg(target_os = "windows")]
mod windows_fonts {
    use super::*;

    fn win_font(name: &str) -> PathBuf {
        let root = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join("Fonts").join(name)
    }

    fn quad_files(r: &str, i: &str, b: &str, bi: &str) -> Option<[SourceFace; 4]> {
        let regular = win_font(r);
        if !regular.is_file() {
            return None;
        }
        let italic = win_font(i);
        let bold = win_font(b);
        let bold_italic = win_font(bi);
        Some([
            face(&regular, 0),
            face(if italic.is_file() { &italic } else { &regular }, 0),
            face(if bold.is_file() { &bold } else { &regular }, 0),
            face(
                if bold_italic.is_file() {
                    &bold_italic
                } else if bold.is_file() {
                    &bold
                } else {
                    &regular
                },
                0,
            ),
        ])
    }

    pub fn prepare(font: ReaderFont) -> Option<ReaderFontFiles> {
        let faces = match font {
            ReaderFont::Original => return None,
            ReaderFont::Georgia => quad_files(
                "georgia.ttf",
                "georgiai.ttf",
                "georgiab.ttf",
                "georgiaz.ttf",
            )?,
            ReaderFont::TimesNewRoman => {
                quad_files("times.ttf", "timesi.ttf", "timesbd.ttf", "timesbi.ttf")?
            }
            ReaderFont::Palatino => quad_files("pala.ttf", "palai.ttf", "palab.ttf", "palabi.ttf")?,
            ReaderFont::SanFrancisco | ReaderFont::Seravek => quad_files(
                "segoeui.ttf",
                "segoeuii.ttf",
                "segoeuib.ttf",
                "segoeuiz.ttf",
            )?,
            ReaderFont::AvenirNext | ReaderFont::ProximaNova => quad_files(
                "calibri.ttf",
                "calibrii.ttf",
                "calibrib.ttf",
                "calibriz.ttf",
            )
            .or_else(|| {
                quad_files(
                    "segoeui.ttf",
                    "segoeuii.ttf",
                    "segoeuib.ttf",
                    "segoeuiz.ttf",
                )
            })?,
            ReaderFont::Charter
            | ReaderFont::Iowan
            | ReaderFont::Athelas
            | ReaderFont::Canela
            | ReaderFont::Publico
            | ReaderFont::NewYork => quad_files(
                "constan.ttf",
                "constani.ttf",
                "constanb.ttf",
                "constanz.ttf",
            )
            .or_else(|| {
                quad_files(
                    "georgia.ttf",
                    "georgiai.ttf",
                    "georgiab.ttf",
                    "georgiaz.ttf",
                )
            })?,
        };
        prepare_quad(font, faces)
    }
}

#[cfg(target_os = "linux")]
mod linux_fonts {
    use super::*;
    use std::sync::OnceLock;

    fn collect_fonts(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_fonts(&path, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf"))
            {
                out.push(path);
            }
        }
    }

    fn system_font_index() -> &'static [PathBuf] {
        static INDEX: OnceLock<Vec<PathBuf>> = OnceLock::new();
        INDEX.get_or_init(|| {
            let mut files = Vec::new();
            for root in ["/usr/share/fonts", "/usr/local/share/fonts"] {
                collect_fonts(Path::new(root), &mut files);
            }
            if let Some(home) = std::env::var_os("HOME") {
                collect_fonts(&PathBuf::from(home).join(".local/share/fonts"), &mut files);
            }
            files
        })
    }

    fn find_file(names: &[&str]) -> Option<PathBuf> {
        let index = system_font_index();
        for wanted in names {
            if let Some(path) = index.iter().find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
            }) {
                return Some(path.clone());
            }
        }
        None
    }

    fn quad_by_names(
        reg: &[&str],
        ita: &[&str],
        bld: &[&str],
        bi: &[&str],
    ) -> Option<[SourceFace; 4]> {
        let regular = find_file(reg)?;
        let italic = find_file(ita).unwrap_or_else(|| regular.clone());
        let bold = find_file(bld).unwrap_or_else(|| regular.clone());
        let bold_italic = find_file(bi).unwrap_or_else(|| bold.clone());
        Some([
            face(&regular, 0),
            face(&italic, 0),
            face(&bold, 0),
            face(&bold_italic, 0),
        ])
    }

    pub fn prepare(font: ReaderFont) -> Option<ReaderFontFiles> {
        let faces = match font {
            ReaderFont::Original => return None,
            ReaderFont::Georgia => quad_by_names(
                &[
                    "Georgia.ttf",
                    "DejaVuSerif.ttf",
                    "LiberationSerif-Regular.ttf",
                ],
                &[
                    "Georgia_Italic.ttf",
                    "DejaVuSerif-Italic.ttf",
                    "LiberationSerif-Italic.ttf",
                ],
                &[
                    "Georgia_Bold.ttf",
                    "DejaVuSerif-Bold.ttf",
                    "LiberationSerif-Bold.ttf",
                ],
                &[
                    "Georgia_Bold_Italic.ttf",
                    "DejaVuSerif-BoldItalic.ttf",
                    "LiberationSerif-BoldItalic.ttf",
                ],
            )?,
            ReaderFont::TimesNewRoman => quad_by_names(
                &[
                    "Times_New_Roman.ttf",
                    "LiberationSerif-Regular.ttf",
                    "NimbusRoman-Regular.otf",
                ],
                &[
                    "Times_New_Roman_Italic.ttf",
                    "LiberationSerif-Italic.ttf",
                    "NimbusRoman-Italic.otf",
                ],
                &[
                    "Times_New_Roman_Bold.ttf",
                    "LiberationSerif-Bold.ttf",
                    "NimbusRoman-Bold.otf",
                ],
                &[
                    "Times_New_Roman_Bold_Italic.ttf",
                    "LiberationSerif-BoldItalic.ttf",
                    "NimbusRoman-BoldItalic.otf",
                ],
            )?,
            ReaderFont::SanFrancisco
            | ReaderFont::Seravek
            | ReaderFont::AvenirNext
            | ReaderFont::ProximaNova => quad_by_names(
                &[
                    "NotoSans-Regular.ttf",
                    "Ubuntu-R.ttf",
                    "DejaVuSans.ttf",
                    "LiberationSans-Regular.ttf",
                ],
                &[
                    "NotoSans-Italic.ttf",
                    "Ubuntu-RI.ttf",
                    "DejaVuSans-Oblique.ttf",
                    "LiberationSans-Italic.ttf",
                ],
                &[
                    "NotoSans-Bold.ttf",
                    "Ubuntu-B.ttf",
                    "DejaVuSans-Bold.ttf",
                    "LiberationSans-Bold.ttf",
                ],
                &[
                    "NotoSans-BoldItalic.ttf",
                    "Ubuntu-BI.ttf",
                    "DejaVuSans-BoldOblique.ttf",
                    "LiberationSans-BoldItalic.ttf",
                ],
            )?,
            ReaderFont::Canela
            | ReaderFont::Athelas
            | ReaderFont::Charter
            | ReaderFont::Iowan
            | ReaderFont::Palatino
            | ReaderFont::Publico
            | ReaderFont::NewYork => quad_by_names(
                &[
                    "NotoSerif-Regular.ttf",
                    "DejaVuSerif.ttf",
                    "LiberationSerif-Regular.ttf",
                ],
                &[
                    "NotoSerif-Italic.ttf",
                    "DejaVuSerif-Italic.ttf",
                    "LiberationSerif-Italic.ttf",
                ],
                &[
                    "NotoSerif-Bold.ttf",
                    "DejaVuSerif-Bold.ttf",
                    "LiberationSerif-Bold.ttf",
                ],
                &[
                    "NotoSerif-BoldItalic.ttf",
                    "DejaVuSerif-BoldItalic.ttf",
                    "LiberationSerif-BoldItalic.ttf",
                ],
            )?,
        };
        prepare_quad(font, faces)
    }
}

#[cfg(target_os = "android")]
mod android_fonts {
    use super::*;

    fn android_font(names: &[&str]) -> Option<PathBuf> {
        let root = Path::new("/system/fonts");
        names
            .iter()
            .map(|name| root.join(name))
            .find(|path| path.is_file())
    }

    fn quad(reg: &[&str], ita: &[&str], bld: &[&str], bi: &[&str]) -> Option<[SourceFace; 4]> {
        let regular = android_font(reg)?;
        let italic = android_font(ita).unwrap_or_else(|| regular.clone());
        let bold = android_font(bld).unwrap_or_else(|| regular.clone());
        let bold_italic = android_font(bi).unwrap_or_else(|| bold.clone());
        Some([
            face(&regular, 0),
            face(&italic, 0),
            face(&bold, 0),
            face(&bold_italic, 0),
        ])
    }

    pub fn prepare(font: ReaderFont) -> Option<ReaderFontFiles> {
        let faces = match font {
            ReaderFont::Original => return None,
            ReaderFont::SanFrancisco
            | ReaderFont::Seravek
            | ReaderFont::AvenirNext
            | ReaderFont::ProximaNova => quad(
                &["Roboto-Regular.ttf", "RobotoStatic-Regular.ttf"],
                &["Roboto-Italic.ttf"],
                &["Roboto-Bold.ttf"],
                &["Roboto-BoldItalic.ttf"],
            )?,
            ReaderFont::Canela
            | ReaderFont::Athelas
            | ReaderFont::Charter
            | ReaderFont::Georgia
            | ReaderFont::Iowan
            | ReaderFont::Palatino
            | ReaderFont::Publico
            | ReaderFont::NewYork
            | ReaderFont::TimesNewRoman => quad(
                &["NotoSerif-Regular.ttf", "DroidSerif-Regular.ttf"],
                &["NotoSerif-Italic.ttf", "DroidSerif-Italic.ttf"],
                &["NotoSerif-Bold.ttf", "DroidSerif-Bold.ttf"],
                &["NotoSerif-BoldItalic.ttf", "DroidSerif-BoldItalic.ttf"],
            )?,
        };
        prepare_quad(font, faces)
    }
}

pub fn prepare_reader_font(font: ReaderFont) -> Option<ReaderFontFiles> {
    #[cfg(target_os = "macos")]
    {
        macos::prepare(font)
    }
    #[cfg(target_os = "ios")]
    {
        ios::prepare(font)
    }
    #[cfg(target_os = "windows")]
    {
        windows_fonts::prepare(font)
    }
    #[cfg(target_os = "linux")]
    {
        linux_fonts::prepare(font)
    }
    #[cfg(target_os = "android")]
    {
        android_fonts::prepare(font)
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "windows",
        target_os = "linux",
        target_os = "android"
    )))]
    {
        let _ = font;
        None
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn every_listed_system_font_has_four_readable_faces() {
        for font in ReaderFont::ALL {
            if font == ReaderFont::Original {
                continue;
            }
            let faces =
                prepare_reader_font(font).unwrap_or_else(|| panic!("{} is missing", font.label()));
            for face in [faces.regular, faces.italic, faces.bold, faces.bold_italic] {
                assert!(
                    std::path::Path::new(&face.path).is_file(),
                    "{} face {} is unreadable",
                    font.label(),
                    face.path
                );
            }
        }
    }

    #[test]
    fn ttc_postscript_lookup_finds_known_faces_in_apple_collections() {
        let path = Path::new("/System/Library/Fonts/Palatino.ttc");
        if path.is_file() {
            assert!(find_ttc_face_index(path, &["Palatino-Roman"]).is_some());
            assert!(find_ttc_face_index(path, &["Palatino-Italic"]).is_some());
            assert!(find_ttc_face_index(path, &["Palatino-Bold"]).is_some());
        }
    }
}
