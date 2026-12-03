// Header-name scanning of the portable (SWAR) backend, observed through the
// public header parser: the name of a header is the longest run of token
// bytes at the cursor, and the byte that follows it decides what the parser
// reports.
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

// The token class of RFC 7230, written out independently of the crate.
fn is_token(b: u8) -> bool {
    matches!(b,
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9'
        | b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+'
        | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~')
}

fn one_byte_name_has_nothing_to_scan() {
    assert_eq!(scan(b"A:v\n\n"), complete(5, &[("A", b"v")]));
}

fn name_shorter_than_a_block() {
    assert_eq!(scan(b"Ab:v\n\n"), complete(6, &[("Ab", b"v")]));
    assert_eq!(scan(b"Host:a\n\n"), complete(8, &[("Host", b"a")]));
}

fn name_ends_at_each_offset_of_the_first_block() {
    // After the first name byte, between 8 and 15 bytes are left, so the
    // colon sits at offset i of the first eight-byte block.
    for i in 0..8usize {
        let mut name = String::from("A");
        name.push_str(&"b".repeat(i));
        let mut src = name.clone().into_bytes();
        src.extend_from_slice(b":vvvvv\n\n");
        assert_eq!(
            scan(&src),
            complete(src.len(), &[(name.as_str(), b"vvvvv")]),
            "i={}",
            i
        );
    }
}

fn name_fills_one_block_and_ends_in_the_tail() {
    // One full block of eight token bytes, then i more, then the colon.
    for i in 0..8usize {
        let mut name = String::from("Abcdefghi");
        name.push_str(&"jklmnopq"[..i]);
        let mut src = name.clone().into_bytes();
        src.extend_from_slice(b":\n\n");
        assert_eq!(
            scan(&src),
            complete(src.len(), &[(name.as_str(), b"")]),
            "i={}",
            i
        );
    }
}

fn name_of_exactly_one_block_then_colon() {
    assert_eq!(
        scan(b"Abcdefghi:v\n\n"),
        complete(13, &[("Abcdefghi", b"v")])
    );
}

fn long_name_is_finished_after_wider_blocks() {
    // 1 + 16 + 3 name bytes: a wide backend takes sixteen, the portable one
    // the rest; on its own the portable one takes two blocks and a tail.
    assert_eq!(
        scan(b"X-Abcdefghijklmnopqr:v\n\n"),
        complete(24, &[("X-Abcdefghijklmnopqr", b"v")])
    );
    // 1 + 32 + 2 name bytes.
    let name = "Content-Security-Policy-Report-Only";
    assert_eq!(name.len(), 35);
    let mut src = name.as_bytes().to_vec();
    src.extend_from_slice(b":x\n\n");
    assert_eq!(scan(&src), complete(39, &[(name, b"x")]));
}

fn name_running_to_the_end_of_input_is_partial() {
    // The scan stops at the end of the buffer, and nothing follows it.
    assert_eq!(scan(b"A"), Ok(None));
    assert_eq!(scan(b"Ab"), Ok(None));
    assert_eq!(scan(b"Abcdefgh"), Ok(None));
    assert_eq!(scan(b"Abcdefghi"), Ok(None));
    assert_eq!(scan(b"Abcdefghij"), Ok(None));
    assert_eq!(scan(b"Abcdefghijklmnop"), Ok(None));
    assert_eq!(scan(b"Abcdefghijklmnopq"), Ok(None));
    assert_eq!(scan(b"Abcdefghijklmnopqrstuvw"), Ok(None));
}

fn non_token_byte_in_a_block_is_a_header_name_error() {
    assert_eq!(scan(b"Ab cdefgh:v\n\n"), Err(Error::HeaderName));
    assert_eq!(scan(b"Abcdefg\x00h:v\n\n"), Err(Error::HeaderName));
    assert_eq!(scan(b"Abcdefgh(:v\n\n"), Err(Error::HeaderName));
    assert_eq!(scan(b"Ab\xffcdefgh:v\n\n"), Err(Error::HeaderName));
}

fn non_token_byte_in_the_tail_is_a_header_name_error() {
    assert_eq!(scan(b"Abcdefghij k:v\n\n"), Err(Error::HeaderName));
    assert_eq!(scan(b"Ab@:v\n\n"), Err(Error::HeaderName));
    assert_eq!(scan(b"Ab\n"), Err(Error::HeaderName));
}

fn every_byte_value_inside_a_block() {
    // x is the first byte of the eight-byte block "xbcdefgh".
    for x in 0..=255u8 {
        let mut src = vec![b'A', x];
        src.extend_from_slice(b"bcdefgh:v\n\n");
        let got = scan(&src);
        if is_token(x) {
            let name = String::from_utf8(src[..9].to_vec()).unwrap();
            assert_eq!(got, complete(13, &[(name.as_str(), b"v")]), "x={}", x);
        } else if x == b':' {
            assert_eq!(got, complete(13, &[("A", b"bcdefgh:v")]), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        }
    }
}

fn every_byte_value_at_the_last_place_of_a_block() {
    // x is the eighth byte of the block "bcdefghx".
    for x in 0..=255u8 {
        let mut src = b"Abcdefgh".to_vec();
        src.push(x);
        src.extend_from_slice(b":v\n\n");
        let got = scan(&src);
        if is_token(x) {
            let name = String::from_utf8(src[..9].to_vec()).unwrap();
            assert_eq!(got, complete(13, &[(name.as_str(), b"v")]), "x={}", x);
        } else if x == b':' {
            assert_eq!(got, complete(13, &[("Abcdefgh", b":v")]), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        }
    }
}

fn every_byte_value_in_the_tail() {
    // The block "bcdefghi" is all token bytes; x follows it with fewer than
    // eight bytes left.
    for x in 0..=255u8 {
        let mut src = b"Abcdefghi".to_vec();
        src.push(x);
        src.extend_from_slice(b"j:v\n\n");
        let got = scan(&src);
        if is_token(x) {
            let name = String::from_utf8(src[..11].to_vec()).unwrap();
            assert_eq!(got, complete(15, &[(name.as_str(), b"v")]), "x={}", x);
        } else if x == b':' {
            assert_eq!(got, complete(15, &[("Abcdefghi", b"j:v")]), "x={}", x);
        } else {
            assert_eq!(got, Err(Error::HeaderName), "x={}", x);
        }
    }
}

fn all_token_punctuation_is_scanned_over() {
    assert_eq!(
        scan(b"a!#$%&'*+-.^_`|~0189AZz:v\n\n"),
        complete(27, &[("a!#$%&'*+-.^_`|~0189AZz", b"v")])
    );
    assert_eq!(
        scan(b"!#$%&'*+:\n\n"),
        complete(11, &[("!#$%&'*+", b"")])
    );
}

fn several_names_scanned_one_after_another() {
    // Each name is scanned from where the line before it ended.
    assert_eq!(
        scan(b"Host:a\nAccept-Encoding:gzip\nX:y\nEtag:z\n\n"),
        complete(
            40,
            &[
                ("Host", b"a"),
                ("Accept-Encoding", b"gzip"),
                ("X", b"y"),
                ("Etag", b"z"),
            ]
        )
    );
    // A bad byte in the third name is found after two good headers.
    assert_eq!(
        scan(b"Host:a\nAccept:b\nX-Bad Name:c\n\n"),
        Err(Error::HeaderName)
    );
    // The same buffer parsed again gives the same answer.
    let src = b"Abcdefghijk:v\nLmnopqrst:w\n\n";
    let first = scan(src);
    assert_eq!(
        first,
        complete(27, &[("Abcdefghijk", b"v"), ("Lmnopqrst", b"w")])
    );
    assert_eq!(scan(src), first);
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("one_byte_name_has_nothing_to_scan", one_byte_name_has_nothing_to_scan),
        ("name_shorter_than_a_block", name_shorter_than_a_block),
        ("name_ends_at_each_offset_of_the_first_block", name_ends_at_each_offset_of_the_first_block),
        ("name_fills_one_block_and_ends_in_the_tail", name_fills_one_block_and_ends_in_the_tail),
        ("name_of_exactly_one_block_then_colon", name_of_exactly_one_block_then_colon),
        ("long_name_is_finished_after_wider_blocks", long_name_is_finished_after_wider_blocks),
        ("name_running_to_the_end_of_input_is_partial", name_running_to_the_end_of_input_is_partial),
        ("non_token_byte_in_a_block_is_a_header_name_error", non_token_byte_in_a_block_is_a_header_name_error),
        ("non_token_byte_in_the_tail_is_a_header_name_error", non_token_byte_in_the_tail_is_a_header_name_error),
        ("every_byte_value_inside_a_block", every_byte_value_inside_a_block),
        ("every_byte_value_at_the_last_place_of_a_block", every_byte_value_at_the_last_place_of_a_block),
        ("every_byte_value_in_the_tail", every_byte_value_in_the_tail),
        ("all_token_punctuation_is_scanned_over", all_token_punctuation_is_scanned_over),
        ("several_names_scanned_one_after_another", several_names_scanned_one_after_another),
    ]
}
