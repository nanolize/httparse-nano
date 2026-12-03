// parse_headers of the httparse crate, through its public API.
use httparse::{parse_headers, Error, Header, Request, Response, Status, EMPTY_HEADER};

// The result of parse_headers as owned values: Ok(Some((offset, headers))) when complete,
// Ok(None) when partial.
type Parsed = Result<Option<(usize, Vec<(String, Vec<u8>)>)>, Error>;

fn run(src: &[u8], slots: usize) -> Parsed {
    let mut dst = vec![EMPTY_HEADER; slots];
    match parse_headers(src, &mut dst) {
        Ok(Status::Complete((n, headers))) => Ok(Some((
            n,
            headers
                .iter()
                .map(|h| (h.name.to_string(), h.value.to_vec()))
                .collect(),
        ))),
        Ok(Status::Partial) => Ok(None),
        Err(e) => Err(e),
    }
}

fn pair(name: &str, value: &[u8]) -> (String, Vec<u8>) {
    (name.to_string(), value.to_vec())
}

fn complete(n: usize, headers: Vec<(String, Vec<u8>)>) -> Parsed {
    Ok(Some((n, headers)))
}

fn documented_example() {
    let buf = b"Host: foo.bar\nAccept: */*\n\nblah blah";
    let mut headers = [EMPTY_HEADER; 4];
    assert_eq!(
        parse_headers(buf, &mut headers),
        Ok(Status::Complete((
            27,
            &[
                Header { name: "Host", value: b"foo.bar" },
                Header { name: "Accept", value: b"*/*" }
            ][..]
        )))
    );
}

fn crlf_block_and_offset_after_final_empty_line() {
    let buf = b"Host: example.com\r\nContent-Length: 3\r\n\r\nabc";
    assert_eq!(
        run(buf, 4),
        complete(40, vec![pair("Host", b"example.com"), pair("Content-Length", b"3")])
    );
    // Nothing after the block.
    assert_eq!(
        run(&buf[..40], 4),
        complete(40, vec![pair("Host", b"example.com"), pair("Content-Length", b"3")])
    );
}

fn empty_block() {
    assert_eq!(run(b"\r\n", 4), complete(2, vec![]));
    assert_eq!(run(b"\n", 4), complete(1, vec![]));
    assert_eq!(run(b"\r\nA: b\r\n\r\n", 4), complete(2, vec![]));
    // No slot is needed for no header.
    assert_eq!(run(b"\r\n", 0), complete(2, vec![]));
}

fn unfinished_block_is_partial() {
    let full: &[u8] = b"Host: foo.bar\r\nAccept: */*\r\n\r\n";
    for end in 0..full.len() {
        assert_eq!(run(&full[..end], 4), Ok(None), "prefix of length {}", end);
    }
    assert_eq!(
        run(full, 4),
        complete(30, vec![pair("Host", b"foo.bar"), pair("Accept", b"*/*")])
    );
    assert_eq!(run(b"", 0), Ok(None));
}

fn slot_count_edges() {
    let three: &[u8] = b"A: 1\r\nB: 2\r\nC: 3\r\n\r\n";
    let all = vec![pair("A", b"1"), pair("B", b"2"), pair("C", b"3")];
    assert_eq!(run(three, 3), complete(20, all.clone()));
    assert_eq!(run(three, 64), complete(20, all));
    assert_eq!(run(three, 2), Err(Error::TooManyHeaders));
    assert_eq!(run(three, 0), Err(Error::TooManyHeaders));
    // The missing slot is noticed once the header that needs it is complete.
    assert_eq!(run(b"A: 1\r\nB: 2", 1), Ok(None));
    assert_eq!(run(b"A: 1\r\nB: 2\r\n", 1), Err(Error::TooManyHeaders));
}

fn value_whitespace_and_bytes() {
    assert_eq!(
        run(b"A: \t padded \t \r\nB:\r\nC: \t \r\nD:tight\r\nE: in  side\r\nF: \xff\xfe\x80\r\nG: a:b\r\n\r\n", 8),
        complete(
            67,
            vec![
                pair("A", b"padded"),
                pair("B", b""),
                pair("C", b""),
                pair("D", b"tight"),
                pair("E", b"in  side"),
                pair("F", b"\xff\xfe\x80"),
                pair("G", b"a:b"),
            ]
        )
    );
}

fn name_characters() {
    assert_eq!(
        run(b"!#$%&'*+-.^_`|~09azAZ: v\r\n\r\n", 1),
        complete(28, vec![pair("!#$%&'*+-.^_`|~09azAZ", b"v")])
    );
    let bad: [&[u8]; 12] = [
        b"A B: v\r\n\r\n",
        b"A : v\r\n\r\n",
        b"A\t: v\r\n\r\n",
        b": v\r\n\r\n",
        b" A: v\r\n\r\n",
        b"A\r\n\r\n",
        b"A\n\n",
        b"A(b): v\r\n\r\n",
        b"A\x00: v\r\n\r\n",
        b"A\"b\": v\r\n\r\n",
        b"\xc3\xa9: v\r\n\r\n",
        b"A/b: v\r\n\r\n",
    ];
    for src in bad {
        assert_eq!(run(src, 4), Err(Error::HeaderName), "{:?}", src);
    }
    // A later header is held to the same rule.
    assert_eq!(run(b"A: v\r\nB@: w\r\n\r\n", 4), Err(Error::HeaderName));
    // Obsolete line folding is not accepted.
    assert_eq!(run(b"A: v\r\n w\r\n\r\n", 4), Err(Error::HeaderName));
}

fn value_and_newline_errors() {
    let bad: [&[u8]; 6] = [
        b"A: v\x00w\r\n\r\n",
        b"A: v\x7fw\r\n\r\n",
        b"A: v\x1fw\r\n\r\n",
        b"A: v\rw\r\n\r\n",
        b"A:\x00\r\n\r\n",
        b"A: \rX\r\n\r\n",
    ];
    for src in bad {
        assert_eq!(run(src, 4), Err(Error::HeaderValue), "{:?}", src);
    }
    assert_eq!(run(b"\rX", 4), Err(Error::NewLine));
    assert_eq!(run(b"A: v\r\n\rX", 4), Err(Error::NewLine));
    assert_eq!(run(b"A: v\r\n\r", 4), Ok(None));
}

fn long_names_and_values() {
    // Longer than any vector width a scanning backend uses, with the invalid byte moved
    // through every position.
    let name = "X-0123456789-abcdefghijklmnopqrstuvwxyz-ABCDEFGHIJKLMNOPQRSTUVWXYZ-0123456789";
    let value = "v0123456789 abcdefghijklmnopqrstuvwxyz\tABCDEFGHIJKLMNOPQRSTUVWXYZ;=,/ 0123456789 end";
    let src = format!("{}: {}\r\nShort: s\r\n\r\n", name, value);
    assert_eq!(
        run(src.as_bytes(), 2),
        complete(
            src.len(),
            vec![pair(name, value.as_bytes()), pair("Short", b"s")]
        )
    );
    assert_eq!(src.len(), 177);

    for at in 0..name.len() {
        let mut bytes = src.clone().into_bytes();
        bytes[at] = b'@';
        assert_eq!(run(&bytes, 2), Err(Error::HeaderName), "name byte {}", at);
    }
    let value_start = name.len() + 2;
    for at in value_start..value_start + value.len() {
        let mut bytes = src.clone().into_bytes();
        bytes[at] = 0x7f;
        assert_eq!(run(&bytes, 2), Err(Error::HeaderValue), "value byte {}", at);
        bytes[at] = 0xe9;
        let mut expected = value.as_bytes().to_vec();
        expected[at - value_start] = 0xe9;
        assert_eq!(
            run(&bytes, 2),
            complete(src.len(), vec![pair(name, &expected), pair("Short", b"s")]),
            "value byte {}",
            at
        );
    }
}

fn same_rules_as_request_and_response() {
    let blocks: [&[u8]; 8] = [
        b"Host: a\r\nX-Y: \t z \r\n\r\n",
        b"Host: a\nEmpty:\n\n",
        b"\r\n",
        b"Host : a\r\n\r\n",
        b"Host: a\x00\r\n\r\n",
        b"Host: a\r\n\rX",
        b"A: 1\r\nB: 2\r\nC: 3\r\n\r\n",
        b"Host: a\r\n",
    ];
    for block in blocks {
        let mut dst = [EMPTY_HEADER; 2];
        let direct: Result<Status<(usize, Vec<Header>)>, Error> = match parse_headers(block, &mut dst) {
            Ok(Status::Complete((n, hs))) => Ok(Status::Complete((n, hs.to_vec()))),
            Ok(Status::Partial) => Ok(Status::Partial),
            Err(e) => Err(e),
        };

        let request = [&b"GET / HTTP/1.1\r\n"[..], block].concat();
        let mut slots = [EMPTY_HEADER; 2];
        let mut req = Request::new(&mut slots);
        let via_request = match req.parse(&request) {
            Ok(Status::Complete(n)) => Ok(Status::Complete((n - 16, req.headers.to_vec()))),
            Ok(Status::Partial) => Ok(Status::Partial),
            Err(e) => Err(e),
        };
        assert_eq!(via_request, direct, "{:?}", block);

        let response = [&b"HTTP/1.1 200 OK\r\n"[..], block].concat();
        let mut slots = [EMPTY_HEADER; 2];
        let mut res = Response::new(&mut slots);
        let via_response = match res.parse(&response) {
            Ok(Status::Complete(n)) => Ok(Status::Complete((n - 17, res.headers.to_vec()))),
            Ok(Status::Partial) => Ok(Status::Partial),
            Err(e) => Err(e),
        };
        assert_eq!(via_response, direct, "{:?}", block);
    }
    // And the direct results are the expected ones, not merely equal to each other.
    assert_eq!(
        run(blocks[0], 2),
        complete(22, vec![pair("Host", b"a"), pair("X-Y", b"z")])
    );
    assert_eq!(run(blocks[1], 2), complete(16, vec![pair("Host", b"a"), pair("Empty", b"")]));
    assert_eq!(run(blocks[3], 2), Err(Error::HeaderName));
    assert_eq!(run(blocks[4], 2), Err(Error::HeaderValue));
    assert_eq!(run(blocks[5], 2), Err(Error::NewLine));
    assert_eq!(run(blocks[6], 2), Err(Error::TooManyHeaders));
    assert_eq!(run(blocks[7], 2), Ok(None));
}

fn destination_reused_for_a_second_block() {
    let mut dst = [EMPTY_HEADER; 2];
    assert_eq!(
        parse_headers(b"A: 1\r\nB: 2\r\n\r\n", &mut dst),
        Ok(Status::Complete((
            14,
            &[Header { name: "A", value: b"1" }, Header { name: "B", value: b"2" }][..]
        )))
    );
    // The same destination takes a shorter block: only the parsed header is returned.
    assert_eq!(
        parse_headers(b"C: 3\r\n\r\n", &mut dst),
        Ok(Status::Complete((8, &[Header { name: "C", value: b"3" }][..])))
    );
    assert_eq!(parse_headers(b"D: 4\r\nE: 5\r\nF: 6\r\n\r\n", &mut dst), Err(Error::TooManyHeaders));
    assert_eq!(
        parse_headers(b"\n", &mut dst),
        Ok(Status::Complete((1, &[][..])))
    );
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("documented_example", documented_example),
        ("crlf_block_and_offset_after_final_empty_line", crlf_block_and_offset_after_final_empty_line),
        ("empty_block", empty_block),
        ("unfinished_block_is_partial", unfinished_block_is_partial),
        ("slot_count_edges", slot_count_edges),
        ("value_whitespace_and_bytes", value_whitespace_and_bytes),
        ("name_characters", name_characters),
        ("value_and_newline_errors", value_and_newline_errors),
        ("long_names_and_values", long_names_and_values),
        ("same_rules_as_request_and_response", same_rules_as_request_and_response),
        ("destination_reused_for_a_second_block", destination_reused_for_a_second_block),
    ]
}
