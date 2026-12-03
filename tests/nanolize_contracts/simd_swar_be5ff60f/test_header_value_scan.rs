// Header-value scanning of the portable (SWAR) backend, observed through the
// public header parser: a value runs over tab, 0x20..=0x7e and 0x80..=0xff
// and stops at the first other byte, which decides what the parser reports.
use httparse::{parse_headers, Error, Status, EMPTY_HEADER};

type Parsed = Result<Option<(usize, Vec<(String, Vec<u8>)>)>, Error>;

// Ok(None) stands for Status::Partial.
fn scan(src: &[u8]) -> Parsed {
    let mut headers = [EMPTY_HEADER; 8];
    match parse_headers(src, &mut headers) {
        Ok(Status::Complete((used, parsed))) => Ok(Some((
            used,
            parsed
                .iter()
                .map(|h| (h.name.to_string(), h.value.to_vec()))
                .collect(),
        ))),
        Ok(Status::Partial) => Ok(None),
        Err(e) => Err(e),
    }
}

fn complete(used: usize, headers: &[(&str, &[u8])]) -> Parsed {
    Ok(Some((
        used,
        headers
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_vec()))
            .collect(),
    )))
}

// The header-value class, written out independently of the crate.
fn is_value_byte(b: u8) -> bool {
    b == b'\t' || (0x20..=0x7e).contains(&b) || b >= 0x80
}

fn one_byte_value_has_nothing_to_scan() {
    assert_eq!(scan(b"A:v\n\n"), complete(5, &[("A", b"v")]));
    assert_eq!(scan(b"A:v\r\n\r\n"), complete(7, &[("A", b"v")]));
}

fn value_shorter_than_a_block() {
    assert_eq!(scan(b"A:vwx\n\n"), complete(7, &[("A", b"vwx")]));
    assert_eq!(scan(b"A:vwxyz\r\n\r\n"), complete(11, &[("A", b"vwxyz")]));
}

fn value_ends_at_each_offset_of_the_first_block() {
    // After the first value byte, between 8 and 15 bytes are left, and the
    // line feed sits at offset i of the first eight-byte block.
    for i in 0..8usize {
        let value = "vwxyz012"[..i + 1].as_bytes();
        let mut src = b"A:".to_vec();
        src.extend_from_slice(value);
        src.extend_from_slice(b"\nBc:d\n\n");
        assert_eq!(
            scan(&src),
            complete(src.len(), &[("A", value), ("Bc", b"d")]),
            "i={}",
            i
        );
    }
}

fn value_ends_with_crlf_at_each_offset_of_the_first_block() {
    for i in 0..8usize {
        let value = "vwxyz012"[..i + 1].as_bytes();
        let mut src = b"A:".to_vec();
        src.extend_from_slice(value);
        src.extend_from_slice(b"\r\nB:c\r\n\r\n");
        assert_eq!(
            scan(&src),
            complete(src.len(), &[("A", value), ("B", b"c")]),
            "i={}",
            i
        );
    }
}

fn value_fills_one_block_and_ends_in_the_tail() {
    // One full block of eight value bytes, then i more, then the line feed.
    for i in 0..8usize {
        let value = "vbcdefghijklmnop"[..9 + i].as_bytes();
        let mut src = b"A:".to_vec();
        src.extend_from_slice(value);
        src.extend_from_slice(b"\n\n");
        assert_eq!(
            scan(&src),
            complete(src.len(), &[("A", value)]),
            "i={}",
            i
        );
    }
}

fn long_value_is_finished_after_wider_blocks() {
    // 1 + 16 + 3 value bytes, then 1 + 32 + 2.
    assert_eq!(
        scan(b"A:v0123456789abcdefxyz\n\n"),
        complete(24, &[("A", b"v0123456789abcdefxyz")])
    );
    let value = b"text/html; charset=utf-8; q=0.9,*/*";
    assert_eq!(value.len(), 35);
    let mut src = b"A:".to_vec();
    src.extend_from_slice(value);
    src.extend_from_slice(b"\n\n");
    assert_eq!(scan(&src), complete(39, &[("A", value)]));
}

fn value_running_to_the_end_of_input_is_partial() {
    // The scan stops at the end of the buffer, and nothing follows it.
    assert_eq!(scan(b"A:v"), Ok(None));
    assert_eq!(scan(b"A:vw"), Ok(None));
    assert_eq!(scan(b"A:vbcdefgh"), Ok(None));
    assert_eq!(scan(b"A:vbcdefghi"), Ok(None));
    assert_eq!(scan(b"A:vbcdefghij"), Ok(None));
    assert_eq!(scan(b"A:vbcdefghijklmnop"), Ok(None));
    assert_eq!(scan(b"A:vbcdefghijklmnopq"), Ok(None));
    assert_eq!(scan(b"A:v\tb\tc\td\te\tf\tg\th\ti"), Ok(None));
}

fn control_byte_in_a_block_is_a_header_value_error() {
    assert_eq!(scan(b"A:vb\x00cdefgh\n\n"), Err(Error::HeaderValue));
    assert_eq!(scan(b"A:vbcdefg\x7fh\n\n"), Err(Error::HeaderValue));
    assert_eq!(scan(b"A:vbcd\x1fefgh\n\n"), Err(Error::HeaderValue));
    // A carriage return that no line feed follows.
    assert_eq!(scan(b"A:vbc\rdefgh\n\n"), Err(Error::HeaderValue));
}

fn control_byte_in_the_tail_is_a_header_value_error() {
    assert_eq!(scan(b"A:vbcdefghij\x7fk\n\n"), Err(Error::HeaderValue));
    assert_eq!(scan(b"A:vb\x01\n\n"), Err(Error::HeaderValue));
    assert_eq!(scan(b"A:vbcdefghi\x0b\n\n"), Err(Error::HeaderValue));
}

fn every_byte_value_inside_a_block() {
    // x is the first byte of the eight-byte block "xbcdefgh".
    for x in 0..=255u8 {
        let mut src = vec![b'A', b':', b'v', x];
        src.extend_from_slice(b"bcdefgh\n\n");
        let got = scan(&src);
        if is_value_byte(x) {
            let value = src[2..11].to_vec();
            assert_eq!(got, complete(13, &[("A", &value)]), "x={}", x);
        } else if x == b'\n' {
            // The value ends, and "bcdefgh" is a header name without a colon.
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderValue), "x={}", x);
        }
    }
}

fn every_byte_value_at_the_last_place_of_a_block() {
    // x is the eighth byte of the block "bcdefghx".
    for x in 0..=255u8 {
        let mut src = b"A:vbcdefgh".to_vec();
        src.push(x);
        src.extend_from_slice(b"i\n\n");
        let got = scan(&src);
        if is_value_byte(x) {
            let value = src[2..12].to_vec();
            assert_eq!(got, complete(14, &[("A", &value)]), "x={}", x);
        } else if x == b'\n' {
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderValue), "x={}", x);
        }
    }
}

fn every_byte_value_in_the_tail() {
    // The block "bcdefghi" is all value bytes; x follows it with fewer than
    // eight bytes left.
    for x in 0..=255u8 {
        let mut src = b"A:vbcdefghi".to_vec();
        src.push(x);
        src.extend_from_slice(b"j\n\n");
        let got = scan(&src);
        if is_value_byte(x) {
            let value = src[2..13].to_vec();
            assert_eq!(got, complete(15, &[("A", &value)]), "x={}", x);
        } else if x == b'\n' {
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderValue), "x={}", x);
        }
    }
}

fn tabs_and_spaces_inside_a_value_are_scanned_over() {
    assert_eq!(
        scan(b"A:a\t\t\t\t\t\t\t\tb\n\n"),
        complete(14, &[("A", b"a\t\t\t\t\t\t\t\tb")])
    );
    assert_eq!(
        scan(b"A:a        b\n\n"),
        complete(14, &[("A", b"a        b")])
    );
    assert_eq!(
        scan(b"A:a \t \t \t \t \t \t \t \t \tb\n\n"),
        complete(24, &[("A", b"a \t \t \t \t \t \t \t \t \tb")])
    );
}

fn bytes_from_0x80_up_are_scanned_over() {
    assert_eq!(
        scan(b"A:\x80\x81\x90\xa0\xc3\xa9\xfe\xff\x80\xff\n\n"),
        complete(14, &[("A", b"\x80\x81\x90\xa0\xc3\xa9\xfe\xff\x80\xff")])
    );
    // 0x7e and 0x80 on both sides of DEL, which alone is refused.
    assert_eq!(
        scan(b"A:v~\x80~\x80~\x80~\x80~\n\n"),
        complete(14, &[("A", b"v~\x80~\x80~\x80~\x80~")])
    );
    assert_eq!(scan(b"A:v~\x80~\x7f~\x80~\x80~\n\n"), Err(Error::HeaderValue));
}

fn several_values_scanned_one_after_another() {
    // Each value is scanned from where its header name ended.
    assert_eq!(
        scan(b"Host:example.org\nAccept:*/*\r\nX:y\nUser-Agent:curl/8.5.0\r\n\r\n"),
        complete(
            58,
            &[
                ("Host", b"example.org"),
                ("Accept", b"*/*"),
                ("X", b"y"),
                ("User-Agent", b"curl/8.5.0"),
            ]
        )
    );
    // A bad byte in the second value is found after one good header.
    assert_eq!(
        scan(b"Host:example.org\nAccept:te\x00xt\n\n"),
        Err(Error::HeaderValue)
    );
    // The same buffer parsed again gives the same answer.
    let src = b"A:vbcdefghijk\nB:lmnopqrst\n\n";
    let first = scan(src);
    assert_eq!(
        first,
        complete(27, &[("A", b"vbcdefghijk"), ("B", b"lmnopqrst")])
    );
    assert_eq!(scan(src), first);
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("one_byte_value_has_nothing_to_scan", one_byte_value_has_nothing_to_scan),
        ("value_shorter_than_a_block", value_shorter_than_a_block),
        ("value_ends_at_each_offset_of_the_first_block", value_ends_at_each_offset_of_the_first_block),
        ("value_ends_with_crlf_at_each_offset_of_the_first_block", value_ends_with_crlf_at_each_offset_of_the_first_block),
        ("value_fills_one_block_and_ends_in_the_tail", value_fills_one_block_and_ends_in_the_tail),
        ("long_value_is_finished_after_wider_blocks", long_value_is_finished_after_wider_blocks),
        ("value_running_to_the_end_of_input_is_partial", value_running_to_the_end_of_input_is_partial),
        ("control_byte_in_a_block_is_a_header_value_error", control_byte_in_a_block_is_a_header_value_error),
        ("control_byte_in_the_tail_is_a_header_value_error", control_byte_in_the_tail_is_a_header_value_error),
        ("every_byte_value_inside_a_block", every_byte_value_inside_a_block),
        ("every_byte_value_at_the_last_place_of_a_block", every_byte_value_at_the_last_place_of_a_block),
        ("every_byte_value_in_the_tail", every_byte_value_in_the_tail),
        ("tabs_and_spaces_inside_a_value_are_scanned_over", tabs_and_spaces_inside_a_value_are_scanned_over),
        ("bytes_from_0x80_up_are_scanned_over", bytes_from_0x80_up_are_scanned_over),
        ("several_values_scanned_one_after_another", several_values_scanned_one_after_another),
    ]
}
