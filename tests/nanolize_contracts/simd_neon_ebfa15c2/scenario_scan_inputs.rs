// Inputs for the vectored scans of request targets, header names and header values,
// given through httparse::Request::parse, httparse::parse_headers and
// httparse::ParserConfig::parse_response. Each case returns what the parser showed.

use httparse::{parse_headers, Error, ParserConfig, Request, Response, Status, EMPTY_HEADER};

/// One letter for a result: C complete, P partial, and one for each error.
fn letter<T>(result: &httparse::Result<T>) -> char {
    match result {
        Ok(Status::Complete(_)) => 'C',
        Ok(Status::Partial) => 'P',
        Err(Error::HeaderName) => 'N',
        Err(Error::HeaderValue) => 'H',
        Err(Error::NewLine) => 'L',
        Err(Error::Status) => 'S',
        Err(Error::Token) => 'T',
        Err(Error::TooManyHeaders) => 'M',
        Err(Error::Version) => 'V',
    }
}

fn request_letter(buf: &[u8]) -> char {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    letter(&req.parse(buf))
}

fn headers_letter(buf: &[u8]) -> char {
    let mut headers = [EMPTY_HEADER; 4];
    letter(&parse_headers(buf, &mut headers))
}

fn request_debug(buf: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 6];
    let mut req = Request::new(&mut headers);
    let result = req.parse(buf);
    format!("{:?} {:?}", result, req)
}

fn headers_debug(buf: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 6];
    format!("{:?}", parse_headers(buf, &mut headers))
}

/// 256 letters, one for each byte value put at `offset` of a field of `len` bytes.
fn byte_table(prefix: &[u8], first: u8, offset: usize, len: usize, suffix: &[u8], show: fn(&[u8]) -> char) -> String {
    let mut out = String::new();
    for b in 0..=255u8 {
        let mut buf = prefix.to_vec();
        for i in 0..len {
            buf.push(if i == offset { b } else if i == 0 { first } else { b'_' });
        }
        buf.extend_from_slice(suffix);
        out.push(show(&buf));
    }
    out
}

fn uri_each_byte_at_offset_10_of_16() -> String {
    byte_table(b"GET ", b'/', 10, 16, b" HTTP/1.1\r\n\r\n", request_letter)
}

fn uri_each_byte_at_offset_15_of_16() -> String {
    byte_table(b"GET ", b'/', 15, 16, b" HTTP/1.1\r\n\r\n", request_letter)
}

fn uri_each_byte_at_offset_16_of_40() -> String {
    byte_table(b"GET ", b'/', 16, 40, b" HTTP/1.1\r\n\r\n", request_letter)
}

fn uri_each_byte_at_offset_37_of_40() -> String {
    byte_table(b"GET ", b'/', 37, 40, b" HTTP/1.1\r\n\r\n", request_letter)
}

fn header_name_each_byte_at_offset_10_of_17() -> String {
    byte_table(b"", b'N', 10, 17, b": v\r\n\r\n", headers_letter)
}

fn header_name_each_byte_at_offset_16_of_17() -> String {
    byte_table(b"", b'N', 16, 17, b": v\r\n\r\n", headers_letter)
}

fn header_name_each_byte_at_offset_38_of_41() -> String {
    byte_table(b"", b'N', 38, 41, b": v\r\n\r\n", headers_letter)
}

fn header_value_each_byte_at_offset_10_of_17() -> String {
    byte_table(b"X: ", b'v', 10, 17, b"\r\n\r\n", headers_letter)
}

fn header_value_each_byte_at_offset_16_of_17() -> String {
    byte_table(b"X: ", b'v', 16, 17, b"\r\n\r\n", headers_letter)
}

fn header_value_each_byte_at_offset_38_of_41() -> String {
    byte_table(b"X: ", b'v', 38, 41, b"\r\n\r\n", headers_letter)
}

fn uri_space_at_each_offset_0_to_47() -> String {
    let mut out = String::new();
    for at in 0..48usize {
        let mut uri = vec![b'u'; 48];
        uri[at] = b' ';
        let mut buf = b"GET ".to_vec();
        buf.extend_from_slice(&uri);
        buf.extend_from_slice(b" HTTP/1.1\r\n\r\n");
        let mut headers = [EMPTY_HEADER; 1];
        let mut req = Request::new(&mut headers);
        let result = req.parse(&buf);
        out.push_str(&format!("{}:{:?}:{:?}\n", at, result, req.path.map(|p| p.len())));
    }
    out
}

fn request_cut_at_each_length() -> String {
    let buf = b"GET /a/long/request/target?with=a&query=string HTTP/1.1\r\n\
        A-Header-Name-Longer-Than-Sixteen: a value longer than sixteen bytes\r\n\r\n";
    let mut out = String::new();
    for cut in 0..=buf.len() {
        out.push(request_letter(&buf[..cut]));
    }
    out
}

fn request_with_long_target_names_and_values() -> String {
    request_debug(
        b"GET /a/long/request/target/of/more/than/thirty-two/bytes?q=1 HTTP/1.1\r\n\
        A-Header-Name-Longer-Than-Sixteen: a value longer than sixteen bytes, and then some\r\n\
        Short: s\r\n\
        Exactly-16-Bytes: exactly-16-bytes\r\n\r\n",
    )
}

fn request_target_with_multibyte_utf8() -> String {
    request_debug("GET /caf\u{e9}/\u{4e2d}\u{6587}/\u{1f600}/and-an-ascii-tail HTTP/1.1\r\n\r\n".as_bytes())
}

fn request_target_with_lone_high_byte() -> String {
    request_debug(b"GET /0123456789abcdef\xe9ghij HTTP/1.1\r\n\r\n")
}

fn request_target_with_del_in_second_block() -> String {
    request_debug(b"GET /0123456789abcdefgh\x7fij HTTP/1.1\r\n\r\n")
}

fn header_value_with_bytes_above_7f() -> String {
    headers_debug(b"Obs-Text: \x80\x81\xa0\xc3\xff 0123456789abcdef \xfe\r\nPlain: abcdefghijklmnopqrstuvwxyz\r\n\r\n")
}

fn header_value_with_nul_in_tail() -> String {
    headers_debug(b"X: 0123456789abcdef0123\x00456\r\n\r\n")
}

fn header_name_with_high_byte_in_first_block() -> String {
    headers_debug(b"Header-N\xc3\xa9me-Long-Enough: v\r\n\r\n")
}

fn header_lines_ended_by_bare_line_feeds() -> String {
    headers_debug(b"A: b\nC: d\nE: f\nLonger-Name-Than-16: longer value than 16\n\ntrailing")
}

fn response_with_folded_long_value() -> String {
    let buf = b"HTTP/1.1 200 OK\r\n\
        Folded-Header-Name-Long: first line of the value\r\n \
        second line of the value\r\n\
        \tthird\r\n\
        Last: x\r\n\r\n";
    let mut config = ParserConfig::default();
    config.allow_obsolete_multiline_headers_in_responses(true);
    let mut headers = [EMPTY_HEADER; 4];
    let mut resp = Response::new(&mut headers);
    let folded = config.parse_response(&mut resp, buf);
    let shown = format!("{:?} {:?}", folded, resp);
    let mut headers = [EMPTY_HEADER; 4];
    let mut resp = Response::new(&mut headers);
    let plain = resp.parse(buf);
    format!("{}\n{:?} {:?}", shown, plain, resp)
}

fn response_with_spaces_behind_long_name() -> String {
    let buf = b"HTTP/1.0 404 Not Found\r\nA-Header-Name-Longer-Than-Sixteen \t : value\r\n\r\n";
    let mut config = ParserConfig::default();
    config.allow_spaces_after_header_name_in_responses(true);
    let mut headers = [EMPTY_HEADER; 2];
    let mut resp = Response::new(&mut headers);
    let allowed = config.parse_response(&mut resp, buf);
    let shown = format!("{:?} {:?}", allowed, resp);
    let mut headers = [EMPTY_HEADER; 2];
    let mut resp = Response::new(&mut headers);
    let plain = resp.parse(buf);
    format!("{}\n{:?} {:?}", shown, plain, resp)
}

fn same_request_object_after_error_then_partial_then_complete() -> String {
    let bad = b"GET /0123456789abcdef\x01 HTTP/1.1\r\n\r\n";
    let good = b"GET /0123456789abcdef/ghi HTTP/1.1\r\nHost-Name-Of-The-Server: example.org\r\n\r\n";
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    let mut out = String::new();
    let first = req.parse(bad);
    out.push_str(&format!("{:?} {:?}\n", first, req));
    let second = req.parse(&good[..50]);
    out.push_str(&format!("{:?} {:?}\n", second, req));
    let third = req.parse(good);
    out.push_str(&format!("{:?} {:?}\n", third, req));
    out
}

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("uri_each_byte_at_offset_10_of_16", uri_each_byte_at_offset_10_of_16),
        ("uri_each_byte_at_offset_15_of_16", uri_each_byte_at_offset_15_of_16),
        ("uri_each_byte_at_offset_16_of_40", uri_each_byte_at_offset_16_of_40),
        ("uri_each_byte_at_offset_37_of_40", uri_each_byte_at_offset_37_of_40),
        ("header_name_each_byte_at_offset_10_of_17", header_name_each_byte_at_offset_10_of_17),
        ("header_name_each_byte_at_offset_16_of_17", header_name_each_byte_at_offset_16_of_17),
        ("header_name_each_byte_at_offset_38_of_41", header_name_each_byte_at_offset_38_of_41),
        ("header_value_each_byte_at_offset_10_of_17", header_value_each_byte_at_offset_10_of_17),
        ("header_value_each_byte_at_offset_16_of_17", header_value_each_byte_at_offset_16_of_17),
        ("header_value_each_byte_at_offset_38_of_41", header_value_each_byte_at_offset_38_of_41),
        ("uri_space_at_each_offset_0_to_47", uri_space_at_each_offset_0_to_47),
        ("request_cut_at_each_length", request_cut_at_each_length),
        ("request_with_long_target_names_and_values", request_with_long_target_names_and_values),
        ("request_target_with_multibyte_utf8", request_target_with_multibyte_utf8),
        ("request_target_with_lone_high_byte", request_target_with_lone_high_byte),
        ("request_target_with_del_in_second_block", request_target_with_del_in_second_block),
        ("header_value_with_bytes_above_7f", header_value_with_bytes_above_7f),
        ("header_value_with_nul_in_tail", header_value_with_nul_in_tail),
        ("header_name_with_high_byte_in_first_block", header_name_with_high_byte_in_first_block),
        ("header_lines_ended_by_bare_line_feeds", header_lines_ended_by_bare_line_feeds),
        ("response_with_folded_long_value", response_with_folded_long_value),
        ("response_with_spaces_behind_long_name", response_with_spaces_behind_long_name),
        ("same_request_after_error_then_partial_then_complete", same_request_object_after_error_then_partial_then_complete),
    ]
}
