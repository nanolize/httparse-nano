// URI scanning of the portable (SWAR) backend, observed through the public
// request parser: the request target runs over 0x21..=0x7e and 0x80..=0xff
// and stops at the first other byte, which must be a space.
use httparse::{Error, Request, Status, EMPTY_HEADER};

// What a parse of `src` reports: the result (Ok(None) stands for
// Status::Partial) and the path the request holds afterwards.
fn scan(src: &[u8]) -> (Result<Option<usize>, Error>, Option<String>) {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    let result = match req.parse(src) {
        Ok(Status::Complete(used)) => Ok(Some(used)),
        Ok(Status::Partial) => Ok(None),
        Err(e) => Err(e),
    };
    (result, req.path.map(|p| p.to_string()))
}

fn path(p: &str) -> Option<String> {
    Some(p.to_string())
}

fn uri_shorter_than_a_block() {
    // Fewer than eight bytes are left when the target is scanned.
    assert_eq!(scan(b"GET / H"), (Ok(None), path("/")));
    assert_eq!(scan(b"GET /ab H"), (Ok(None), path("/ab")));
    assert_eq!(scan(b"GET /abcd "), (Ok(None), path("/abcd")));
}

fn uri_in_a_complete_request() {
    assert_eq!(scan(b"GET / HTTP/1.1\r\n\r\n"), (Ok(Some(18)), path("/")));
    assert_eq!(scan(b"GET /a HTTP/1.0\n\n"), (Ok(Some(17)), path("/a")));
    assert_eq!(
        scan(b"POST /abcdefghij HTTP/1.1\r\nHost:a\r\n\r\n"),
        (Ok(Some(37)), path("/abcdefghij"))
    );
}

fn uri_ends_at_each_offset_of_the_first_block() {
    // Between 9 and 15 bytes are left, and the space sits at offset n of the
    // first eight-byte block.
    for n in 1..8usize {
        let uri = &"/abcdefg"[..n];
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(uri.as_bytes());
        src.extend_from_slice(b" HTTP/1.");
        assert_eq!(scan(&src), (Ok(None), path(uri)), "n={}", n);
    }
}

fn empty_uri_is_a_token_error() {
    // The scan does not move: the space is the first byte.
    assert_eq!(scan(b"GET  HTTP/1.1\r\n\r\n"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET  H"), (Err(Error::Token), None));
}

fn uri_fills_one_block_and_ends_in_the_tail() {
    // One full block of eight bytes, then i more, then the space.
    for i in 0..8usize {
        let uri = &"/abcdefghijklmno"[..8 + i];
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(uri.as_bytes());
        src.extend_from_slice(b" H");
        assert_eq!(scan(&src), (Ok(None), path(uri)), "i={}", i);
    }
}

fn long_uri_is_finished_after_wider_blocks() {
    // 16 + 2 bytes, then 32 + 2: a wide backend takes the full blocks and the
    // portable one the rest; on its own the portable one takes it all.
    assert_eq!(
        scan(b"GET /abcdefghijklmnopq HTTP/1.1\r\n\r\n"),
        (Ok(Some(35)), path("/abcdefghijklmnopq"))
    );
    assert_eq!(
        scan(b"GET /index.html?a=1&b=22&c=333&d=44444 HTTP/1.1\r\n\r\n"),
        (Ok(Some(51)), path("/index.html?a=1&b=22&c=333&d=44444"))
    );
}

fn uri_running_to_the_end_of_input_is_partial() {
    // The scan stops at the end of the buffer; no path is reported yet.
    assert_eq!(scan(b"GET /"), (Ok(None), None));
    assert_eq!(scan(b"GET /abc"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefg"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefgh"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefghijkl"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefghijklmno"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefghijklmnop"), (Ok(None), None));
    assert_eq!(scan(b"GET /abcdefghijklmnopqrstuvw"), (Ok(None), None));
}

fn byte_outside_the_class_in_a_block_is_a_token_error() {
    assert_eq!(scan(b"GET /ab\x00cdefg H"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET /abcdef\x7fg H"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET /ab\tcdefg H"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET /ab\ncdefg H"), (Err(Error::Token), None));
}

fn byte_outside_the_class_in_the_tail_is_a_token_error() {
    assert_eq!(scan(b"GET /abcdefghi\x7fj H"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET /ab\r\n"), (Err(Error::Token), None));
    assert_eq!(scan(b"GET /abcdefghi\x1f H"), (Err(Error::Token), None));
}

fn every_ascii_byte_inside_a_block() {
    // x is the second byte of the eight-byte block "/xbcdefg".
    for x in 0..=127u8 {
        let mut src = b"GET /".to_vec();
        src.push(x);
        src.extend_from_slice(b"bcdefgh H");
        let got = scan(&src);
        if (0x21..=0x7e).contains(&x) {
            let uri = String::from_utf8(src[4..13].to_vec()).unwrap();
            assert_eq!(got, (Ok(None), Some(uri)), "x={}", x);
        } else if x == b' ' {
            // The target ends, and "bcdefgh " is no HTTP version.
            assert_eq!(got, (Err(Error::Version), path("/")), "x={}", x);
        } else {
            assert_eq!(got, (Err(Error::Token), None), "x={}", x);
        }
    }
}

fn every_ascii_byte_at_the_last_place_of_a_block() {
    // x is the eighth byte of the block "/bcdefgx".
    for x in 0..=127u8 {
        let mut src = b"GET /bcdefg".to_vec();
        src.push(x);
        src.extend_from_slice(b"h H");
        let got = scan(&src);
        if (0x21..=0x7e).contains(&x) {
            let uri = String::from_utf8(src[4..13].to_vec()).unwrap();
            assert_eq!(got, (Ok(None), Some(uri)), "x={}", x);
        } else if x == b' ' {
            assert_eq!(got, (Err(Error::Version), path("/bcdefg")), "x={}", x);
        } else {
            assert_eq!(got, (Err(Error::Token), None), "x={}", x);
        }
    }
}

fn every_ascii_byte_in_the_tail() {
    // The block "/bcdefgh" is all URI bytes; x follows it with fewer than
    // eight bytes left.
    for x in 0..=127u8 {
        let mut src = b"GET /bcdefgh".to_vec();
        src.push(x);
        src.extend_from_slice(b"i H");
        let got = scan(&src);
        if (0x21..=0x7e).contains(&x) {
            let uri = String::from_utf8(src[4..14].to_vec()).unwrap();
            assert_eq!(got, (Ok(None), Some(uri)), "x={}", x);
        } else if x == b' ' {
            assert_eq!(got, (Err(Error::Version), path("/bcdefgh")), "x={}", x);
        } else {
            assert_eq!(got, (Err(Error::Token), None), "x={}", x);
        }
    }
}

fn utf8_bytes_from_0x80_up_are_scanned_over() {
    // The lowest and the highest encoding of each length above one byte.
    for ch in [
        '\u{80}', '\u{e9}', '\u{7ff}', '\u{800}', '\u{20ac}', '\u{ffff}', '\u{10000}',
        '\u{10ffff}',
    ] {
        // In the tail: fewer than eight bytes are left.
        let short = format!("/{}", ch);
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(short.as_bytes());
        src.extend_from_slice(b" H");
        assert_eq!(scan(&src), (Ok(None), Some(short)), "ch={:?}", ch);

        // In a block, with ASCII on both sides.
        let long = format!("/ab{}cdefghi", ch);
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(long.as_bytes());
        src.extend_from_slice(b" H");
        assert_eq!(scan(&src), (Ok(None), Some(long)), "ch={:?}", ch);
    }
    // A block of nothing but bytes from 0x80 up.
    assert_eq!(
        scan("GET /\u{e9}\u{e9}\u{e9}\u{e9}\u{ff} H".as_bytes()),
        (Ok(None), path("/\u{e9}\u{e9}\u{e9}\u{e9}\u{ff}"))
    );
}

fn tilde_and_0x80_pass_where_del_between_them_does_not() {
    assert_eq!(
        scan("GET /~~~~~~~~~\u{80} H".as_bytes()),
        (Ok(None), path("/~~~~~~~~~\u{80}"))
    );
    assert_eq!(scan(b"GET /~~~\x7f~~~~~ H"), (Err(Error::Token), None));
    // 0x21 passes where 0x20 ends the target.
    assert_eq!(scan(b"GET !!!!!!!!!! H"), (Ok(None), path("!!!!!!!!!!")));
    assert_eq!(
        scan(b"GET !!! !!!!!!! H"),
        (Err(Error::Version), path("!!!"))
    );
}

fn same_buffer_parsed_twice_gives_the_same_answer() {
    let src = b"GET /abcdefghijk HTTP/1.1\r\n\r\n";
    let first = scan(src);
    assert_eq!(first, (Ok(Some(29)), path("/abcdefghijk")));
    assert_eq!(scan(src), first);
    // A longer prefix of the same request, as a caller that reads more sees it.
    assert_eq!(scan(&src[..9]), (Ok(None), None));
    assert_eq!(scan(&src[..16]), (Ok(None), None));
    assert_eq!(scan(&src[..17]), (Ok(None), path("/abcdefghijk")));
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("uri_shorter_than_a_block", uri_shorter_than_a_block),
        ("uri_in_a_complete_request", uri_in_a_complete_request),
        ("uri_ends_at_each_offset_of_the_first_block", uri_ends_at_each_offset_of_the_first_block),
        ("empty_uri_is_a_token_error", empty_uri_is_a_token_error),
        ("uri_fills_one_block_and_ends_in_the_tail", uri_fills_one_block_and_ends_in_the_tail),
        ("long_uri_is_finished_after_wider_blocks", long_uri_is_finished_after_wider_blocks),
        ("uri_running_to_the_end_of_input_is_partial", uri_running_to_the_end_of_input_is_partial),
        ("byte_outside_the_class_in_a_block_is_a_token_error", byte_outside_the_class_in_a_block_is_a_token_error),
        ("byte_outside_the_class_in_the_tail_is_a_token_error", byte_outside_the_class_in_the_tail_is_a_token_error),
        ("every_ascii_byte_inside_a_block", every_ascii_byte_inside_a_block),
        ("every_ascii_byte_at_the_last_place_of_a_block", every_ascii_byte_at_the_last_place_of_a_block),
        ("every_ascii_byte_in_the_tail", every_ascii_byte_in_the_tail),
        ("utf8_bytes_from_0x80_up_are_scanned_over", utf8_bytes_from_0x80_up_are_scanned_over),
        ("tilde_and_0x80_pass_where_del_between_them_does_not", tilde_and_0x80_pass_where_del_between_them_does_not),
        ("same_buffer_parsed_twice_gives_the_same_answer", same_buffer_parsed_twice_gives_the_same_answer),
    ]
}
