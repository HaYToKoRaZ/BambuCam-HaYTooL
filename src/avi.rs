//! Saf Rust RIFF/AVI MJPEG ayristirici (sifir harici bagimlilik, FFmpeg gerekmez).
//! Bambu Lab P1S/P1P/A1 `.avi` timelapse dosyalari MJPEG karelerinden olusur;
//! bazi masaustu oynaticilar bozuk/eksik indeks yuzunden eksik gosterir.
//! Bu modul tum gecerli JPEG karelerini tek tek cikarir.

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct ParsedAvi {
    pub path: String,
    pub name: String,
    pub size_bytes: usize,
    pub fps: f64,
    pub frames: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoMeta {
    pub path: String,
    pub name: String,
    pub size_bytes: usize,
    pub fps: f64,
    pub frame_count: usize,
}

impl ParsedAvi {
    pub fn meta(&self) -> VideoMeta {
        VideoMeta {
            path: self.path.clone(),
            name: self.name.clone(),
            size_bytes: self.size_bytes,
            fps: self.fps,
            frame_count: self.frames.len(),
        }
    }
}

fn read_u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let slice = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Bir JPEG karesini SOI (FF D8) .. EOI (FF D9) sinirlarina gore kirpar.
fn trim_jpeg_slice(chunk: &[u8]) -> Option<Vec<u8>> {
    if chunk.len() < 4 || chunk[0] != 0xFF || chunk[1] != 0xD8 {
        return None;
    }
    // Sondan geriye FF D9 ara (AVI 2-bayt hizalama dolgusunu temizle)
    let mut end = chunk.len();
    for i in (2..chunk.len()).rev() {
        if chunk[i - 1] == 0xFF && chunk[i] == 0xD9 {
            end = i + 1;
            break;
        }
    }
    Some(chunk[..end].to_vec())
}

/// RIFF/AVI icindeki `avih` FPS bilgisini ve `movi` video karelerini ayristirir.
pub fn parse_avi_mjpeg(path: &str, name: &str, data: &[u8]) -> Result<ParsedAvi, String> {
    if data.len() < 16 {
        return Err("Video dosyasi cok kisa veya bos.".to_string());
    }

    let mut fps = 30.0_f64;
    let mut frames: Vec<Vec<u8>> = Vec::new();

    if &data[0..4] == b"RIFF" && data.len() >= 12 && &data[8..12] == b"AVI " {
        parse_riff_chunks(data, 12, data.len(), &mut fps, &mut frames);
    }

    // Baslik/indeks bozuksa veya RIFF disindaysa ham JPEG taramasiyla kurtar
    if frames.is_empty() {
        frames = scan_raw_jpegs(data);
    }

    if frames.is_empty() {
        return Err("Bu video dosyasinda cozulur MJPEG karesi bulunamadi.".to_string());
    }

    Ok(ParsedAvi {
        path: path.to_string(),
        name: name.to_string(),
        size_bytes: data.len(),
        fps: fps.clamp(1.0, 60.0),
        frames,
    })
}

fn parse_riff_chunks(
    data: &[u8],
    start: usize,
    end: usize,
    fps: &mut f64,
    frames: &mut Vec<Vec<u8>>,
) {
    let mut pos = start;
    while pos + 8 <= end {
        let fourcc = &data[pos..pos + 4];
        let size = read_u32_le(data, pos + 4).unwrap_or(0) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(size).min(end);

        if fourcc == b"LIST" && payload_start + 4 <= payload_end {
            parse_riff_chunks(data, payload_start + 4, payload_end, fps, frames);
        } else if fourcc == b"avih" && payload_start + 4 <= payload_end {
            if let Some(us_per_frame) = read_u32_le(data, payload_start) {
                if us_per_frame >= 16_000 && us_per_frame <= 2_000_000 {
                    *fps = 1_000_000.0 / (us_per_frame as f64);
                }
            }
        } else if payload_end > payload_start + 3 {
            let chunk = &data[payload_start..payload_end];
            let is_video_chunk = fourcc.ends_with(b"dc")
                || fourcc.ends_with(b"db")
                || (chunk[0] == 0xFF && chunk[1] == 0xD8 && chunk[2] == 0xFF);
            if is_video_chunk {
                if let Some(jpeg) = trim_jpeg_slice(chunk) {
                    frames.push(jpeg);
                }
            }
        }

        // RIFF parcalari cift bayt sinirina hizalanir
        let padded = size + (size & 1);
        let next = payload_start.saturating_add(padded);
        if next <= pos {
            break;
        }
        pos = next;
    }
}

/// Bozuk/kesik AVI dosyalarindan tum gecerli JPEG karelerini tarayarak kurtarir.
fn scan_raw_jpegs(data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i] == 0xFF && data[i + 1] == 0xD8 && data[i + 2] == 0xFF {
            let mut j = i + 3;
            let mut found_end = None;
            while j + 1 < data.len() {
                if data[j] == 0xFF && data[j + 1] == 0xD9 {
                    found_end = Some(j + 2);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found_end {
                if end - i >= 128 {
                    out.push(data[i..end].to_vec());
                }
                i = end;
                continue;
            } else {
                break;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fake_jpeg(fill: u8) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
        v.extend(std::iter::repeat_n(fill, 140));
        v.push(0xFF);
        v.push(0xD9);
        v
    }

    #[test]
    fn parses_riff_avi_mjpeg_frames_and_fps() {
        let f1 = make_fake_jpeg(0x11);
        let f2 = make_fake_jpeg(0x22);

        let mut movi = Vec::new();
        movi.extend_from_slice(b"movi");
        movi.extend_from_slice(b"00dc");
        movi.extend_from_slice(&(f1.len() as u32).to_le_bytes());
        movi.extend_from_slice(&f1);
        movi.extend_from_slice(b"00dc");
        movi.extend_from_slice(&(f2.len() as u32).to_le_bytes());
        movi.extend_from_slice(&f2);

        let mut avih = vec![0u8; 56];
        avih[0..4].copy_from_slice(&40_000u32.to_le_bytes()); // 25 fps

        let mut avi = Vec::new();
        avi.extend_from_slice(b"RIFF");
        avi.extend_from_slice(&0u32.to_le_bytes()); // placeholder
        avi.extend_from_slice(b"AVI ");
        avi.extend_from_slice(b"avih");
        avi.extend_from_slice(&(avih.len() as u32).to_le_bytes());
        avi.extend_from_slice(&avih);
        avi.extend_from_slice(b"LIST");
        avi.extend_from_slice(&(movi.len() as u32).to_le_bytes());
        avi.extend_from_slice(&movi);
        let riff_len = (avi.len() - 8) as u32;
        avi[4..8].copy_from_slice(&riff_len.to_le_bytes());

        let parsed = parse_avi_mjpeg("/timelapse/test.avi", "test.avi", &avi).unwrap();
        assert_eq!(parsed.frames.len(), 2);
        assert!((parsed.fps - 25.0).abs() < 0.1);
        assert_eq!(parsed.frames[0], f1);
        assert_eq!(parsed.frames[1], f2);
    }

    #[test]
    fn recovers_frames_from_corrupt_header_via_raw_scan() {
        let f1 = make_fake_jpeg(0x33);
        let mut raw = vec![0x00, 0x01, 0x02, 0x03];
        raw.extend_from_slice(&f1);
        let parsed = parse_avi_mjpeg("/timelapse/broken.avi", "broken.avi", &raw).unwrap();
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.frames[0], f1);
    }
}
