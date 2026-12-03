// Response::new and Response::parse of the httparse crate, through its public API.
use httparse::{Error, Header, Response, Status, EMPTY_HEADER};
use std::mem::MaybeUninit;

struct Out {
    status: httparse::Result<usize>,
    version: Option<u8>,
    code: Option<u16>,
    reason: Option<String>,
    // Headers of a complete parse, as (name, value); empty otherwise.
    headers: Vec<(String, Vec<u8>)>,
    // Length of the response's header slice after the call.
    slots_after: usize,
}

fn run(buf: &[u8], slots: usize) -> Out {
    let mut headers = vec![EMPTY_HEADER; slots];
    let mut res = Response::new(&mut headers);
    let status = res.parse(buf);
    let complete = matches!(status, Ok(Status::Complete(_)));
    let hs = if complete {
        res.headers
            .iter()
            .map(|h| (h.name.to_string(), h.value.to_vec()))
            .collect()
    } else {
        Vec::new()
    };
    Out {
        status,
        version: res.version,
        code: res.code,
        reason: res.reason.map(|s| s.to_string()),
        headers: hs,
        slots_after: res.headers.len(),
    }
}

fn pair(name: &str, value: &[u8]) -> (String, Vec<u8>) {
    (name.to_string(), value.to_vec())
}

fn new_starts_with_none_fields() {
    let mut headers = [EMPTY_HEADER; 2];
    let res = Response::new(&mut headers);
    assert_eq!(res.version, None);
    assert_eq!(res.code, None);
    assert_eq!(res.reason, None);
    assert_eq!(res.headers.len(), 2);
    assert!(res.headers.iter().all(|h| *h == EMPTY_HEADER));
}

fn simple_status_line() {
    let out = run(b"HTTP/1.1 200 OK\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(19)));
    assert_eq!(out.version, Some(1));
    assert_eq!(out.code, Some(200));
    assert_eq!(out.reason.as_deref(), Some("OK"));
    assert_eq!(out.headers, Vec::<(String, Vec<u8>)>::new());
    assert_eq!(out.slots_after, 0);
}

fn headers_and_body_offset() {
    let buf = b"HTTP/1.0 404 Not Found\r\nContent-Length: 4\r\nServer: \tx y \r\n\r\nbody";
    let out = run(buf, 4);
    assert_eq!(out.status, Ok(Status::Complete(buf.len() - 4)));
    assert_eq!(out.status, Ok(Status::Complete(60)));
    assert_eq!(out.version, Some(0));
    assert_eq!(out.code, Some(404));
    assert_eq!(out.reason.as_deref(), Some("Not Found"));
    assert_eq!(
        out.headers,
        vec![pair("Content-Length", b"4"), pair("Server", b"x y")]
    );
    assert_eq!(out.slots_after, 2);
}

fn lf_only_and_leading_empty_lines() {
    let out = run(b"HTTP/1.1 204 No Content\nA: b\n\nrest", 4);
    assert_eq!(out.status, Ok(Status::Complete(30)));
    assert_eq!(out.code, Some(204));
    assert_eq!(out.reason.as_deref(), Some("No Content"));
    assert_eq!(out.headers, vec![pair("A", b"b")]);

    let out = run(b"\r\n\nHTTP/1.1 200 OK\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(22)));
    assert_eq!(out.reason.as_deref(), Some("OK"));

    assert_eq!(run(b"\rHTTP/1.1 200 OK\r\n\r\n", 4).status, Err(Error::NewLine));
}

fn missing_reason_is_empty_string() {
    let cases: [&[u8]; 4] = [
        b"HTTP/1.1 200\r\n\r\n",
        b"HTTP/1.1 200 \r\n\r\n",
        b"HTTP/1.1 200\n\n",
        b"HTTP/1.1 200 \n\n",
    ];
    for buf in cases {
        let out = run(buf, 4);
        assert_eq!(out.status, Ok(Status::Complete(buf.len())), "{:?}", buf);
        assert_eq!(out.code, Some(200), "{:?}", buf);
        assert_eq!(out.reason.as_deref(), Some(""), "{:?}", buf);
    }
}

fn reason_phrase_bytes() {
    // Tabs, spaces and visible characters are kept as they are.
    let out = run(b"HTTP/1.1 200 a\tb  c~!\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(25)));
    assert_eq!(out.reason.as_deref(), Some("a\tb  c~!"));

    // Bytes from 0x80 on are accepted, and the reason is then reported empty.
    let out = run(b"HTTP/1.1 200 X\xffZ\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(20)));
    assert_eq!(out.code, Some(200));
    assert_eq!(out.reason.as_deref(), Some(""));
    let out = run(b"HTTP/1.1 200 caf\xc3\xa9\nA: b\n\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(25)));
    assert_eq!(out.reason.as_deref(), Some(""));
    assert_eq!(out.headers, vec![pair("A", b"b")]);

    // Control characters are not.
    for buf in [
        &b"HTTP/1.1 200 O\x01K\r\n\r\n"[..],
        &b"HTTP/1.1 200 O\x00K\r\n\r\n"[..],
        &b"HTTP/1.1 200 O\x7fK\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\rX\n\r\n"[..],
    ] {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Status), "{:?}", buf);
        assert_eq!(out.code, Some(200), "{:?}", buf);
        assert_eq!(out.reason, None, "{:?}", buf);
    }
}

fn status_code_values_and_errors() {
    let out = run(b"HTTP/1.1 000 Zero\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(21)));
    assert_eq!(out.code, Some(0));
    let out = run(b"HTTP/1.1 999 Top\r\n\r\n", 4);
    assert_eq!(out.code, Some(999));
    let out = run(b"HTTP/1.1 075 x\r\n\r\n", 4);
    assert_eq!(out.code, Some(75));

    let bad: [&[u8]; 7] = [
        b"HTTP/1.1 2x0 OK\r\n\r\n",
        b"HTTP/1.1 99 OK\r\n\r\n",
        b"HTTP/1.1 OK\r\n\r\n",
        b"HTTP/1.1  200 OK\r\n\r\n",
        b"HTTP/1.1 -10 OK\r\n\r\n",
        b"HTTP/1.1 \r\n\r\n",
        b"HTTP/1.1 20\r\n\r\n",
    ];
    for buf in bad {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Status), "{:?}", buf);
        assert_eq!(out.version, Some(1), "{:?}", buf);
        assert_eq!(out.code, None, "{:?}", buf);
    }

    // Three digits must be followed by a space or a line end.
    let after: [&[u8]; 3] = [
        b"HTTP/1.1 2000 OK\r\n\r\n",
        b"HTTP/1.1 200OK\r\n\r\n",
        b"HTTP/1.1 200\rX\r\n",
    ];
    for buf in after {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Status), "{:?}", buf);
        assert_eq!(out.code, Some(200), "{:?}", buf);
        assert_eq!(out.reason, None, "{:?}", buf);
    }
}

fn version_values_and_errors() {
    let out = run(b"HTTP/1.0 200 OK\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(19)));
    assert_eq!(out.version, Some(0));

    let bad: [&[u8]; 7] = [
        b"HTTP/1.2 200 OK\r\n\r\n",
        b"HTTP/2.0 200 OK\r\n\r\n",
        b"http/1.1 200 OK\r\n\r\n",
        b"HTTP/2",
        b"XTTP",
        b" HTTP/1.1 200 OK\r\n\r\n",
        b"200 OK\r\n\r\n",
    ];
    for buf in bad {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Version), "{:?}", buf);
        assert_eq!(out.version, None, "{:?}", buf);
    }

    // The version must be followed by a space.
    let no_space: [&[u8]; 3] = [
        b"HTTP/1.1200 OK\r\n\r\n",
        b"HTTP/1.1\r\n\r\n",
        b"HTTP/1.1\t200 OK\r\n\r\n",
    ];
    for buf in no_space {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Version), "{:?}", buf);
        assert_eq!(out.version, Some(1), "{:?}", buf);
        assert_eq!(out.code, None, "{:?}", buf);
    }
}

fn every_strict_prefix_is_partial() {
    let full: &[u8] = b"HTTP/1.1 301 Moved Permanently\r\nLocation: /new\r\nVary: *\r\n\r\n";
    for end in 0..full.len() {
        let out = run(&full[..end], 4);
        assert_eq!(out.status, Ok(Status::Partial), "prefix of length {}", end);
        assert_eq!(out.slots_after, 4, "prefix of length {}", end);
    }
    let out = run(full, 4);
    assert_eq!(out.status, Ok(Status::Complete(full.len())));
    assert_eq!(out.status, Ok(Status::Complete(59)));
    assert_eq!(
        out.headers,
        vec![pair("Location", b"/new"), pair("Vary", b"*")]
    );
}

fn partial_exposes_fields_parsed_so_far() {
    let out = run(b"", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (None, None, None));

    let out = run(b"HTTP/1.", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (None, None, None));

    let out = run(b"HTTP/1.1", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (Some(1), None, None));

    let out = run(b"HTTP/1.1 20", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (Some(1), None, None));

    let out = run(b"HTTP/1.1 200", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (Some(1), Some(200), None));

    let out = run(b"HTTP/1.1 200 OK\r", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.version, out.code, out.reason), (Some(1), Some(200), None));

    let out = run(b"HTTP/1.1 200 OK\r\nServer:", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.reason.as_deref(), Some("OK"));
    assert_eq!(out.slots_after, 4);

    let out = run(b"HTTP/1.1 200\r\n", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.reason.as_deref(), Some(""));
}

fn strict_header_rules_by_default() {
    let name_errors: [&[u8]; 6] = [
        // Whitespace between the name and the colon.
        b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Credentials : true\r\n\r\n",
        // Obsolete line folding.
        b"HTTP/1.1 200 OK\r\nLine-Folded-Header: hello\r\n there\r\n\r\n",
        // Whitespace before the first header name.
        b"HTTP/1.1 200 OK\r\n Space-Before-Header: hello there\r\n\r\n",
        b"HTTP/1.1 200 OK\r\n: hello\r\nBread: baguette\r\n\r\n",
        b"HTTP/1.1 200 OK\r\nNo-Colon\r\n\r\n",
        b"HTTP/1.1 200 OK\r\nBr\x00ead: baguette\r\n\r\n",
    ];
    for buf in name_errors {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::HeaderName), "{:?}", buf);
        assert_eq!(out.reason.as_deref(), Some("OK"));
        assert_eq!(out.slots_after, 4);
    }
    let value_errors: [&[u8]; 3] = [
        b"HTTP/1.1 200 OK\r\nBread: bag\x00uette\r\n\r\n",
        b"HTTP/1.1 200 OK\r\nBread: bag\ruette\r\n\r\n",
        b"HTTP/1.1 200 OK\r\nBread: bag\x7fuette\r\n\r\n",
    ];
    for buf in value_errors {
        assert_eq!(run(buf, 4).status, Err(Error::HeaderValue), "{:?}", buf);
    }
    assert_eq!(
        run(b"HTTP/1.1 200 OK\r\nA: b\r\n\rX", 4).status,
        Err(Error::NewLine)
    );
}

fn header_count_edges() {
    let two: &[u8] = b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 2\r\n\r\n";
    let out = run(two, 2);
    assert_eq!(out.status, Ok(Status::Complete(31)));
    assert_eq!(out.headers, vec![pair("A", b"1"), pair("B", b"2")]);
    let out = run(two, 6);
    assert_eq!(out.status, Ok(Status::Complete(31)));
    assert_eq!(out.slots_after, 2);
    let out = run(two, 1);
    assert_eq!(out.status, Err(Error::TooManyHeaders));
    assert_eq!(out.reason.as_deref(), Some("OK"));
    assert_eq!(out.slots_after, 1);
    assert_eq!(run(two, 0).status, Err(Error::TooManyHeaders));
    assert_eq!(
        run(b"HTTP/1.1 200 OK\r\n\r\n", 0).status,
        Ok(Status::Complete(19))
    );
}

fn reparse_sequence_on_one_response() {
    let mut headers = [EMPTY_HEADER; 3];
    let mut res = Response::new(&mut headers);

    assert_eq!(res.parse(b"HTTP/1.1 200 OK\r\nA: 1\r\n"), Ok(Status::Partial));
    assert_eq!(res.version, Some(1));
    assert_eq!(res.code, Some(200));
    assert_eq!(res.reason, Some("OK"));
    assert_eq!(res.headers.len(), 3);

    assert_eq!(
        res.parse(b"HTTP/1.0 500 Oops\r\nA: 1\r\nB\x00: 2\r\n\r\n"),
        Err(Error::HeaderName)
    );
    assert_eq!(res.version, Some(0));
    assert_eq!(res.code, Some(500));
    assert_eq!(res.reason, Some("Oops"));
    assert_eq!(res.headers.len(), 3);

    // An error in the status line keeps what the earlier call stored after it.
    assert_eq!(res.parse(b"HTTP/1.1 4x4 Nope\r\n\r\n"), Err(Error::Status));
    assert_eq!(res.version, Some(1));
    assert_eq!(res.code, Some(500));
    assert_eq!(res.reason, Some("Oops"));

    assert_eq!(
        res.parse(b"HTTP/1.1 201 Created\r\nA: 1\r\nB: 2\r\n\r\n"),
        Ok(Status::Complete(36))
    );
    assert_eq!(res.code, Some(201));
    assert_eq!(res.reason, Some("Created"));
    assert_eq!(res.headers.len(), 2);
    assert_eq!(res.headers[0], Header { name: "A", value: b"1" });
    assert_eq!(res.headers[1], Header { name: "B", value: b"2" });

    // The header slice is now two long: a third header no longer fits.
    assert_eq!(
        res.parse(b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 2\r\nC: 3\r\n\r\n"),
        Err(Error::TooManyHeaders)
    );
    assert_eq!(res.headers.len(), 2);
    assert_eq!(
        res.parse(b"HTTP/1.1 202 Accepted\r\n\r\n"),
        Ok(Status::Complete(25))
    );
    assert_eq!(res.code, Some(202));
    assert_eq!(res.headers.len(), 0);
}

fn parse_with_uninit_headers_through_config() {
    let buf: &[u8] = b"HTTP/1.1 200 OK\r\nHost: foo.com\r\nAccept: */*\r\n\r\nbody";
    let config = httparse::ParserConfig::default();

    let mut uninit = [MaybeUninit::<Header>::uninit(); 4];
    let mut res = Response::new(&mut []);
    assert_eq!(
        config.parse_response_with_uninit_headers(&mut res, buf, &mut uninit),
        Ok(Status::Complete(47))
    );
    assert_eq!(res.version, Some(1));
    assert_eq!(res.code, Some(200));
    assert_eq!(res.reason, Some("OK"));
    assert_eq!(res.headers.len(), 2);
    assert_eq!(res.headers[0], Header { name: "Host", value: b"foo.com" });
    assert_eq!(res.headers[1], Header { name: "Accept", value: b"*/*" });

    let mut one = [MaybeUninit::<Header>::uninit(); 1];
    let mut res = Response::new(&mut []);
    assert_eq!(
        config.parse_response_with_uninit_headers(&mut res, buf, &mut one),
        Err(Error::TooManyHeaders)
    );

    let mut two = [MaybeUninit::<Header>::uninit(); 2];
    let mut res = Response::new(&mut []);
    assert_eq!(
        config.parse_response_with_uninit_headers(&mut res, &buf[..30], &mut two),
        Ok(Status::Partial)
    );
    assert_eq!(res.code, Some(200));
    assert_eq!(res.headers.len(), 0);
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("new_starts_with_none_fields", new_starts_with_none_fields),
        ("simple_status_line", simple_status_line),
        ("headers_and_body_offset", headers_and_body_offset),
        ("lf_only_and_leading_empty_lines", lf_only_and_leading_empty_lines),
        ("missing_reason_is_empty_string", missing_reason_is_empty_string),
        ("reason_phrase_bytes", reason_phrase_bytes),
        ("status_code_values_and_errors", status_code_values_and_errors),
        ("version_values_and_errors", version_values_and_errors),
        ("every_strict_prefix_is_partial", every_strict_prefix_is_partial),
        ("partial_exposes_fields_parsed_so_far", partial_exposes_fields_parsed_so_far),
        ("strict_header_rules_by_default", strict_header_rules_by_default),
        ("header_count_edges", header_count_edges),
        ("reparse_sequence_on_one_response", reparse_sequence_on_one_response),
        ("parse_with_uninit_headers_through_config", parse_with_uninit_headers_through_config),
    ]
}
