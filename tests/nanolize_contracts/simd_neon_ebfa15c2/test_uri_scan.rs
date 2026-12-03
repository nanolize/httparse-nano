// URI scanning of the vectored backend, observed through httparse::Request::parse.
//
// A request target is scanned sixteen bytes at a time while sixteen are left and the
// rest is handed to the portable scan, so every case places the interesting byte at
// each offset of the first block, of the second block and of the tail.

use httparse::{Error, Request, Status, EMPTY_HEADER};

const TAIL: &[u8] = b" HTTP/1.1\r\n\r\n";

/// What one parse of a request showed: the result, the method, the path and the version.
type Shown = (
    httparse::Result<usize>,
    Option<String>,
    Option<String>,
    Option<u8>,
);

fn parse(buf: &[u8]) -> Shown {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    let result = req.parse(buf);
    (
        result,
        req.method.map(|m| m.to_string()),
        req.path.map(|p| p.to_string()),
        req.version,
    )
}

fn request(uri: &[u8]) -> Vec<u8> {
    let mut buf = b"GET ".to_vec();
    buf.extend_from_slice(uri);
    buf.extend_from_slice(TAIL);
    buf
}

/// The bytes a request target may hold: '!' and above, without DEL.
fn uri_byte(b: u8) -> bool {
    b >= 0x21 && b != 0x7f
}

/// A target of `len` bytes that starts with '/' and then walks the printable ASCII range.
fn printable_uri(len: usize) -> Vec<u8> {
    let mut uri = Vec::with_capacity(len);
    for i in 0..len {
        if i == 0 {
            uri.push(b'/');
        } else {
            uri.push(0x21 + ((i * 7) % 94) as u8);
        }
    }
    uri
}

fn every_byte_at_every_offset() {
    let mut complete = 0usize;
    let mut token = 0usize;
    let mut version = 0usize;
    for pre in 1..=40usize {
        for &post in &[1usize, 17] {
            for b in 0..=255u8 {
                let mut uri = vec![b'/'];
                uri.extend(std::iter::repeat(b'a').take(pre - 1));
                uri.push(b);
                uri.extend(std::iter::repeat(b'a').take(post));
                let buf = request(&uri);
                let shown = parse(&buf);
                let get = Some("GET".to_string());
                let expected: Shown = if b == b' ' {
                    // The target ends at the space, and what follows is no HTTP version.
                    let head = String::from_utf8(uri[..pre].to_vec()).unwrap();
                    version += 1;
                    (Err(Error::Version), get, Some(head), None)
                } else if !uri_byte(b) || b >= 0x80 {
                    // A control byte or DEL stops the scan in front of a byte that is no
                    // space; a lone byte above 0x7f is scanned and is no UTF-8.
                    token += 1;
                    (Err(Error::Token), get, None, None)
                } else {
                    complete += 1;
                    (
                        Ok(Status::Complete(buf.len())),
                        get,
                        Some(String::from_utf8(uri.clone()).unwrap()),
                        Some(1),
                    )
                };
                assert_eq!(shown, expected, "byte {:#04x} pre {} post {}", b, pre, post);
            }
        }
    }
    assert_eq!(complete, 80 * 94);
    assert_eq!(version, 80);
    assert_eq!(token, 80 * 161);
}

fn length_sweep_returns_exact_path() {
    for len in 1..=120usize {
        let uri = printable_uri(len);
        let buf = request(&uri);
        let shown = parse(&buf);
        assert_eq!(
            shown,
            (
                Ok(Status::Complete(buf.len())),
                Some("GET".to_string()),
                Some(String::from_utf8(uri).unwrap()),
                Some(1),
            ),
            "length {}",
            len
        );
    }
}

fn length_sweep_with_headers_behind() {
    for len in 1..=70usize {
        let uri = printable_uri(len);
        let mut buf = b"POST ".to_vec();
        buf.extend_from_slice(&uri);
        buf.extend_from_slice(b" HTTP/1.0\r\nHost: example.org\r\nAccept: */*\r\n\r\nbody");
        let mut headers = [EMPTY_HEADER; 4];
        let mut req = Request::new(&mut headers);
        let result = req.parse(&buf);
        assert_eq!(result, Ok(Status::Complete(buf.len() - 4)), "length {}", len);
        assert_eq!(req.method, Some("POST"));
        assert_eq!(req.path, Some(std::str::from_utf8(&uri).unwrap()));
        assert_eq!(req.version, Some(0));
        assert_eq!(req.headers.len(), 2);
        assert_eq!(req.headers[0].name, "Host");
        assert_eq!(req.headers[0].value, b"example.org");
        assert_eq!(req.headers[1].name, "Accept");
        assert_eq!(req.headers[1].value, b"*/*");
    }
}

fn boundary_bytes_of_the_accepted_range() {
    // 0x20 ends the target, 0x21 is its smallest byte, 0x7e its largest ASCII byte and
    // 0x7f is refused, at an offset inside a full block and at one in the tail.
    for &pre in &[5usize, 21, 37] {
        let lead = "a".repeat(pre - 1);
        let with = |b: u8| {
            let mut uri = format!("/{}", lead).into_bytes();
            uri.push(b);
            uri.extend_from_slice(b"zz");
            request(&uri)
        };
        let get = Some("GET".to_string());

        let buf = with(0x21);
        assert_eq!(
            parse(&buf),
            (Ok(Status::Complete(buf.len())), get.clone(), Some(format!("/{}!zz", lead)), Some(1))
        );
        let buf = with(0x7e);
        assert_eq!(
            parse(&buf),
            (Ok(Status::Complete(buf.len())), get.clone(), Some(format!("/{}~zz", lead)), Some(1))
        );
        assert_eq!(parse(&with(0x7f)), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(parse(&with(0x1f)), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(parse(&with(0x00)), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(parse(&with(b'\t')), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(parse(&with(b'\r')), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(parse(&with(b'\n')), (Err(Error::Token), get.clone(), None, None));
        assert_eq!(
            parse(&with(0x20)),
            (Err(Error::Version), get.clone(), Some(format!("/{}", lead)), None)
        );
    }
}

fn first_stopping_byte_decides() {
    let get = Some("GET".to_string());
    for shift in 0..=36usize {
        let lead = "a".repeat(shift);
        // A NUL in front of a space: the scan stops at the NUL, which is no space.
        let buf = request(format!("/{}b\0cd ef", lead).as_bytes());
        assert_eq!(parse(&buf), (Err(Error::Token), get.clone(), None, None), "shift {}", shift);
        // A space in front of a NUL: the target ends at the space.
        let buf = request(format!("/{}b cd\0ef", lead).as_bytes());
        assert_eq!(
            parse(&buf),
            (Err(Error::Version), get.clone(), Some(format!("/{}b", lead)), None),
            "shift {}",
            shift
        );
        // DEL in front of a space, and a space in front of DEL.
        let buf = request(format!("/{}b\x7fcd ef", lead).as_bytes());
        assert_eq!(parse(&buf), (Err(Error::Token), get.clone(), None, None), "shift {}", shift);
        let buf = request(format!("/{}b cd\x7fef", lead).as_bytes());
        assert_eq!(
            parse(&buf),
            (Err(Error::Version), get.clone(), Some(format!("/{}b", lead)), None),
            "shift {}",
            shift
        );
    }
}

fn multibyte_utf8_is_scanned_through() {
    // Two, three and four byte sequences, with the smallest and the largest code point
    // of each length, moved over every offset of two blocks.
    let wide = "\u{80}\u{e9}\u{7ff}\u{800}\u{4e2d}\u{ffff}\u{10000}\u{1f600}\u{10ffff}";
    for shift in 0..=40usize {
        let uri = format!("/{}{}{}", "a".repeat(shift), wide, "b".repeat(5));
        let buf = request(uri.as_bytes());
        assert_eq!(
            parse(&buf),
            (Ok(Status::Complete(buf.len())), Some("GET".to_string()), Some(uri.clone()), Some(1)),
            "shift {}",
            shift
        );
    }
    // A target of high bytes only, longer than three blocks.
    let uri = "\u{e9}".repeat(27);
    assert_eq!(uri.len(), 54);
    let buf = request(uri.as_bytes());
    assert_eq!(
        parse(&buf),
        (Ok(Status::Complete(buf.len())), Some("GET".to_string()), Some(uri), Some(1))
    );
}

fn invalid_utf8_is_a_token_error() {
    let get = Some("GET".to_string());
    for shift in 0..=36usize {
        let lead = "a".repeat(shift);
        let cases: [&[u8]; 5] = [
            b"\xff",         // never a UTF-8 byte
            b"\xc3",         // a lead byte without its continuation
            b"\xa9",         // a continuation without its lead
            b"\xe4\xb8",     // a three byte sequence cut short
            b"\xc0\xaf",     // an overlong encoding
        ];
        for bad in cases.iter() {
            let mut uri = format!("/{}", lead).into_bytes();
            uri.extend_from_slice(bad);
            uri.extend_from_slice(b"tail");
            let buf = request(&uri);
            assert_eq!(
                parse(&buf),
                (Err(Error::Token), get.clone(), None, None),
                "shift {} bytes {:?}",
                shift,
                bad
            );
        }
    }
}

fn empty_target_is_a_token_error() {
    let get = Some("GET".to_string());
    // Fewer than sixteen bytes behind the method, and more than sixteen.
    assert_eq!(parse(b"GET  HTTP/1.1\r\n\r\n"), (Err(Error::Token), get.clone(), None, None));
    assert_eq!(
        parse(b"GET  HTTP/1.1\r\nHost: example.org\r\nAccept: */*\r\n\r\n"),
        (Err(Error::Token), get.clone(), None, None)
    );
    // The smallest target there is, one byte.
    assert_eq!(
        parse(b"GET / HTTP/1.1\r\n\r\n"),
        (Ok(Status::Complete(18)), get.clone(), Some("/".to_string()), Some(1))
    );
    assert_eq!(
        parse(b"GET * HTTP/1.1\r\nHost: example.org\r\nAccept: */*\r\n\r\n"),
        (Ok(Status::Complete(50)), get, Some("*".to_string()), Some(1))
    );
}

fn every_prefix_is_partial() {
    for len in [1usize, 15, 16, 17, 31, 32, 33, 50].iter().copied() {
        let uri = printable_uri(len);
        let buf = request(&uri);
        let space = 4 + len; // the index of the space behind the target
        for cut in 0..buf.len() {
            let shown = parse(&buf[..cut]);
            assert_eq!(shown.0, Ok(Status::Partial), "length {} cut {}", len, cut);
            // The path is known once the space behind it was seen, and not before.
            let path = if cut > space {
                Some(String::from_utf8(uri.clone()).unwrap())
            } else {
                None
            };
            assert_eq!(shown.2, path, "length {} cut {}", len, cut);
        }
        assert_eq!(parse(&buf).0, Ok(Status::Complete(buf.len())));
    }
}

fn scan_ends_where_the_slice_ends() {
    // The bytes behind the slice would change the result if the scan read them.
    for len in 1..=70usize {
        let mut backing = b"GET /".to_vec();
        backing.extend(std::iter::repeat(b'a').take(len - 1));
        let end = backing.len();
        backing.extend_from_slice(b"\0\x7f\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        let get = Some("GET".to_string());
        assert_eq!(parse(&backing[..end]), (Ok(Status::Partial), get.clone(), None, None), "length {}", len);
        assert_eq!(parse(&backing[..end + 1]), (Err(Error::Token), get.clone(), None, None), "length {}", len);
        assert_eq!(parse(&backing), (Err(Error::Token), get, None, None), "length {}", len);

        let mut backing = b"GET /".to_vec();
        backing.extend(std::iter::repeat(b'a').take(len - 1));
        let end = backing.len();
        backing.extend_from_slice(b" HTTP/1.1\r\n\r\n");
        let shown = parse(&backing[..end]);
        assert_eq!(shown, (Ok(Status::Partial), Some("GET".to_string()), None, None), "length {}", len);
    }
}

fn one_request_parsed_again_after_a_failure() {
    let bad = request(b"/aaaaaaaaaaaaaaaaaaaaaaaa\x7fbbbb");
    let cut = request(b"/cccccccccccccccccccccccccccccccccc");
    let good = request(b"/dddddddddddddddddddddddd?e=f&g=h#i");
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);

    assert_eq!(req.parse(&bad), Err(Error::Token));
    assert_eq!(req.path, None);
    assert_eq!(req.headers.len(), 2);

    assert_eq!(req.parse(&cut[..30]), Ok(Status::Partial));
    assert_eq!(req.path, None);
    assert_eq!(req.headers.len(), 2);

    assert_eq!(req.parse(&good), Ok(Status::Complete(good.len())));
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/dddddddddddddddddddddddd?e=f&g=h#i"));
    assert_eq!(req.version, Some(1));
    assert_eq!(req.headers.len(), 0);

    // The same buffer once more gives the same result.
    let mut headers = [EMPTY_HEADER; 2];
    let mut again = Request::new(&mut headers);
    assert_eq!(again.parse(&good), Ok(Status::Complete(good.len())));
    assert_eq!(again.path, Some("/dddddddddddddddddddddddd?e=f&g=h#i"));
    assert_eq!(again.parse(&good), Ok(Status::Complete(good.len())));
    assert_eq!(again.path, Some("/dddddddddddddddddddddddd?e=f&g=h#i"));
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("uri_every_byte_at_every_offset", every_byte_at_every_offset),
        ("uri_length_sweep_returns_exact_path", length_sweep_returns_exact_path),
        ("uri_length_sweep_with_headers_behind", length_sweep_with_headers_behind),
        ("uri_boundary_bytes_of_the_accepted_range", boundary_bytes_of_the_accepted_range),
        ("uri_first_stopping_byte_decides", first_stopping_byte_decides),
        ("uri_multibyte_utf8_is_scanned_through", multibyte_utf8_is_scanned_through),
        ("uri_invalid_utf8_is_a_token_error", invalid_utf8_is_a_token_error),
        ("uri_empty_target_is_a_token_error", empty_target_is_a_token_error),
        ("uri_every_prefix_is_partial", every_prefix_is_partial),
        ("uri_scan_ends_where_the_slice_ends", scan_ends_where_the_slice_ends),
        ("uri_one_request_parsed_again_after_a_failure", one_request_parsed_again_after_a_failure),
    ]
}
