// The public types of the httparse crate root: Error, InvalidChunkSize, Status, Result,
// Header and EMPTY_HEADER.
use httparse::{Error, Header, InvalidChunkSize, Request, Response, Status, EMPTY_HEADER};

fn error_display_texts() {
    let texts = [
        (Error::HeaderName, "invalid header name"),
        (Error::HeaderValue, "invalid header value"),
        (Error::NewLine, "invalid new line"),
        (Error::Status, "invalid response status"),
        (Error::Token, "invalid token"),
        (Error::TooManyHeaders, "too many headers"),
        (Error::Version, "invalid HTTP version"),
    ];
    for (err, text) in texts {
        assert_eq!(err.to_string(), text);
        assert_eq!(format!("<{}>", err), format!("<{}>", text));
    }
}

fn error_debug_copy_and_equality() {
    let names = [
        (Error::HeaderName, "HeaderName"),
        (Error::HeaderValue, "HeaderValue"),
        (Error::NewLine, "NewLine"),
        (Error::Status, "Status"),
        (Error::Token, "Token"),
        (Error::TooManyHeaders, "TooManyHeaders"),
        (Error::Version, "Version"),
    ];
    for (i, (err, name)) in names.iter().enumerate() {
        assert_eq!(format!("{:?}", err), *name);
        let copy = *err;
        assert_eq!(copy, *err);
        for (j, (other, _)) in names.iter().enumerate() {
            assert_eq!(err == other, i == j);
        }
    }
}

fn errors_come_out_of_the_parsers_with_their_text() {
    let mut headers = [EMPTY_HEADER; 1];
    let mut req = Request::new(&mut headers);
    let err = req.parse(b"GET / HTTP/9.9\r\n\r\n").unwrap_err();
    assert_eq!(err, Error::Version);
    assert_eq!(err.to_string(), "invalid HTTP version");
    let err = req.parse(b"GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\n\r\n").unwrap_err();
    assert_eq!(err, Error::TooManyHeaders);
    assert_eq!(err.to_string(), "too many headers");

    let mut headers = [EMPTY_HEADER; 1];
    let mut res = Response::new(&mut headers);
    let err = res.parse(b"HTTP/1.1 abc\r\n\r\n").unwrap_err();
    assert_eq!(err, Error::Status);
    assert_eq!(err.to_string(), "invalid response status");

    let err = httparse::parse_chunk_size(b"xyz\r\n").unwrap_err();
    assert_eq!(err, InvalidChunkSize);
    assert_eq!(err.to_string(), "invalid chunk size");
    assert_eq!(format!("{:?}", err), "InvalidChunkSize");
}

fn status_predicates_and_unwrap() {
    let complete: Status<usize> = Status::Complete(7);
    assert!(complete.is_complete());
    assert!(!complete.is_partial());
    assert_eq!(complete.unwrap(), 7);

    let partial: Status<usize> = Status::Partial;
    assert!(!partial.is_complete());
    assert!(partial.is_partial());

    let text: Status<&str> = Status::Complete("x");
    assert!(text.is_complete());
    assert_eq!(text.unwrap(), "x");
    let unit: Status<()> = Status::Complete(());
    assert!(unit.is_complete());
    assert!(!unit.is_partial());
}

fn status_of_a_parse() {
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    let result: httparse::Result<usize> = req.parse(b"GET / HTTP/1.1\r\n");
    let status = result.unwrap();
    assert!(status.is_partial());
    assert!(!status.is_complete());
    assert_eq!(status, Status::Partial);

    let status = req.parse(b"GET / HTTP/1.1\r\n\r\nbody").unwrap();
    assert!(status.is_complete());
    assert!(!status.is_partial());
    assert_eq!(status, Status::Complete(18));
    assert_ne!(status, Status::Complete(19));
    assert_ne!(status, Status::Partial);
    assert_eq!(status.unwrap(), 18);

    let chunk = httparse::parse_chunk_size(b"1a\r\n").unwrap();
    assert!(chunk.is_complete());
    assert_eq!(chunk.unwrap(), (4, 26));
}

fn status_debug_and_copy() {
    let complete: Status<u8> = Status::Complete(3);
    let copy = complete;
    assert_eq!(copy, complete);
    assert_eq!(format!("{:?}", complete), "Complete(3)");
    let partial: Status<u8> = Status::Partial;
    assert_eq!(format!("{:?}", partial), "Partial");
    let ok: httparse::Result<usize> = Ok(Status::Complete(5));
    assert_eq!(format!("{:?}", ok), "Ok(Complete(5))");
    let err: httparse::Result<usize> = Err(Error::Token);
    assert_eq!(format!("{:?}", err), "Err(Token)");
}

fn header_debug_shows_text_or_bytes() {
    let text = Header { name: "Host", value: b"foo.bar" };
    assert_eq!(format!("{:?}", text), "Header { name: \"Host\", value: \"foo.bar\" }");
    let bytes = Header { name: "X-Bin", value: b"\xff\x00a" };
    assert_eq!(format!("{:?}", bytes), "Header { name: \"X-Bin\", value: [255, 0, 97] }");
    assert_eq!(format!("{:?}", EMPTY_HEADER), "Header { name: \"\", value: \"\" }");
    let quoted = Header { name: "Q", value: b"a\"b\tc\xc3\xa9" };
    assert_eq!(format!("{:?}", quoted), "Header { name: \"Q\", value: \"a\\\"b\\tc\u{e9}\" }");

    // A parsed header prints the same way.
    let mut headers = [EMPTY_HEADER; 2];
    let (_, parsed) = httparse::parse_headers(b"A: b c\r\nD: \xfe\r\n\r\n", &mut headers)
        .unwrap()
        .unwrap();
    assert_eq!(
        format!("{:?}", parsed),
        "[Header { name: \"A\", value: \"b c\" }, Header { name: \"D\", value: [254] }]"
    );
    assert_eq!(
        format!("{:#?}", parsed[0]),
        "Header {\n    name: \"A\",\n    value: \"b c\",\n}"
    );
}

fn empty_header_and_header_equality() {
    assert_eq!(EMPTY_HEADER.name, "");
    assert_eq!(EMPTY_HEADER.value, b"");
    assert_eq!(EMPTY_HEADER, Header { name: "", value: &[] });

    let a = Header { name: "A", value: b"1" };
    let copy = a;
    assert_eq!(a, copy);
    assert_ne!(a, Header { name: "A", value: b"2" });
    assert_ne!(a, Header { name: "a", value: b"1" });
    assert_ne!(a, EMPTY_HEADER);

    // Slots that a parse did not fill stay as they were given.
    let mut headers = [EMPTY_HEADER; 3];
    let parsed = httparse::parse_headers(b"A: 1\r\n\r\n", &mut headers);
    assert_eq!(parsed, Ok(Status::Complete((8, &[a][..]))));
    assert_eq!(headers, [a, EMPTY_HEADER, EMPTY_HEADER]);
}

fn request_and_response_debug_and_equality() {
    let mut h1 = [EMPTY_HEADER; 1];
    let mut h2 = [EMPTY_HEADER; 1];
    let mut a = Request::new(&mut h1);
    let b = Request::new(&mut h2);
    assert_eq!(a, b);
    assert_eq!(
        format!("{:?}", a),
        "Request { method: None, path: None, version: None, headers: [Header { name: \"\", value: \"\" }] }"
    );
    assert_eq!(a.parse(b"GET /p HTTP/1.0\r\nK: v\r\n\r\n"), Ok(Status::Complete(25)));
    assert_ne!(a, b);
    assert_eq!(
        format!("{:?}", a),
        "Request { method: Some(\"GET\"), path: Some(\"/p\"), version: Some(0), headers: [Header { name: \"K\", value: \"v\" }] }"
    );

    let mut h3 = [EMPTY_HEADER; 0];
    let mut res = Response::new(&mut h3);
    assert_eq!(
        format!("{:?}", res),
        "Response { version: None, code: None, reason: None, headers: [] }"
    );
    assert_eq!(res.parse(b"HTTP/1.1 204 No Content\r\n\r\n"), Ok(Status::Complete(27)));
    assert_eq!(
        format!("{:?}", res),
        "Response { version: Some(1), code: Some(204), reason: Some(\"No Content\"), headers: [] }"
    );
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("error_display_texts", error_display_texts),
        ("error_debug_copy_and_equality", error_debug_copy_and_equality),
        ("errors_come_out_of_the_parsers_with_their_text", errors_come_out_of_the_parsers_with_their_text),
        ("status_predicates_and_unwrap", status_predicates_and_unwrap),
        ("status_of_a_parse", status_of_a_parse),
        ("status_debug_and_copy", status_debug_and_copy),
        ("header_debug_shows_text_or_bytes", header_debug_shows_text_or_bytes),
        ("empty_header_and_header_equality", empty_header_and_header_equality),
        ("request_and_response_debug_and_equality", request_and_response_debug_and_equality),
    ]
}
