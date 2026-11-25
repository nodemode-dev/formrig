use frg_raster::{base64_encode, encode_rgb};

fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 8;
    while at + 8 <= png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
        let kind = String::from_utf8(png[at + 4..at + 8].to_vec()).unwrap();
        out.push((kind, png[at + 8..at + 8 + len].to_vec()));
        at += 12 + len;
    }
    assert_eq!(at, png.len());
    out
}

fn inflate_stored(z: &[u8]) -> Vec<u8> {
    assert_eq!(z[0] & 0x0f, 8);
    assert_eq!((u16::from(z[0]) << 8 | u16::from(z[1])) % 31, 0);
    let mut out = Vec::new();
    let mut at = 2;
    loop {
        let header = z[at];
        assert_eq!(header & 0b110, 0);
        let len = u16::from_le_bytes([z[at + 1], z[at + 2]]);
        let nlen = u16::from_le_bytes([z[at + 3], z[at + 4]]);
        assert_eq!(len, !nlen);
        out.extend_from_slice(&z[at + 5..at + 5 + len as usize]);
        at += 5 + len as usize;
        if header & 1 == 1 {
            break;
        }
    }
    out
}

#[test]
fn base64_matches_the_standard_alphabet_and_padding() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(&[0xfb, 0xff]), "+/8=");
}

#[test]
fn a_png_carries_its_size_and_every_pixel_row_unfiltered() {
    let (w, h) = (3u32, 2u32);
    let rgb: Vec<u8> = (0..(w * h * 3) as u8).collect();
    let png = encode_rgb(w, h, &rgb);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let parts = chunks(&png);
    assert_eq!(parts.first().map(|p| p.0.as_str()), Some("IHDR"));
    assert_eq!(parts.last().map(|p| p.0.as_str()), Some("IEND"));
    let ihdr = &parts[0].1;
    assert_eq!(u32::from_be_bytes(ihdr[0..4].try_into().unwrap()), w);
    assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), h);
    assert_eq!((ihdr[8], ihdr[9]), (8, 2));
    let data: Vec<u8> = parts.iter().filter(|p| p.0 == "IDAT").flat_map(|p| p.1.clone()).collect();
    let raw = inflate_stored(&data);
    let mut want = Vec::new();
    for row in rgb.chunks(9) {
        want.push(0);
        want.extend_from_slice(row);
    }
    assert_eq!(raw, want);
}

#[test]
fn a_large_image_spans_several_stored_blocks_and_still_round_trips() {
    let (w, h) = (200u32, 200u32);
    let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i % 251) as u8).collect();
    let png = encode_rgb(w, h, &rgb);
    let data: Vec<u8> = chunks(&png).into_iter().filter(|p| p.0 == "IDAT").flat_map(|p| p.1).collect();
    let raw = inflate_stored(&data);
    assert_eq!(raw.len(), (w as usize * 3 + 1) * h as usize);
    assert_eq!(&raw[1..601], &rgb[..600]);
}
