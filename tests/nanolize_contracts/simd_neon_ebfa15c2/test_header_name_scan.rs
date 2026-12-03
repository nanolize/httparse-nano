// Header-name scanning of the vectored backend, observed through httparse::parse_headers,
// httparse::Request::parse and httparse::ParserConfig::parse_response.
//
// A header name is scanned sixteen bytes at a time while sixteen are left and the rest
// is handed to the portable scan, so the cases place the interesting byte at each offset
// of the first block, of the second block and of the tail.

use httparse::{parse_headers, Error, Header, ParserConfig, Request, Response, Status, EMPTY_HEADER};

/// The 77 bytes a header name may hold.
const TOKEN_BYTES: &[u8] =
    b"!#$%&'*+-.^_`|~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn token_byte(b: u8) -> bool {
    TOKEN_BYTES.contains(&b)
}

/// A name of `len` bytes that walks the token bytes, from the `start`-th on.
fn token_name(len: usize, start: usize) -> String {
    (0..len)
        .map(|i| TOKEN_BYTES[(start + i * 5) % TOKEN_BYTES.len()] as char)
        .collect()
}

fn every_byte_at_every_offset() {
    let mut accepted = 0usize;
    let mut colons = 0usize;
    let mut refused = 0usize;
    for pre in 1..=40usize {
        for &post in &[1usize, 17] {
            for b in 0..=255u8 {
                // The first byte of a name is checked before the scan starts, so the
                // byte under test stands at offset pre - 1 of what is scanned.
                let mut name = vec![b'N'];
                name.extend(std::iter::repeat(b'a').take(pre - 1));
                name.push(b);
                name.extend(std::iter::repeat(b'a').take(post));
                let mut buf = name.clone();
                buf.extend_from_slice(b": v\r\n\r\n");

                let mut headers = [EMPTY_HEADER; 2];
                let shown = parse_headers(&buf, &mut headers);
                if token_byte(b) {
                    accepted += 1;
                    let expected = [Header {
                        name: std::str::from_utf8(&name).unwrap(),
                        value: b"v",
                    }];
                    assert_eq!(
                        shown,
                        Ok(Status::Complete((buf.len(), &expected[..]))),
                        "byte {:#04x} pre {} post {}",
                        b,
                        pre,
                        post
                    );
                } else if b == b':' {
                    // The name ends at the first colon; the rest of the line is the value.
                    colons += 1;
                    let mut value = vec![b'a'; post];
                    value.extend_from_slice(b": v");
                    let expected = [Header {
                        name: std::str::from_utf8(&name[..pre]).unwrap(),
                        value: &value,
                    }];
                    assert_eq!(
                        shown,
                        Ok(Status::Complete((buf.len(), &expected[..]))),
                        "colon pre {} post {}",
                        pre,
                        post
                    );
                } else {
                    refused += 1;
                    assert_eq!(
                        shown,
                        Err(Error::HeaderName),
                        "byte {:#04x} pre {} post {}",
                        b,
                        pre,
                        post
                    );
                }
            }
        }
    }
    assert_eq!(accepted, 80 * 77);
    assert_eq!(colons, 80);
    assert_eq!(refused, 80 * 178);
}

fn length_sweep_returns_exact_name() {
    for len in 1..=120usize {
        let name = token_name(len, len);
        let buf = format!("{}: value\r\nB: c\r\n\r\nrest", name).into_bytes();
        let mut headers = [EMPTY_HEADER; 4];
        let shown = parse_headers(&buf, &mut headers);
        let expected = [
            Header { name: &name, value: b"value" },
            Header { name: "B", value: b"c" },
        ];
        assert_eq!(
            shown,
            Ok(Status::Complete((buf.len() - 4, &expected[..]))),
            "length {}",
            len
        );
    }
}

fn length_sweep_without_space_and_with_lf() {
    // No space behind the colon and a bare line feed: the bytes behind the name in its
    // block are other stopping bytes, and the first one decides.
    for len in 1..=70usize {
        let name = token_name(len, 3 * len);
        let buf = format!("{}:x\n{}:y\n\n", name, name).into_bytes();
        let mut headers = [EMPTY_HEADER; 4];
        let shown = parse_headers(&buf, &mut headers);
        let expected = [
            Header { name: &name, value: b"x" },
            Header { name: &name, value: b"y" },
        ];
        assert_eq!(shown, Ok(Status::Complete((buf.len(), &expected[..]))), "length {}", len);
    }
}

fn all_token_bytes_in_one_name() {
    let name = std::str::from_utf8(TOKEN_BYTES).unwrap();
    assert_eq!(name.len(), 77);
    let buf = format!("{}: 1\r\n\r\n", name).into_bytes();
    let mut headers = [EMPTY_HEADER; 1];
    let expected = [Header { name, value: b"1" }];
    assert_eq!(
        parse_headers(&buf, &mut headers),
        Ok(Status::Complete((buf.len(), &expected[..])))
    );
}

fn neighbours_of_the_token_ranges_are_refused() {
    // The bytes directly beside the ranges of digits and letters, and the separators,
    // at an offset inside the first block, inside the second and in the tail.
    let outside: &[u8] = b"/:;@[\\]{}\"(),<=>? \t\x00\x7f\x80\xb0\xc1\xe1\xff";
    for &pre in &[3usize, 19, 35] {
        for &b in outside {
            let mut buf = vec![b'a'; pre];
            buf.push(b);
            buf.extend_from_slice(b"bbb= v\r\n\r\n");
            let mut headers = [EMPTY_HEADER; 1];
            let shown = parse_headers(&buf, &mut headers);
            if b == b':' {
                let name = "a".repeat(pre);
                let expected = [Header { name: &name, value: b"bbb= v" }];
                assert_eq!(shown, Ok(Status::Complete((buf.len(), &expected[..]))), "pre {}", pre);
            } else {
                assert_eq!(shown, Err(Error::HeaderName), "byte {:#04x} pre {}", b, pre);
            }
        }
        for &b in b"09AZaz".iter() {
            let mut buf = vec![b'a'; pre];
            buf.push(b);
            buf.extend_from_slice(b"bbb: v\r\n\r\n");
            let mut headers = [EMPTY_HEADER; 1];
            let name = format!("{}{}bbb", "a".repeat(pre), b as char);
            let expected = [Header { name: &name, value: b"v" }];
            assert_eq!(
                parse_headers(&buf, &mut headers),
                Ok(Status::Complete((buf.len(), &expected[..]))),
                "byte {:#04x} pre {}",
                b,
                pre
            );
        }
    }
}

fn name_ends_at_the_first_colon() {
    for shift in 0..=36usize {
        let lead = "a".repeat(shift);
        let buf = format!("{}bcde:fghi:jk: v\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 1];
        let name = format!("{}bcde", lead);
        let expected = [Header { name: &name, value: b"fghi:jk: v" }];
        assert_eq!(
            parse_headers(&buf, &mut headers),
            Ok(Status::Complete((buf.len(), &expected[..]))),
            "shift {}",
            shift
        );
        // A refused byte in front of the colon decides, although a colon follows.
        let buf = format!("{}bc de:fghi: v\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderName), "shift {}", shift);
    }
}

fn every_prefix_of_a_name_is_partial() {
    // The bytes behind the slice would change the result if the scan read them.
    for len in 1..=70usize {
        let mut backing = vec![b'h'; len];
        backing.extend_from_slice(b"\0 \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing[..len], &mut headers), Ok(Status::Partial), "length {}", len);
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing[..len + 1], &mut headers), Err(Error::HeaderName), "length {}", len);
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing, &mut headers), Err(Error::HeaderName), "length {}", len);

        let mut backing = vec![b'h'; len];
        backing.extend_from_slice(b": v\r\n\r\n");
        for cut in 0..backing.len() {
            let mut headers = [EMPTY_HEADER; 1];
            assert_eq!(
                parse_headers(&backing[..cut], &mut headers),
                Ok(Status::Partial),
                "length {} cut {}",
                len,
                cut
            );
        }
    }
}

fn long_names_in_a_request() {
    let buf = b"GET / HTTP/1.1\r\n\
        X-Forwarded-For-Original-Client: 10.0.0.1\r\n\
        Access-Control-Request-Headers: a\r\n\
        Sixteen-Bytes-Ok: b\r\n\
        Fifteen-Bytes-K: c\r\n\
        Seventeen-Bytes-Ok: d\r\n\
        \r\n";
    let mut headers = [EMPTY_HEADER; 8];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(buf.len())));
    let expected = [
        Header { name: "X-Forwarded-For-Original-Client", value: b"10.0.0.1" },
        Header { name: "Access-Control-Request-Headers", value: b"a" },
        Header { name: "Sixteen-Bytes-Ok", value: b"b" },
        Header { name: "Fifteen-Bytes-K", value: b"c" },
        Header { name: "Seventeen-Bytes-Ok", value: b"d" },
    ];
    assert_eq!(&req.headers[..], &expected[..]);

    // A space behind a long name is refused in a request.
    let buf = b"GET / HTTP/1.1\r\nX-Forwarded-For-Original-Client : 10.0.0.1\r\n\r\n";
    let mut headers = [EMPTY_HEADER; 8];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Err(Error::HeaderName));
    assert_eq!(req.headers.len(), 8);
}

fn spaces_behind_a_long_name_in_a_response() {
    for len in [1usize, 15, 16, 17, 31, 32, 33, 48].iter().copied() {
        let name = token_name(len, len);
        let buf = format!("HTTP/1.1 200 OK\r\n{} \t : v\r\n\r\n", name).into_bytes();

        // Refused by default.
        let mut headers = [EMPTY_HEADER; 2];
        let mut resp = Response::new(&mut headers);
        assert_eq!(resp.parse(&buf), Err(Error::HeaderName), "length {}", len);

        // Accepted where the configuration allows it; the name is the scanned part.
        let mut config = ParserConfig::default();
        config.allow_spaces_after_header_name_in_responses(true);
        let mut headers = [EMPTY_HEADER; 2];
        let mut resp = Response::new(&mut headers);
        assert_eq!(
            config.parse_response(&mut resp, &buf),
            Ok(Status::Complete(buf.len())),
            "length {}",
            len
        );
        assert_eq!(resp.code, Some(200));
        let expected = [Header { name: &name, value: b"v" }];
        assert_eq!(&resp.headers[..], &expected[..], "length {}", len);
    }
}

fn invalid_long_names_are_skipped_where_ignored() {
    // With invalid headers ignored, a line whose name holds a refused byte is dropped
    // and the lines around it are kept.
    let mut config = ParserConfig::default();
    config.ignore_invalid_headers_in_responses(true);
    for pre in 1..=36usize {
        let bad = format!("{}@{}", "n".repeat(pre), "m".repeat(20));
        let buf = format!(
            "HTTP/1.1 204 No Content\r\nFirst-Header-Name-Long: 1\r\n{}: 2\r\nThird-Header-Name-Long: 3\r\n\r\n",
            bad
        )
        .into_bytes();
        let mut headers = [EMPTY_HEADER; 4];
        let mut resp = Response::new(&mut headers);
        assert_eq!(config.parse_response(&mut resp, &buf), Ok(Status::Complete(buf.len())), "pre {}", pre);
        let expected = [
            Header { name: "First-Header-Name-Long", value: b"1" },
            Header { name: "Third-Header-Name-Long", value: b"3" },
        ];
        assert_eq!(&resp.headers[..], &expected[..], "pre {}", pre);

        let mut headers = [EMPTY_HEADER; 4];
        let mut resp = Response::new(&mut headers);
        assert_eq!(resp.parse(&buf), Err(Error::HeaderName), "pre {}", pre);
    }
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("name_every_byte_at_every_offset", every_byte_at_every_offset),
        ("name_length_sweep_returns_exact_name", length_sweep_returns_exact_name),
        ("name_length_sweep_without_space_and_with_lf", length_sweep_without_space_and_with_lf),
        ("name_all_token_bytes_in_one_name", all_token_bytes_in_one_name),
        ("name_neighbours_of_the_token_ranges_are_refused", neighbours_of_the_token_ranges_are_refused),
        ("name_ends_at_the_first_colon", name_ends_at_the_first_colon),
        ("name_every_prefix_of_a_name_is_partial", every_prefix_of_a_name_is_partial),
        ("name_long_names_in_a_request", long_names_in_a_request),
        ("name_spaces_behind_a_long_name_in_a_response", spaces_behind_a_long_name_in_a_response),
        ("name_invalid_long_names_are_skipped_where_ignored", invalid_long_names_are_skipped_where_ignored),
    ]
}
