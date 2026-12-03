// Request::new and Request::parse of the httparse crate, through its public API.
use httparse::{Error, Header, Request, Status, EMPTY_HEADER};
use std::mem::MaybeUninit;

struct Out {
    status: httparse::Result<usize>,
    method: Option<String>,
    path: Option<String>,
    version: Option<u8>,
    // Headers of a complete parse, as (name, value); empty otherwise.
    headers: Vec<(String, Vec<u8>)>,
    // Length of the request's header slice after the call.
    slots_after: usize,
}

fn run(buf: &[u8], slots: usize) -> Out {
    let mut headers = vec![EMPTY_HEADER; slots];
    let mut req = Request::new(&mut headers);
    let status = req.parse(buf);
    let complete = matches!(status, Ok(Status::Complete(_)));
    let hs = if complete {
        req.headers
            .iter()
            .map(|h| (h.name.to_string(), h.value.to_vec()))
            .collect()
    } else {
        Vec::new()
    };
    Out {
        status,
        method: req.method.map(|s| s.to_string()),
        path: req.path.map(|s| s.to_string()),
        version: req.version,
        headers: hs,
        slots_after: req.headers.len(),
    }
}

fn status_of(buf: &[u8]) -> httparse::Result<usize> {
    run(buf, 4).status
}

fn pair(name: &str, value: &[u8]) -> (String, Vec<u8>) {
    (name.to_string(), value.to_vec())
}

fn new_starts_with_none_fields() {
    let mut headers = [EMPTY_HEADER; 3];
    let req = Request::new(&mut headers);
    assert_eq!(req.method, None);
    assert_eq!(req.path, None);
    assert_eq!(req.version, None);
    assert_eq!(req.headers.len(), 3);
    assert!(req.headers.iter().all(|h| *h == EMPTY_HEADER));

    let mut none: [Header; 0] = [];
    let req = Request::new(&mut none);
    assert_eq!(req.method, None);
    assert_eq!(req.path, None);
    assert_eq!(req.version, None);
    assert_eq!(req.headers.len(), 0);
}

fn simple_get_returns_body_offset() {
    let out = run(b"GET / HTTP/1.1\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(18)));
    assert_eq!(out.method.as_deref(), Some("GET"));
    assert_eq!(out.path.as_deref(), Some("/"));
    assert_eq!(out.version, Some(1));
    assert_eq!(out.headers, Vec::<(String, Vec<u8>)>::new());
    assert_eq!(out.slots_after, 0);
}

fn head_with_headers_and_body() {
    let buf = b"POST /submit?x=1&y=2 HTTP/1.0\r\nHost: example.com\r\nContent-Length: 5\r\n\r\nhello";
    let out = run(buf, 4);
    assert_eq!(out.status, Ok(Status::Complete(buf.len() - 5)));
    assert_eq!(out.status, Ok(Status::Complete(71)));
    assert_eq!(out.method.as_deref(), Some("POST"));
    assert_eq!(out.path.as_deref(), Some("/submit?x=1&y=2"));
    assert_eq!(out.version, Some(0));
    assert_eq!(
        out.headers,
        vec![pair("Host", b"example.com"), pair("Content-Length", b"5")]
    );
    assert_eq!(out.slots_after, 2);
}

fn lf_only_line_endings() {
    let out = run(b"GET /lf HTTP/1.1\nHost: a\nX: y\n\nrest", 4);
    assert_eq!(out.status, Ok(Status::Complete(31)));
    assert_eq!(out.path.as_deref(), Some("/lf"));
    assert_eq!(out.headers, vec![pair("Host", b"a"), pair("X", b"y")]);

    // Mixed line endings in one head.
    let out = run(b"GET / HTTP/1.1\r\nA: 1\nB: 2\r\n\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(28)));
    assert_eq!(out.headers, vec![pair("A", b"1"), pair("B", b"2")]);
}

fn leading_empty_lines_are_skipped() {
    let out = run(b"\r\n\n\r\nGET /x HTTP/1.1\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(24)));
    assert_eq!(out.method.as_deref(), Some("GET"));
    assert_eq!(out.path.as_deref(), Some("/x"));

    // Only empty lines: nothing parsed yet.
    let out = run(b"\r\n\r\n\n", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.method, None);

    // A CR that is not followed by LF before the request line.
    assert_eq!(status_of(b"\rGET / HTTP/1.1\r\n\r\n"), Err(Error::NewLine));
    assert_eq!(status_of(b"\r\n\r\rGET / HTTP/1.1\r\n\r\n"), Err(Error::NewLine));
    // A lone CR at the end of the buffer may still become CRLF.
    assert_eq!(status_of(b"\r"), Ok(Status::Partial));
}

fn empty_buffer_is_partial() {
    let out = run(b"", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.method, None);
    assert_eq!(out.path, None);
    assert_eq!(out.version, None);
    assert_eq!(out.slots_after, 4);
}

fn every_strict_prefix_is_partial() {
    let full: &[u8] = b"GET /index.html HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\n\r\n";
    for end in 0..full.len() {
        let out = run(&full[..end], 4);
        assert_eq!(out.status, Ok(Status::Partial), "prefix of length {}", end);
        assert_eq!(out.slots_after, 4, "prefix of length {}", end);
    }
    let out = run(full, 4);
    assert_eq!(out.status, Ok(Status::Complete(full.len())));
    assert_eq!(out.status, Ok(Status::Complete(60)));
    assert_eq!(
        out.headers,
        vec![pair("Host", b"example.com"), pair("Accept", b"*/*")]
    );
}

fn partial_exposes_fields_parsed_so_far() {
    let out = run(b"GE", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!((out.method, out.path, out.version), (None, None, None));

    let out = run(b"GET ", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.method.as_deref(), Some("GET"));
    assert_eq!((out.path, out.version), (None, None));

    let out = run(b"GET /404", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.method.as_deref(), Some("GET"));
    assert_eq!((out.path, out.version), (None, None));

    let out = run(b"GET /404 ", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.path.as_deref(), Some("/404"));
    assert_eq!(out.version, None);

    let out = run(b"GET /404 HTTP/1.", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.path.as_deref(), Some("/404"));
    assert_eq!(out.version, None);

    let out = run(b"GET /404 HTTP/1.1", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.version, Some(1));

    let out = run(b"GET /404 HTTP/1.1\r\nHost:", 4);
    assert_eq!(out.status, Ok(Status::Partial));
    assert_eq!(out.method.as_deref(), Some("GET"));
    assert_eq!(out.path.as_deref(), Some("/404"));
    assert_eq!(out.version, Some(1));
    assert_eq!(out.slots_after, 4);
}

fn method_tokens() {
    let cases: [(&[u8], &str); 9] = [
        (b"GET / HTTP/1.1\r\n\r\n", "GET"),
        (b"POST / HTTP/1.1\r\n\r\n", "POST"),
        (b"PATCH / HTTP/1.1\r\n\r\n", "PATCH"),
        (b"M-SEARCH / HTTP/1.1\r\n\r\n", "M-SEARCH"),
        (b"get / HTTP/1.1\r\n\r\n", "get"),
        (b"G / HTTP/1.1\r\n\r\n", "G"),
        (b"GETS / HTTP/1.1\r\n\r\n", "GETS"),
        (b"POSTAL / HTTP/1.1\r\n\r\n", "POSTAL"),
        (b"!#$%&'*+-.^_`|~09azAZ / HTTP/1.1\r\n\r\n", "!#$%&'*+-.^_`|~09azAZ"),
    ];
    for (buf, method) in cases {
        let out = run(buf, 4);
        assert_eq!(out.status, Ok(Status::Complete(buf.len())), "{:?}", method);
        assert_eq!(out.method.as_deref(), Some(method));
        assert_eq!(out.path.as_deref(), Some("/"));
        assert_eq!(out.version, Some(1));
    }
}

fn invalid_method_is_token_error() {
    let cases: [&[u8]; 9] = [
        b" GET / HTTP/1.1\r\n\r\n",
        b"G\x01T / HTTP/1.1\r\n\r\n",
        b"G@T / HTTP/1.1\r\n\r\n",
        b"GET\t/ HTTP/1.1\r\n\r\n",
        b"GET\r\n\r\n",
        b"(GET) / HTTP/1.1\r\n\r\n",
        b"G:T / HTTP/1.1\r\n\r\n",
        b"G\xc3\xa9T / HTTP/1.1\r\n\r\n",
        b"POST\x7f / HTTP/1.1\r\n\r\n",
    ];
    for buf in cases {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Token), "{:?}", buf);
        assert_eq!(out.method, None, "{:?}", buf);
        assert_eq!(out.slots_after, 4);
    }
}

fn path_values() {
    let cases: [(&[u8], &str); 7] = [
        (b"OPTIONS * HTTP/1.1\r\n\r\n", "*"),
        (b"GET x HTTP/1.1\r\n\r\n", "x"),
        (b"GET /thing?data=a^ HTTP/1.1\r\n\r\n", "/thing?data=a^"),
        (b"GET /a{}|^`\"<>[]\\~!$ HTTP/1.1\r\n\r\n", "/a{}|^`\"<>[]\\~!$"),
        (b"GET http://example.com:8080/a/b?c=d#e HTTP/1.1\r\n\r\n", "http://example.com:8080/a/b?c=d#e"),
        (b"GET /\xe4\xbd\xa0\xe5\xa5\xbd HTTP/1.1\r\n\r\n", "/\u{4f60}\u{597d}"),
        (
            b"GET /0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/end HTTP/1.1\r\n\r\n",
            "/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/end",
        ),
    ];
    for (buf, path) in cases {
        let out = run(buf, 4);
        assert_eq!(out.status, Ok(Status::Complete(buf.len())), "{:?}", path);
        assert_eq!(out.path.as_deref(), Some(path));
        assert_eq!(out.version, Some(1));
    }
}

fn invalid_path_is_token_error() {
    let cases: [&[u8]; 8] = [
        // Empty path: two spaces after the method.
        b"GET  HTTP/1.1\r\n\r\n",
        b"GET  / HTTP/1.1\r\n\r\n",
        b"GET /a\x7fb HTTP/1.1\r\n\r\n",
        b"GET /a\x01b HTTP/1.1\r\n\r\n",
        b"GET /a\tb HTTP/1.1\r\n\r\n",
        b"GET /a\r\n\r\n",
        // Bytes that are not UTF-8.
        b"GET /\xff HTTP/1.1\r\n\r\n",
        // An invalid byte far into a long path.
        b"GET /0123456789abcdef0123456789abcdef0123456789abcdef\x00123456789abcdef HTTP/1.1\r\n\r\n",
    ];
    for buf in cases {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Token), "{:?}", buf);
        assert_eq!(out.method.as_deref(), Some("GET"), "{:?}", buf);
        assert_eq!(out.path, None, "{:?}", buf);
        assert_eq!(out.version, None, "{:?}", buf);
    }
}

fn version_values_and_errors() {
    let out = run(b"GET / HTTP/1.0\r\n\r\n", 4);
    assert_eq!(out.status, Ok(Status::Complete(18)));
    assert_eq!(out.version, Some(0));
    let out = run(b"GET / HTTP/1.1\r\n\r\n", 4);
    assert_eq!(out.version, Some(1));

    let bad: [&[u8]; 8] = [
        b"GET / HTTP/1.2\r\n\r\n",
        b"GET / HTTP/2.0\r\n\r\n",
        b"GET / http/1.1\r\n\r\n",
        b"GET / HTTP/1.x",
        b"GET / HTTP/2",
        b"GET / HTTX",
        b"GET / X",
        b"GET / \r\n\r\n",
    ];
    for buf in bad {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::Version), "{:?}", buf);
        assert_eq!(out.path.as_deref(), Some("/"), "{:?}", buf);
        assert_eq!(out.version, None, "{:?}", buf);
    }

    // A valid but unfinished version is not an error.
    let partial: [&[u8]; 4] = [b"GET / ", b"GET / H", b"GET / HTTP/", b"GET / HTTP/1."];
    for buf in partial {
        let out = run(buf, 4);
        assert_eq!(out.status, Ok(Status::Partial), "{:?}", buf);
        assert_eq!(out.version, None, "{:?}", buf);
    }
}

fn request_line_end_errors() {
    let bad: [&[u8]; 4] = [
        b"GET / HTTP/1.1 \r\n\r\n",
        b"GET / HTTP/1.1\rX\r\n",
        b"GET / HTTP/1.1X",
        b"GET / HTTP/1.11\r\n\r\n",
    ];
    for buf in bad {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::NewLine), "{:?}", buf);
        assert_eq!(out.version, Some(1), "{:?}", buf);
    }
    assert_eq!(status_of(b"GET / HTTP/1.1\r"), Ok(Status::Partial));
    assert_eq!(status_of(b"GET / HTTP/1.1\n"), Ok(Status::Partial));
    // The head must end with an empty line; a bad CR there is a NewLine error.
    assert_eq!(status_of(b"GET / HTTP/1.1\r\nHost: a\r\n\rX"), Err(Error::NewLine));
}

fn header_count_edges() {
    // No header and no slot.
    let out = run(b"GET / HTTP/1.1\r\n\r\n", 0);
    assert_eq!(out.status, Ok(Status::Complete(18)));

    let two: &[u8] = b"GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\n\r\n";
    // Exactly as many slots as headers.
    let out = run(two, 2);
    assert_eq!(out.status, Ok(Status::Complete(30)));
    assert_eq!(out.headers, vec![pair("A", b"1"), pair("B", b"2")]);
    assert_eq!(out.slots_after, 2);
    // More slots than headers: the slice shrinks to the parsed ones.
    let out = run(two, 5);
    assert_eq!(out.status, Ok(Status::Complete(30)));
    assert_eq!(out.slots_after, 2);
    // One slot short.
    let out = run(two, 1);
    assert_eq!(out.status, Err(Error::TooManyHeaders));
    assert_eq!(out.version, Some(1));
    assert_eq!(out.slots_after, 1);
    let out = run(two, 0);
    assert_eq!(out.status, Err(Error::TooManyHeaders));
    assert_eq!(out.slots_after, 0);
}

fn header_values_are_trimmed() {
    let out = run(
        b"GET / HTTP/1.1\r\nHost: \tfoo.com\t \r\nCookie: \t \r\nEmpty:\r\nTight:v\r\nIn: a \t b\r\nBin: \xff\x80z\r\n\r\n",
        8,
    );
    assert_eq!(out.status, Ok(Status::Complete(86)));
    assert_eq!(
        out.headers,
        vec![
            pair("Host", b"foo.com"),
            pair("Cookie", b""),
            pair("Empty", b""),
            pair("Tight", b"v"),
            pair("In", b"a \t b"),
            pair("Bin", b"\xff\x80z"),
        ]
    );
}

fn header_errors() {
    let name_errors: [&[u8]; 8] = [
        b"GET / HTTP/1.1\r\nHost : a\r\n\r\n",
        b"GET / HTTP/1.1\r\nHo st: a\r\n\r\n",
        b"GET / HTTP/1.1\r\n: a\r\n\r\n",
        b"GET / HTTP/1.1\r\nHo\x00st: a\r\n\r\n",
        b"GET / HTTP/1.1\r\nHost\r\n\r\n",
        b"GET / HTTP/1.1\r\n Host: a\r\n\r\n",
        // Obsolete line folding is never accepted in a request.
        b"GET / HTTP/1.1\r\nHost: a\r\n b\r\n\r\n",
        b"GET / HTTP/1.1\r\nH(ost): a\r\n\r\n",
    ];
    for buf in name_errors {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::HeaderName), "{:?}", buf);
        assert_eq!(out.version, Some(1));
        assert_eq!(out.slots_after, 4);
    }
    let value_errors: [&[u8]; 5] = [
        b"GET / HTTP/1.1\r\nHost: a\x00b\r\n\r\n",
        b"GET / HTTP/1.1\r\nHost: a\rb\r\n\r\n",
        b"GET / HTTP/1.1\r\nHost: a\x7fb\r\n\r\n",
        b"GET / HTTP/1.1\r\nHost: \x01\r\n\r\n",
        b"GET / HTTP/1.1\r\nHost:\rX\r\n\r\n",
    ];
    for buf in value_errors {
        let out = run(buf, 4);
        assert_eq!(out.status, Err(Error::HeaderValue), "{:?}", buf);
        assert_eq!(out.slots_after, 4);
    }
}

fn reparse_sequence_on_one_request() {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);

    // A partial head keeps all header slots for the next attempt.
    assert_eq!(req.parse(b"GET /a HTTP/1.1\r\nHost: x\r\n"), Ok(Status::Partial));
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/a"));
    assert_eq!(req.version, Some(1));
    assert_eq!(req.headers.len(), 4);

    // So does a failed one.
    assert_eq!(
        req.parse(b"PUT /b HTTP/1.0\r\nHost: x\r\nBad Name: y\r\n\r\n"),
        Err(Error::HeaderName)
    );
    assert_eq!(req.method, Some("PUT"));
    assert_eq!(req.path, Some("/b"));
    assert_eq!(req.version, Some(0));
    assert_eq!(req.headers.len(), 4);

    // An empty buffer parses nothing and leaves the fields of the last call.
    assert_eq!(req.parse(b""), Ok(Status::Partial));
    assert_eq!(req.method, Some("PUT"));
    assert_eq!(req.path, Some("/b"));
    assert_eq!(req.version, Some(0));

    // A complete parse shrinks the header slice to what was parsed.
    assert_eq!(
        req.parse(b"GET /c HTTP/1.1\r\nHost: x\r\n\r\n"),
        Ok(Status::Complete(28))
    );
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/c"));
    assert_eq!(req.version, Some(1));
    assert_eq!(req.headers.len(), 1);
    assert_eq!(req.headers[0], Header { name: "Host", value: b"x" });

    // The same request now has one slot: one header still fits, two do not.
    assert_eq!(
        req.parse(b"HEAD /d HTTP/1.1\r\nAccept: y\r\n\r\n"),
        Ok(Status::Complete(31))
    );
    assert_eq!(req.method, Some("HEAD"));
    assert_eq!(req.headers.len(), 1);
    assert_eq!(req.headers[0], Header { name: "Accept", value: b"y" });
    assert_eq!(
        req.parse(b"GET /e HTTP/1.1\r\nA: 1\r\nB: 2\r\n\r\n"),
        Err(Error::TooManyHeaders)
    );
    assert_eq!(req.path, Some("/e"));
    assert_eq!(req.headers.len(), 1);
}

fn parse_with_uninit_headers() {
    let buf: &[u8] = b"GET /u HTTP/1.1\r\nHost: foo.com\r\nAccept: */*\r\n\r\nbody";
    let mut uninit = [MaybeUninit::<Header>::uninit(); 4];
    let mut req = Request::new(&mut []);
    assert_eq!(
        req.parse_with_uninit_headers(buf, &mut uninit),
        Ok(Status::Complete(47))
    );
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/u"));
    assert_eq!(req.version, Some(1));
    assert_eq!(req.headers.len(), 2);
    assert_eq!(req.headers[0], Header { name: "Host", value: b"foo.com" });
    assert_eq!(req.headers[1], Header { name: "Accept", value: b"*/*" });

    let mut one = [MaybeUninit::<Header>::uninit(); 1];
    let mut req = Request::new(&mut []);
    assert_eq!(
        req.parse_with_uninit_headers(buf, &mut one),
        Err(Error::TooManyHeaders)
    );

    let mut two = [MaybeUninit::<Header>::uninit(); 2];
    let mut req = Request::new(&mut []);
    assert_eq!(
        req.parse_with_uninit_headers(&buf[..20], &mut two),
        Ok(Status::Partial)
    );
    assert_eq!(req.path, Some("/u"));
    assert_eq!(req.headers.len(), 0);

    let mut two = [MaybeUninit::<Header>::uninit(); 2];
    let mut req = Request::new(&mut []);
    assert_eq!(
        req.parse_with_uninit_headers(b"GET /u HTTP/1.3\r\n\r\n", &mut two),
        Err(Error::Version)
    );
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("new_starts_with_none_fields", new_starts_with_none_fields),
        ("simple_get_returns_body_offset", simple_get_returns_body_offset),
        ("head_with_headers_and_body", head_with_headers_and_body),
        ("lf_only_line_endings", lf_only_line_endings),
        ("leading_empty_lines_are_skipped", leading_empty_lines_are_skipped),
        ("empty_buffer_is_partial", empty_buffer_is_partial),
        ("every_strict_prefix_is_partial", every_strict_prefix_is_partial),
        ("partial_exposes_fields_parsed_so_far", partial_exposes_fields_parsed_so_far),
        ("method_tokens", method_tokens),
        ("invalid_method_is_token_error", invalid_method_is_token_error),
        ("path_values", path_values),
        ("invalid_path_is_token_error", invalid_path_is_token_error),
        ("version_values_and_errors", version_values_and_errors),
        ("request_line_end_errors", request_line_end_errors),
        ("header_count_edges", header_count_edges),
        ("header_values_are_trimmed", header_values_are_trimmed),
        ("header_errors", header_errors),
        ("reparse_sequence_on_one_request", reparse_sequence_on_one_request),
        ("parse_with_uninit_headers", parse_with_uninit_headers),
    ]
}
