// ParserConfig of the httparse crate: its setters and getters, and what each relaxation
// changes in parse_request and parse_response.
use httparse::{Error, Header, ParserConfig, Request, Response, Status, EMPTY_HEADER};
use std::mem::MaybeUninit;

type Headers = Vec<(String, Vec<u8>)>;

fn pair(name: &str, value: &[u8]) -> (String, Vec<u8>) {
    (name.to_string(), value.to_vec())
}

// (result, method, path, version, headers of a complete parse)
fn request(
    config: &ParserConfig,
    buf: &[u8],
) -> (httparse::Result<usize>, Option<String>, Option<String>, Option<u8>, Headers) {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    let status = config.parse_request(&mut req, buf);
    let hs = if matches!(status, Ok(Status::Complete(_))) {
        req.headers.iter().map(|h| (h.name.to_string(), h.value.to_vec())).collect()
    } else {
        Vec::new()
    };
    (
        status,
        req.method.map(|s| s.to_string()),
        req.path.map(|s| s.to_string()),
        req.version,
        hs,
    )
}

// (result, version, code, reason, headers of a complete parse)
fn response(
    config: &ParserConfig,
    buf: &[u8],
) -> (httparse::Result<usize>, Option<u8>, Option<u16>, Option<String>, Headers) {
    let mut headers = [EMPTY_HEADER; 4];
    let mut res = Response::new(&mut headers);
    let status = config.parse_response(&mut res, buf);
    let hs = if matches!(status, Ok(Status::Complete(_))) {
        res.headers.iter().map(|h| (h.name.to_string(), h.value.to_vec())).collect()
    } else {
        Vec::new()
    };
    (status, res.version, res.code, res.reason.map(|s| s.to_string()), hs)
}

fn getters_follow_setters() {
    let mut config = ParserConfig::default();
    assert!(!config.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(!config.multiple_spaces_in_response_status_delimiters_are_allowed());
    assert!(!config.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(!config.space_before_first_header_name_are_allowed());

    // Each setter changes its own flag only.
    config.allow_multiple_spaces_in_request_line_delimiters(true);
    assert!(config.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(!config.multiple_spaces_in_response_status_delimiters_are_allowed());
    assert!(!config.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(!config.space_before_first_header_name_are_allowed());

    config.allow_multiple_spaces_in_response_status_delimiters(true);
    assert!(config.multiple_spaces_in_response_status_delimiters_are_allowed());
    assert!(!config.obsolete_multiline_headers_in_responses_are_allowed());

    config.allow_obsolete_multiline_headers_in_responses(true);
    assert!(config.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(!config.space_before_first_header_name_are_allowed());

    config.allow_space_before_first_header_name(true);
    assert!(config.space_before_first_header_name_are_allowed());

    // The setters without a getter leave the others alone.
    config.allow_spaces_after_header_name_in_responses(true);
    config.ignore_invalid_headers_in_responses(true);
    config.ignore_invalid_headers_in_requests(true);
    assert!(config.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(config.multiple_spaces_in_response_status_delimiters_are_allowed());
    assert!(config.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(config.space_before_first_header_name_are_allowed());

    // And back to false.
    config.allow_multiple_spaces_in_request_line_delimiters(false);
    assert!(!config.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(config.multiple_spaces_in_response_status_delimiters_are_allowed());
    config.allow_multiple_spaces_in_response_status_delimiters(false);
    assert!(!config.multiple_spaces_in_response_status_delimiters_are_allowed());
    config.allow_obsolete_multiline_headers_in_responses(false);
    assert!(!config.obsolete_multiline_headers_in_responses_are_allowed());
    config.allow_space_before_first_header_name(false);
    assert!(!config.space_before_first_header_name_are_allowed());
}

fn setters_chain_and_clone_keeps_values() {
    let mut config = ParserConfig::default();
    let chained: &mut ParserConfig = config
        .allow_spaces_after_header_name_in_responses(true)
        .allow_multiple_spaces_in_request_line_delimiters(true)
        .allow_multiple_spaces_in_response_status_delimiters(false)
        .allow_obsolete_multiline_headers_in_responses(true)
        .allow_space_before_first_header_name(false)
        .ignore_invalid_headers_in_responses(true)
        .ignore_invalid_headers_in_requests(true);
    assert!(chained.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(!chained.multiple_spaces_in_response_status_delimiters_are_allowed());
    assert!(chained.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(!chained.space_before_first_header_name_are_allowed());

    let copy = config.clone();
    config.allow_multiple_spaces_in_request_line_delimiters(false);
    assert!(copy.multiple_spaces_in_request_line_delimiters_are_allowed());
    assert!(copy.obsolete_multiline_headers_in_responses_are_allowed());
    assert!(!config.multiple_spaces_in_request_line_delimiters_are_allowed());
    // The clone carries the flags that have no getter too.
    let (status, ..) = response(&copy, b"HTTP/1.1 200 OK\r\nA : b\r\n\r\n");
    assert_eq!(status, Ok(Status::Complete(26)));
}

fn default_config_parses_like_parse() {
    let config = ParserConfig::default();
    let (status, method, path, version, headers) =
        request(&config, b"GET /a HTTP/1.1\r\nHost: h\r\n\r\nbody");
    assert_eq!(status, Ok(Status::Complete(28)));
    assert_eq!(method.as_deref(), Some("GET"));
    assert_eq!(path.as_deref(), Some("/a"));
    assert_eq!(version, Some(1));
    assert_eq!(headers, vec![pair("Host", b"h")]);

    let (status, version, code, reason, headers) =
        response(&config, b"HTTP/1.0 404 Not Found\r\nA: b\r\n\r\nbody");
    assert_eq!(status, Ok(Status::Complete(32)));
    assert_eq!(version, Some(0));
    assert_eq!(code, Some(404));
    assert_eq!(reason.as_deref(), Some("Not Found"));
    assert_eq!(headers, vec![pair("A", b"b")]);

    assert_eq!(request(&config, b"GET /a HTT").0, Ok(Status::Partial));
    assert_eq!(response(&config, b"HTTP/1.1 2").0, Ok(Status::Partial));
}

fn multiple_spaces_in_request_line() {
    let buf: &[u8] = b"GET   /foo    HTTP/1.1\r\n\r\n";
    let strict = ParserConfig::default();
    let (status, method, path, version, _) = request(&strict, buf);
    assert_eq!(status, Err(Error::Token));
    assert_eq!((method.as_deref(), path, version), (Some("GET"), None, None));

    let mut relaxed = ParserConfig::default();
    relaxed.allow_multiple_spaces_in_request_line_delimiters(true);
    let (status, method, path, version, _) = request(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(26)));
    assert_eq!(method.as_deref(), Some("GET"));
    assert_eq!(path.as_deref(), Some("/foo"));
    assert_eq!(version, Some(1));

    // Single spaces still parse, and the buffer may end inside the run of spaces.
    assert_eq!(request(&relaxed, b"GET /foo HTTP/1.1\r\n\r\n").0, Ok(Status::Complete(21)));
    assert_eq!(request(&relaxed, b"GET   ").0, Ok(Status::Partial));
    assert_eq!(request(&relaxed, b"GET /foo   ").0, Ok(Status::Partial));
    // Other whitespace is not a delimiter, and the line end is as strict as before.
    assert_eq!(request(&relaxed, b"GET\t/foo HTTP/1.1\r\n\r\n").0, Err(Error::Token));
    assert_eq!(request(&relaxed, b"GET /foo\t HTTP/1.1\r\n\r\n").0, Err(Error::Token));
    assert_eq!(request(&relaxed, b"GET  \x0c/foo HTTP/1.1\r\n\r\n").0, Err(Error::Token));
    assert_eq!(request(&relaxed, b"GET /foo HTTP/1.1  \r\n\r\n").0, Err(Error::NewLine));
    // The response flag does not relax requests.
    let mut other = ParserConfig::default();
    other.allow_multiple_spaces_in_response_status_delimiters(true);
    assert_eq!(request(&other, buf).0, Err(Error::Token));
}

fn multiple_spaces_in_status_line() {
    let buf: &[u8] = b"HTTP/1.1   200  OK\r\n\r\n";
    let strict = ParserConfig::default();
    let (status, version, code, reason, _) = response(&strict, buf);
    assert_eq!(status, Err(Error::Status));
    assert_eq!((version, code, reason), (Some(1), None, None));

    let mut relaxed = ParserConfig::default();
    relaxed.allow_multiple_spaces_in_response_status_delimiters(true);
    let (status, version, code, reason, _) = response(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(22)));
    assert_eq!(version, Some(1));
    assert_eq!(code, Some(200));
    assert_eq!(reason.as_deref(), Some("OK"));

    // Spaces before a missing reason are skipped; spaces inside the code are not.
    let (status, _, code, reason, _) = response(&relaxed, b"HTTP/1.1  200   \r\n\r\n");
    assert_eq!(status, Ok(Status::Complete(20)));
    assert_eq!(code, Some(200));
    assert_eq!(reason.as_deref(), Some(""));
    assert_eq!(response(&relaxed, b"HTTP/1.1 2 00 OK\r\n\r\n").0, Err(Error::Status));
    assert_eq!(response(&relaxed, b"HTTP/1.1 \t200 OK\r\n\r\n").0, Err(Error::Status));
    assert_eq!(response(&relaxed, b"HTTP/1.1   ").0, Ok(Status::Partial));
    // The request flag does not relax responses.
    let mut other = ParserConfig::default();
    other.allow_multiple_spaces_in_request_line_delimiters(true);
    assert_eq!(response(&other, buf).0, Err(Error::Status));
}

fn spaces_after_header_name_in_responses() {
    let buf: &[u8] =
        b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Credentials : true\r\nTabbed\t \t: x\r\nBread: baguette\r\n\r\n";
    assert_eq!(response(&ParserConfig::default(), buf).0, Err(Error::HeaderName));

    let mut relaxed = ParserConfig::default();
    relaxed.allow_spaces_after_header_name_in_responses(true);
    let (status, _, _, _, headers) = response(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(buf.len())));
    assert_eq!(status, Ok(Status::Complete(91)));
    assert_eq!(
        headers,
        vec![
            pair("Access-Control-Allow-Credentials", b"true"),
            pair("Tabbed", b"x"),
            pair("Bread", b"baguette"),
        ]
    );
    // Whitespace must still be followed by the colon, and a name is still required.
    assert_eq!(
        response(&relaxed, b"HTTP/1.1 200 OK\r\nBread baguette: x\r\n\r\n").0,
        Err(Error::HeaderName)
    );
    assert_eq!(
        response(&relaxed, b"HTTP/1.1 200 OK\r\n : x\r\n\r\n").0,
        Err(Error::HeaderName)
    );
    assert_eq!(response(&relaxed, b"HTTP/1.1 200 OK\r\nBread  ").0, Ok(Status::Partial));
    // Requests are not relaxed by it.
    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\nHost : localhost\r\n\r\n").0,
        Err(Error::HeaderName)
    );
}

fn obsolete_multiline_headers_in_responses() {
    let mut relaxed = ParserConfig::default();
    relaxed.allow_obsolete_multiline_headers_in_responses(true);

    let buf: &[u8] = b"HTTP/1.1 200 OK\r\nFolded-Header: hello\r\n there \r\n\r\n";
    assert_eq!(response(&ParserConfig::default(), buf).0, Err(Error::HeaderName));
    let (status, _, _, _, headers) = response(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(buf.len())));
    assert_eq!(headers, vec![pair("Folded-Header", b"hello\r\n there")]);

    // Folding right after the colon, with tabs, over LF line ends and in an empty value.
    let (status, _, _, _, headers) = response(
        &relaxed,
        b"HTTP/1.1 200 OK\r\nStart: \r\n \r\n \thello there\r\nMid: a\n\tb\n c\r\nNone:   \r\n \r\n \r\n\r\n",
    );
    assert_eq!(status, Ok(Status::Complete(76)));
    assert_eq!(
        headers,
        vec![
            pair("Start", b"hello there"),
            pair("Mid", b"a\n\tb\n c"),
            pair("None", b""),
        ]
    );

    // Whether a line is folded shows only with the next byte.
    assert_eq!(response(&relaxed, b"HTTP/1.1 200 OK\r\nA: b\r\n").0, Ok(Status::Partial));
    assert_eq!(response(&relaxed, b"HTTP/1.1 200 OK\r\nA: b\r\n c").0, Ok(Status::Partial));
    // Requests are not relaxed by it.
    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\nFolded-Header: hello\r\n there\r\n\r\n").0,
        Err(Error::HeaderName)
    );
}

fn space_before_first_header_name() {
    let mut relaxed = ParserConfig::default();
    relaxed.allow_space_before_first_header_name(true);

    let buf: &[u8] = b"HTTP/1.1 200 OK\r\n Space-Before-Header: hello there\r\n\r\n";
    assert_eq!(response(&ParserConfig::default(), buf).0, Err(Error::HeaderName));
    let (status, version, code, reason, headers) = response(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(buf.len())));
    assert_eq!(version, Some(1));
    assert_eq!(code, Some(200));
    assert_eq!(reason.as_deref(), Some("OK"));
    assert_eq!(headers, vec![pair("Space-Before-Header", b"hello there")]);

    // It holds for requests too, for tabs and for several of them.
    let buf: &[u8] = b"GET / HTTP/1.1\r\n \t  Host: h\r\nB: c\r\n\r\n";
    assert_eq!(request(&ParserConfig::default(), buf).0, Err(Error::HeaderName));
    let (status, _, _, _, headers) = request(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(buf.len())));
    assert_eq!(headers, vec![pair("Host", b"h"), pair("B", b"c")]);

    // Only before the first header.
    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\nHost: h\r\n B: c\r\n\r\n").0,
        Err(Error::HeaderName)
    );
    assert_eq!(
        response(&relaxed, b"HTTP/1.1 200 OK\r\nA: b\r\n\tC: d\r\n\r\n").0,
        Err(Error::HeaderName)
    );
    // Whitespace followed directly by the end of the head.
    let (status, _, _, _, headers) = response(&relaxed, b"HTTP/1.1 200 OK\r\n  \r\n");
    assert_eq!(status, Ok(Status::Complete(21)));
    assert_eq!(headers, Headers::new());
}

fn ignore_invalid_headers_in_responses() {
    let mut relaxed = ParserConfig::default();
    relaxed.ignore_invalid_headers_in_responses(true);

    let buf: &[u8] = b"HTTP/1.1 200 OK\r\n: hello\r\nBread: baguette\r\n\r\n";
    assert_eq!(response(&ParserConfig::default(), buf).0, Err(Error::HeaderName));
    let (status, version, code, reason, headers) = response(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(45)));
    assert_eq!((version, code, reason.as_deref()), (Some(1), Some(200), Some("OK")));
    assert_eq!(headers, vec![pair("Bread", b"baguette")]);

    // Every kind of ignorable line between two good headers.
    let (status, _, _, _, headers) = response(
        &relaxed,
        b"HTTP/1.1 200 OK\r\nFirst: 1\r\nSpace Name: x\r\nSpace : y\r\nNoColon\r\nBad(char): z\r\nCtl: a\x01b\r\nFold: f\r\n more\r\nLast: 2\n\n",
    );
    assert_eq!(status, Ok(Status::Complete(111)));
    assert_eq!(
        headers,
        vec![pair("First", b"1"), pair("Fold", b"f"), pair("Last", b"2")]
    );

    // NUL and a lone CR are never ignored, also while skipping the rest of a bad line.
    let fatal: [(&[u8], Error); 5] = [
        (b"HTTP/1.1 200 OK\r\nBr\x00ead: baguette\r\nA: b\r\n\r\n", Error::HeaderName),
        (b"HTTP/1.1 200 OK\r\nBr\read: baguette\r\nA: b\r\n\r\n", Error::HeaderName),
        (b"HTTP/1.1 200 OK\r\nBread: bag\x00uette\r\nA: b\r\n\r\n", Error::HeaderValue),
        (b"HTTP/1.1 200 OK\r\nBread: bag\ruette\r\nA: b\r\n\r\n", Error::HeaderValue),
        (b"HTTP/1.1 200 OK\r\nBr ead: bag\x00uette\r\nA: b\r\n\r\n", Error::HeaderName),
    ];
    for (buf, err) in fatal {
        assert_eq!(response(&relaxed, buf).0, Err(err), "{:?}", buf);
    }
    // A bad line that has not ended yet.
    assert_eq!(
        response(&relaxed, b"HTTP/1.1 200 OK\r\nBr ead: baguette").0,
        Ok(Status::Partial)
    );
    // Ignored lines take no slot.
    let mut one = [EMPTY_HEADER; 1];
    let mut res = Response::new(&mut one);
    assert_eq!(
        relaxed.parse_response(&mut res, b"HTTP/1.1 200 OK\r\n: a\r\n: b\r\nC: d\r\n: e\r\n\r\n"),
        Ok(Status::Complete(40))
    );
    assert_eq!(res.headers.len(), 1);
    assert_eq!(res.headers[0], Header { name: "C", value: b"d" });
    // Requests are not relaxed by the response flag.
    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\n: hello\r\nBread: baguette\r\n\r\n").0,
        Err(Error::HeaderName)
    );
}

fn ignore_invalid_headers_in_requests() {
    let mut relaxed = ParserConfig::default();
    relaxed.ignore_invalid_headers_in_requests(true);

    let buf: &[u8] = b"GET / HTTP/1.1\r\n: hello\r\nBread: baguette\r\n\r\n";
    assert_eq!(request(&ParserConfig::default(), buf).0, Err(Error::HeaderName));
    let (status, method, path, version, headers) = request(&relaxed, buf);
    assert_eq!(status, Ok(Status::Complete(44)));
    assert_eq!(method.as_deref(), Some("GET"));
    assert_eq!(path.as_deref(), Some("/"));
    assert_eq!(version, Some(1));
    assert_eq!(headers, vec![pair("Bread", b"baguette")]);

    let (status, _, _, _, headers) = request(
        &relaxed,
        b"GET / HTTP/1.1\r\nHost : localhost\r\nFolded: a\r\n b\r\nGood: yes\r\n\r\n",
    );
    assert_eq!(status, Ok(Status::Complete(62)));
    assert_eq!(headers, vec![pair("Folded", b"a"), pair("Good", b"yes")]);

    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\nHo\x00st: a\r\nGood: yes\r\n\r\n").0,
        Err(Error::HeaderName)
    );
    assert_eq!(
        request(&relaxed, b"GET / HTTP/1.1\r\nHost: a\x00\r\nGood: yes\r\n\r\n").0,
        Err(Error::HeaderValue)
    );
    // Responses are not relaxed by the request flag.
    assert_eq!(
        response(&relaxed, b"HTTP/1.1 200 OK\r\n: hello\r\nBread: baguette\r\n\r\n").0,
        Err(Error::HeaderName)
    );
}

fn parse_request_with_uninit_headers() {
    let mut config = ParserConfig::default();
    config.allow_multiple_spaces_in_request_line_delimiters(true);
    let buf: &[u8] = b"PUT  /up  HTTP/1.0\r\nHost: foo.com\r\nAccept: */*\r\n\r\nbody";

    let mut uninit = [MaybeUninit::<Header>::uninit(); 4];
    let mut req = Request::new(&mut []);
    assert_eq!(
        config.parse_request_with_uninit_headers(&mut req, buf, &mut uninit),
        Ok(Status::Complete(50))
    );
    assert_eq!(req.method, Some("PUT"));
    assert_eq!(req.path, Some("/up"));
    assert_eq!(req.version, Some(0));
    assert_eq!(req.headers.len(), 2);
    assert_eq!(req.headers[0], Header { name: "Host", value: b"foo.com" });
    assert_eq!(req.headers[1], Header { name: "Accept", value: b"*/*" });

    let mut one = [MaybeUninit::<Header>::uninit(); 1];
    let mut req = Request::new(&mut []);
    assert_eq!(
        config.parse_request_with_uninit_headers(&mut req, buf, &mut one),
        Err(Error::TooManyHeaders)
    );

    let mut two = [MaybeUninit::<Header>::uninit(); 2];
    let mut req = Request::new(&mut []);
    assert_eq!(
        ParserConfig::default().parse_request_with_uninit_headers(&mut req, buf, &mut two),
        Err(Error::Token)
    );
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("getters_follow_setters", getters_follow_setters),
        ("setters_chain_and_clone_keeps_values", setters_chain_and_clone_keeps_values),
        ("default_config_parses_like_parse", default_config_parses_like_parse),
        ("multiple_spaces_in_request_line", multiple_spaces_in_request_line),
        ("multiple_spaces_in_status_line", multiple_spaces_in_status_line),
        ("spaces_after_header_name_in_responses", spaces_after_header_name_in_responses),
        ("obsolete_multiline_headers_in_responses", obsolete_multiline_headers_in_responses),
        ("space_before_first_header_name", space_before_first_header_name),
        ("ignore_invalid_headers_in_responses", ignore_invalid_headers_in_responses),
        ("ignore_invalid_headers_in_requests", ignore_invalid_headers_in_requests),
        ("parse_request_with_uninit_headers", parse_request_with_uninit_headers),
    ]
}
