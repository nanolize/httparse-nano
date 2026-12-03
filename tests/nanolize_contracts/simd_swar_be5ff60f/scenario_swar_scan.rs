// What the public parsers show for inputs whose header names, header values
// and request targets are scanned by the portable (SWAR) backend: lengths
// around the eight-byte block, every byte value, every prefix of a message.
use httparse::{parse_headers, Error, Header, ParserConfig, Request, Response, Status, EMPTY_HEADER};

fn err_name(e: Error) -> &'static str {
    match e {
        Error::HeaderName => "HeaderName",
        Error::HeaderValue => "HeaderValue",
        Error::NewLine => "NewLine",
        Error::Status => "Status",
        Error::Token => "Token",
        Error::TooManyHeaders => "TooManyHeaders",
        Error::Version => "Version",
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in bytes {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

fn show_headers(headers: &[Header<'_>]) -> String {
    let mut out = String::from("[");
    for (i, h) in headers.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&format!("{}={}", h.name, hex(h.value)));
    }
    out.push(']');
    out
}

fn show_status(result: Result<Status<usize>, Error>) -> String {
    match result {
        Ok(Status::Complete(used)) => format!("complete used={}", used),
        Ok(Status::Partial) => String::from("partial"),
        Err(e) => format!("error {}", err_name(e)),
    }
}

// One line for a bare header block.
fn headers_line(src: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 8];
    match parse_headers(src, &mut headers) {
        Ok(Status::Complete((used, parsed))) => {
            format!("complete used={} {}", used, show_headers(parsed))
        }
        Ok(Status::Partial) => String::from("partial"),
        Err(e) => format!("error {}", err_name(e)),
    }
}

// One line for a request, parsed with the given configuration.
fn request_line(config: &ParserConfig, src: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 8];
    let mut req = Request::new(&mut headers);
    let result = config.parse_request(&mut req, src);
    let listed = if matches!(result, Ok(Status::Complete(_))) {
        show_headers(req.headers)
    } else {
        String::from("-")
    };
    format!(
        "{} method={:?} path={:?} version={:?} headers={}",
        show_status(result),
        req.method,
        req.path,
        req.version,
        listed
    )
}

// One line for a response, parsed with the given configuration.
fn response_line(config: &ParserConfig, src: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 8];
    let mut resp = Response::new(&mut headers);
    let result = config.parse_response(&mut resp, src);
    let listed = if matches!(result, Ok(Status::Complete(_))) {
        show_headers(resp.headers)
    } else {
        String::from("-")
    };
    format!(
        "{} version={:?} code={:?} reason={:?} headers={}",
        show_status(result),
        resp.version,
        resp.code,
        resp.reason,
        listed
    )
}

const TOKENS: &[u8] = b"Abcdefghijklmnopqrstuvwxyz0123456789-_.~!#$%&'*+^`|";

fn header_name_of_each_length_1_to_40() -> String {
    let mut out = String::new();
    for n in 1..=40usize {
        let mut src = TOKENS[..n].to_vec();
        src.extend_from_slice(b":v\n\n");
        out.push_str(&format!("n={} {}\n", n, headers_line(&src)));
    }
    out
}

fn header_name_of_each_length_without_colon() -> String {
    // The name runs to the end of the input, or to a line feed.
    let mut out = String::new();
    for n in 1..=24usize {
        let name = &TOKENS[..n];
        let mut ended = name.to_vec();
        ended.extend_from_slice(b"\n\n");
        out.push_str(&format!(
            "n={} at_end: {} | line_feed: {}\n",
            n,
            headers_line(name),
            headers_line(&ended)
        ));
    }
    out
}

fn header_value_of_each_length_0_to_40() -> String {
    let mut out = String::new();
    for n in 0..=40usize {
        let mut src = b"A:".to_vec();
        src.extend_from_slice(&TOKENS[..n]);
        src.extend_from_slice(b"\r\n\r\n");
        out.push_str(&format!("n={} {}\n", n, headers_line(&src)));
    }
    out
}

fn header_value_of_each_length_without_line_end() -> String {
    // The value runs to the end of the input, or to a lone carriage return.
    let mut out = String::new();
    for n in 1..=24usize {
        let mut src = b"A:".to_vec();
        src.extend_from_slice(&TOKENS[..n]);
        let mut cr = src.clone();
        cr.push(b'\r');
        let mut cr_x = cr.clone();
        cr_x.push(b'x');
        out.push_str(&format!(
            "n={} at_end: {} | cr: {} | cr_x: {}\n",
            n,
            headers_line(&src),
            headers_line(&cr),
            headers_line(&cr_x)
        ));
    }
    out
}

fn request_target_of_each_length_0_to_40() -> String {
    let config = ParserConfig::default();
    let mut out = String::new();
    for n in 0..=40usize {
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(&b"/abcdefghijklmnopqrstuvwxyz0123456789?a=b&c=d"[..n]);
        src.extend_from_slice(b" HTTP/1.1\r\n\r\n");
        out.push_str(&format!("n={} {}\n", n, request_line(&config, &src)));
    }
    out
}

fn request_target_of_each_length_at_end_of_input() -> String {
    let config = ParserConfig::default();
    let mut out = String::new();
    for n in 1..=24usize {
        let mut src = b"GET ".to_vec();
        src.extend_from_slice(&b"/abcdefghijklmnopqrstuvwxyz"[..n]);
        let mut spaced = src.clone();
        spaced.push(b' ');
        out.push_str(&format!(
            "n={} at_end: {} | space: {}\n",
            n,
            request_line(&config, &src),
            request_line(&config, &spaced)
        ));
    }
    out
}

fn header_name_with_each_byte_value_after_ten_bytes() -> String {
    let mut out = String::new();
    for x in 0..=255u8 {
        let mut src = b"Abcdefghij".to_vec();
        src.push(x);
        src.extend_from_slice(b"k:v\n\n");
        out.push_str(&format!("x={:02x} {}\n", x, headers_line(&src)));
    }
    out
}

fn header_value_with_each_byte_value_after_ten_bytes() -> String {
    let mut out = String::new();
    for x in 0..=255u8 {
        let mut src = b"A:vbcdefghij".to_vec();
        src.push(x);
        src.extend_from_slice(b"k\n\n");
        out.push_str(&format!("x={:02x} {}\n", x, headers_line(&src)));
    }
    out
}

fn request_target_with_each_byte_value_after_three_bytes() -> String {
    let config = ParserConfig::default();
    let mut out = String::new();
    for x in 0..=255u8 {
        let mut src = b"GET /ab".to_vec();
        src.push(x);
        src.extend_from_slice(b"cdefg H");
        let mut headers = [EMPTY_HEADER; 2];
        let mut req = Request::new(&mut headers);
        let result = config.parse_request(&mut req, &src);
        out.push_str(&format!(
            "x={:02x} {} path={:?}\n",
            x,
            show_status(result),
            req.path
        ));
    }
    out
}

fn header_value_with_a_tab_at_each_position() -> String {
    let mut out = String::new();
    for p in 0..14usize {
        let mut value = b"vwxyz012345678".to_vec();
        value[p] = b'\t';
        let mut src = b"A:".to_vec();
        src.extend_from_slice(&value);
        src.extend_from_slice(b"\n\n");
        out.push_str(&format!("p={} {}\n", p, headers_line(&src)));
    }
    out
}

fn header_value_with_del_or_nul_at_each_position() -> String {
    let mut out = String::new();
    for p in 0..14usize {
        let mut del = b"A:vwxyz012345678\n\n".to_vec();
        del[2 + p] = 0x7f;
        let mut nul = b"A:vwxyz012345678\n\n".to_vec();
        nul[2 + p] = 0x00;
        out.push_str(&format!(
            "p={} del: {} | nul: {}\n",
            p,
            headers_line(&del),
            headers_line(&nul)
        ));
    }
    out
}

fn every_prefix_of_a_request() -> String {
    let config = ParserConfig::default();
    let src = b"GET /abcdefghijk HTTP/1.1\r\nHost: example.org\r\nAccept: */*\r\n\r\n";
    let mut out = String::new();
    for n in 0..=src.len() {
        out.push_str(&format!("n={} {}\n", n, request_line(&config, &src[..n])));
    }
    out
}

fn every_prefix_of_a_response() -> String {
    let config = ParserConfig::default();
    let src = b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nServer: abc\r\n\r\n";
    let mut out = String::new();
    for n in 0..=src.len() {
        out.push_str(&format!("n={} {}\n", n, response_line(&config, &src[..n])));
    }
    out
}

fn response_with_spaces_after_header_name() -> String {
    let strict = ParserConfig::default();
    let mut lenient = ParserConfig::default();
    lenient.allow_spaces_after_header_name_in_responses(true);
    let mut out = String::new();
    for src in [
        &b"HTTP/1.1 200 OK\r\nAbc : v\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nAbcdefghijk \t : v\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nAbc d: v\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nAbcdefghijk "[..],
    ] {
        out.push_str(&format!(
            "strict: {}\nlenient: {}\n",
            response_line(&strict, src),
            response_line(&lenient, src)
        ));
    }
    out
}

fn response_with_folded_header_value() -> String {
    let strict = ParserConfig::default();
    let mut lenient = ParserConfig::default();
    lenient.allow_obsolete_multiline_headers_in_responses(true);
    let mut out = String::new();
    for src in [
        &b"HTTP/1.1 200 OK\r\nFolded: hello\r\n there\r\n\tagain and again\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nFolded:\r\n \r\n hello world\r\nNext: 1\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nFolded: hello\r\n th\x7fere\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nFolded: hello\r\n"[..],
    ] {
        out.push_str(&format!(
            "strict: {}\nlenient: {}\n",
            response_line(&strict, src),
            response_line(&lenient, src)
        ));
    }
    out
}

fn request_with_invalid_header_lines_ignored() -> String {
    let strict = ParserConfig::default();
    let mut lenient = ParserConfig::default();
    lenient.ignore_invalid_headers_in_requests(true);
    let mut out = String::new();
    for src in [
        &b"GET / HTTP/1.1\r\nBad Name: x\r\nGood: y\r\n\r\n"[..],
        &b"GET / HTTP/1.1\r\nGood: y\r\nBadname\x7f: z\r\nOk: 1\r\n\r\n"[..],
        &b"GET / HTTP/1.1\r\nVal: a\x01b\r\nOk: 1\r\n\r\n"[..],
        &b"GET / HTTP/1.1\r\nVal: abcdefghijkl\x7fm\r\nOk: 1\r\n\r\n"[..],
        &b"GET / HTTP/1.1\r\nVal: a\x00b\r\nOk: 1\r\n\r\n"[..],
    ] {
        out.push_str(&format!(
            "strict: {}\nlenient: {}\n",
            request_line(&strict, src),
            request_line(&lenient, src)
        ));
    }
    out
}

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("header_name_of_each_length_1_to_40", header_name_of_each_length_1_to_40),
        ("header_name_of_each_length_without_colon", header_name_of_each_length_without_colon),
        ("header_value_of_each_length_0_to_40", header_value_of_each_length_0_to_40),
        ("header_value_of_each_length_without_line_end", header_value_of_each_length_without_line_end),
        ("request_target_of_each_length_0_to_40", request_target_of_each_length_0_to_40),
        ("request_target_of_each_length_at_end_of_input", request_target_of_each_length_at_end_of_input),
        ("header_name_with_each_byte_value_after_ten_bytes", header_name_with_each_byte_value_after_ten_bytes),
        ("header_value_with_each_byte_value_after_ten_bytes", header_value_with_each_byte_value_after_ten_bytes),
        ("request_target_with_each_byte_value_after_three_bytes", request_target_with_each_byte_value_after_three_bytes),
        ("header_value_with_a_tab_at_each_position", header_value_with_a_tab_at_each_position),
        ("header_value_with_del_or_nul_at_each_position", header_value_with_del_or_nul_at_each_position),
        ("every_prefix_of_a_request", every_prefix_of_a_request),
        ("every_prefix_of_a_response", every_prefix_of_a_response),
        ("response_with_spaces_after_header_name", response_with_spaces_after_header_name),
        ("response_with_folded_header_value", response_with_folded_header_value),
        ("request_with_invalid_header_lines_ignored", request_with_invalid_header_lines_ignored),
    ]
}
