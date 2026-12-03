// Header-value scanning of the vectored backend, observed through httparse::parse_headers,
// httparse::Request::parse and httparse::ParserConfig::parse_response.
//
// A header value is scanned sixteen bytes at a time while sixteen are left and the rest
// is handed to the portable scan, so the cases place the interesting byte at each offset
// of the first block, of the second block and of the tail.

use httparse::{parse_headers, Error, Header, ParserConfig, Request, Response, Status, EMPTY_HEADER};

/// The bytes a header value may hold: tab, and space and above without DEL.
fn value_byte(b: u8) -> bool {
    b == b'\t' || (b >= 0x20 && b != 0x7f)
}

/// A value of `len` bytes that walks the visible ASCII bytes and the bytes above 0x7f,
/// and neither starts nor ends with white space.
fn mixed_value(len: usize, start: usize) -> Vec<u8> {
    let mut pool: Vec<u8> = (0x21..=0x7eu8).collect();
    pool.extend(0x80..=0xffu8);
    (0..len).map(|i| pool[(start + i * 11) % pool.len()]).collect()
}

fn every_byte_at_every_offset() {
    let mut accepted = 0usize;
    let mut line_feeds = 0usize;
    let mut refused = 0usize;
    for pre in 1..=40usize {
        for &post in &[1usize, 17] {
            for b in 0..=255u8 {
                // The first byte of a value is checked before the scan starts, so the
                // byte under test stands at offset pre - 1 of what is scanned.
                let mut value = vec![b'v'];
                value.extend(std::iter::repeat(b'a').take(pre - 1));
                value.push(b);
                value.extend(std::iter::repeat(b'a').take(post));
                let mut buf = b"X: ".to_vec();
                buf.extend_from_slice(&value);
                buf.extend_from_slice(b"\r\n\r\n");

                let mut headers = [EMPTY_HEADER; 2];
                let shown = parse_headers(&buf, &mut headers);
                if value_byte(b) {
                    accepted += 1;
                    let expected = [Header { name: "X", value: &value }];
                    assert_eq!(
                        shown,
                        Ok(Status::Complete((buf.len(), &expected[..]))),
                        "byte {:#04x} pre {} post {}",
                        b,
                        pre,
                        post
                    );
                } else if b == b'\n' {
                    // The value ends at the line feed, and the rest of the line is a
                    // name without a colon.
                    line_feeds += 1;
                    assert_eq!(shown, Err(Error::HeaderName), "line feed pre {} post {}", pre, post);
                } else {
                    // A carriage return without its line feed, another control byte, DEL.
                    refused += 1;
                    assert_eq!(
                        shown,
                        Err(Error::HeaderValue),
                        "byte {:#04x} pre {} post {}",
                        b,
                        pre,
                        post
                    );
                }
            }
        }
    }
    assert_eq!(accepted, 80 * 224);
    assert_eq!(line_feeds, 80);
    assert_eq!(refused, 80 * 31);
}

fn length_sweep_returns_exact_value() {
    for len in 0..=120usize {
        for term in ["\r\n", "\n"].iter() {
            let value = mixed_value(len, len);
            let mut buf = b"Host: ".to_vec();
            buf.extend_from_slice(&value);
            buf.extend_from_slice(term.as_bytes());
            buf.extend_from_slice(b"Next-Header: z");
            buf.extend_from_slice(term.as_bytes());
            buf.extend_from_slice(term.as_bytes());
            let end = buf.len();
            buf.extend_from_slice(b"body bytes");

            let mut headers = [EMPTY_HEADER; 4];
            let shown = parse_headers(&buf, &mut headers);
            let expected = [
                Header { name: "Host", value: &value },
                Header { name: "Next-Header", value: b"z" },
            ];
            assert_eq!(
                shown,
                Ok(Status::Complete((end, &expected[..]))),
                "length {} terminator {:?}",
                len,
                term
            );
        }
    }
}

fn every_accepted_byte_in_one_value() {
    // Tab, space, every visible ASCII byte and every byte above 0x7f, in one value.
    let mut value = vec![b'<'];
    value.push(b'\t');
    value.extend(0x20..=0x7eu8);
    value.extend(0x80..=0xffu8);
    value.push(b'>');
    assert_eq!(value.len(), 226);
    let mut buf = b"All: ".to_vec();
    buf.extend_from_slice(&value);
    buf.extend_from_slice(b"\r\n\r\n");
    let mut headers = [EMPTY_HEADER; 1];
    let expected = [Header { name: "All", value: &value }];
    assert_eq!(
        parse_headers(&buf, &mut headers),
        Ok(Status::Complete((buf.len(), &expected[..])))
    );
}

fn boundary_bytes_of_the_accepted_range() {
    for &pre in &[4usize, 20, 36] {
        let lead = vec![b'a'; pre];
        let line = |b: u8| {
            let mut buf = b"K: ".to_vec();
            buf.extend_from_slice(&lead);
            buf.push(b);
            buf.extend_from_slice(b"zz\r\n\r\n");
            buf
        };
        for &b in &[0x09u8, 0x20, 0x21, 0x7e, 0x80, 0xff] {
            let buf = line(b);
            let mut value = lead.clone();
            value.push(b);
            value.extend_from_slice(b"zz");
            let mut headers = [EMPTY_HEADER; 1];
            let expected = [Header { name: "K", value: &value }];
            assert_eq!(
                parse_headers(&buf, &mut headers),
                Ok(Status::Complete((buf.len(), &expected[..]))),
                "byte {:#04x} pre {}",
                b,
                pre
            );
        }
        for &b in &[0x00u8, 0x08, 0x0b, 0x0c, 0x0d, 0x1f, 0x7f] {
            let buf = line(b);
            let mut headers = [EMPTY_HEADER; 1];
            assert_eq!(
                parse_headers(&buf, &mut headers),
                Err(Error::HeaderValue),
                "byte {:#04x} pre {}",
                b,
                pre
            );
        }
    }
}

fn several_line_ends_in_one_block() {
    // Short lines: a block of sixteen bytes holds several line ends, and the value
    // ends at the first of them.
    let buf = b"A: b\nC: d\nE: f\nG: h\nI: j\nK: l\nM: n\nO: p\n\nrest";
    let mut headers = [EMPTY_HEADER; 8];
    let expected = [
        Header { name: "A", value: b"b" },
        Header { name: "C", value: b"d" },
        Header { name: "E", value: b"f" },
        Header { name: "G", value: b"h" },
        Header { name: "I", value: b"j" },
        Header { name: "K", value: b"l" },
        Header { name: "M", value: b"n" },
        Header { name: "O", value: b"p" },
    ];
    assert_eq!(
        parse_headers(buf, &mut headers),
        Ok(Status::Complete((buf.len() - 4, &expected[..])))
    );

    for shift in 0..=36usize {
        let lead = "a".repeat(shift);
        // A line feed in front of a NUL: the value ends at the line feed, and the NUL
        // is then refused in the name of the next line.
        let buf = format!("X: {}bc\nde\0fg: h\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 2];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderName), "shift {}", shift);
        // A NUL in front of a line feed: refused in the value.
        let buf = format!("X: {}bc\0de\nfg: h\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 2];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderValue), "shift {}", shift);
        // DEL in front of a line end, and behind one.
        let buf = format!("X: {}bc\x7fde\r\nfg: h\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 2];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderValue), "shift {}", shift);
        let buf = format!("X: {}bc\r\nfg: h\x7fi\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 2];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderValue), "shift {}", shift);
        // Both lines clean.
        let buf = format!("X: {}bc\r\nfg: h i\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 2];
        let first = format!("{}bc", lead);
        let expected = [
            Header { name: "X", value: first.as_bytes() },
            Header { name: "fg", value: b"h i" },
        ];
        assert_eq!(
            parse_headers(&buf, &mut headers),
            Ok(Status::Complete((buf.len(), &expected[..]))),
            "shift {}",
            shift
        );
    }
}

fn white_space_inside_and_behind_a_long_value() {
    for len in [1usize, 14, 15, 16, 17, 30, 31, 32, 33, 47].iter().copied() {
        let core = mixed_value(len, 2 * len);
        // Spaces and tabs inside the value are kept, the ones behind it are cut off.
        let mut value = core.clone();
        value.extend_from_slice(b" \t ");
        value.extend_from_slice(&core);
        let mut buf = b"W:\t ".to_vec();
        buf.extend_from_slice(&value);
        buf.extend_from_slice(b" \t  \t\r\n\r\n");
        let mut headers = [EMPTY_HEADER; 1];
        let expected = [Header { name: "W", value: &value }];
        assert_eq!(
            parse_headers(&buf, &mut headers),
            Ok(Status::Complete((buf.len(), &expected[..]))),
            "length {}",
            len
        );
    }
}

fn every_prefix_of_a_value_is_partial() {
    // The bytes behind the slice would change the result if the scan read them.
    for len in 0..=70usize {
        let mut backing = b"V: ".to_vec();
        backing.extend(std::iter::repeat(b'a').take(len));
        let end = backing.len();
        backing.extend_from_slice(b"\0\x7f\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing[..end], &mut headers), Ok(Status::Partial), "length {}", len);
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing[..end + 1], &mut headers), Err(Error::HeaderValue), "length {}", len);
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&backing, &mut headers), Err(Error::HeaderValue), "length {}", len);

        let mut backing = b"V: ".to_vec();
        backing.extend(std::iter::repeat(b'a').take(len));
        backing.extend_from_slice(b"\r\n\r\n");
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
        let mut headers = [EMPTY_HEADER; 1];
        let value = vec![b'a'; len];
        let expected = [Header { name: "V", value: &value }];
        assert_eq!(
            parse_headers(&backing, &mut headers),
            Ok(Status::Complete((backing.len(), &expected[..]))),
            "length {}",
            len
        );
    }
}

fn carriage_return_needs_its_line_feed() {
    for len in 1..=40usize {
        let lead = "a".repeat(len);
        let buf = format!("X: {}\rb\r\n\r\n", lead).into_bytes();
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&buf, &mut headers), Err(Error::HeaderValue), "length {}", len);
        // Cut directly behind the carriage return, nothing is decided yet.
        let mut headers = [EMPTY_HEADER; 1];
        assert_eq!(parse_headers(&buf[..3 + len + 1], &mut headers), Ok(Status::Partial), "length {}", len);
    }
}

fn long_values_in_a_request() {
    let buf = b"GET /index.html HTTP/1.1\r\n\
        User-Agent: Mozilla/5.0 (X11; Linux aarch64) Gecko/20100101 Firefox/120.0\r\n\
        Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\n\
        Cookie: caf\xc3\xa9=\xff\xfe\x80; sixteen=0123456789abcdef\r\n\
        Empty:\r\n\
        \r\n";
    let mut headers = [EMPTY_HEADER; 8];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(buf.len())));
    assert_eq!(req.path, Some("/index.html"));
    let expected = [
        Header {
            name: "User-Agent",
            value: b"Mozilla/5.0 (X11; Linux aarch64) Gecko/20100101 Firefox/120.0",
        },
        Header {
            name: "Accept",
            value: b"text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        },
        Header { name: "Cookie", value: b"caf\xc3\xa9=\xff\xfe\x80; sixteen=0123456789abcdef" },
        Header { name: "Empty", value: b"" },
    ];
    assert_eq!(&req.headers[..], &expected[..]);

    // A request with a control byte deep in a long value fails, and the same request
    // object then parses a clean buffer.
    let bad = b"GET / HTTP/1.1\r\nAccept: text/html,application/xhtml+xml\x01,application/xml\r\n\r\n";
    let good = b"GET / HTTP/1.1\r\nAccept: text/html,application/xhtml+xml,application/xml\r\n\r\n";
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(bad), Err(Error::HeaderValue));
    assert_eq!(req.headers.len(), 2);
    assert_eq!(req.parse(good), Ok(Status::Complete(good.len())));
    let expected = [Header {
        name: "Accept",
        value: b"text/html,application/xhtml+xml,application/xml",
    }];
    assert_eq!(&req.headers[..], &expected[..]);
}

fn folded_long_values_in_a_response() {
    // With obsolete line folding allowed, the scan runs once for each line of a value.
    let mut config = ParserConfig::default();
    config.allow_obsolete_multiline_headers_in_responses(true);
    for len in [1usize, 15, 16, 17, 31, 32, 33].iter().copied() {
        let one = "p".repeat(len);
        let two = "q".repeat(len + 16);
        let buf = format!("HTTP/1.1 200 OK\r\nFolded: {}\r\n {}\r\n\t{}\r\nLast: x\r\n\r\n", one, two, one).into_bytes();
        let mut headers = [EMPTY_HEADER; 4];
        let mut resp = Response::new(&mut headers);
        assert_eq!(
            config.parse_response(&mut resp, &buf),
            Ok(Status::Complete(buf.len())),
            "length {}",
            len
        );
        let folded = format!("{}\r\n {}\r\n\t{}", one, two, one);
        let expected = [
            Header { name: "Folded", value: folded.as_bytes() },
            Header { name: "Last", value: b"x" },
        ];
        assert_eq!(&resp.headers[..], &expected[..], "length {}", len);

        // Without the option the continuation line is a header line that starts with
        // a space.
        let mut headers = [EMPTY_HEADER; 4];
        let mut resp = Response::new(&mut headers);
        assert_eq!(resp.parse(&buf), Err(Error::HeaderName), "length {}", len);
    }
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("value_every_byte_at_every_offset", every_byte_at_every_offset),
        ("value_length_sweep_returns_exact_value", length_sweep_returns_exact_value),
        ("value_every_accepted_byte_in_one_value", every_accepted_byte_in_one_value),
        ("value_boundary_bytes_of_the_accepted_range", boundary_bytes_of_the_accepted_range),
        ("value_several_line_ends_in_one_block", several_line_ends_in_one_block),
        ("value_white_space_inside_and_behind_a_long_value", white_space_inside_and_behind_a_long_value),
        ("value_every_prefix_of_a_value_is_partial", every_prefix_of_a_value_is_partial),
        ("value_carriage_return_needs_its_line_feed", carriage_return_needs_its_line_feed),
        ("value_long_values_in_a_request", long_values_in_a_request),
        ("value_folded_long_values_in_a_response", folded_long_values_in_a_response),
    ]
}
