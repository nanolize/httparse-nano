// Scenarios of the httparse parsing API: each case gives one input and shows the result.
use httparse::{parse_chunk_size, parse_headers, ParserConfig, Request, Response, Status, EMPTY_HEADER};

fn show_value(value: &[u8]) -> String {
    let mut out = String::new();
    for b in value {
        if (0x20..0x7f).contains(b) && *b != b'\\' {
            out.push(*b as char);
        } else {
            out.push_str(&format!("\\x{:02x}", b));
        }
    }
    out
}

fn show_headers(headers: &[httparse::Header]) -> String {
    let mut out = format!("headers={}", headers.len());
    for h in headers {
        out.push_str(&format!(" [{}|{}]", h.name, show_value(h.value)));
    }
    out
}

fn show_status(status: httparse::Result<usize>) -> String {
    match status {
        Ok(Status::Complete(n)) => format!("complete {}", n),
        Ok(Status::Partial) => "partial".to_string(),
        Err(e) => format!("error {:?}: {}", e, e),
    }
}

fn request(config: &ParserConfig, buf: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    let status = config.parse_request(&mut req, buf);
    let complete = matches!(status, Ok(Status::Complete(_)));
    let tail = if complete {
        show_headers(req.headers)
    } else {
        format!("slots={}", req.headers.len())
    };
    format!(
        "{}; method={:?} path={:?} version={:?}; {}",
        show_status(status),
        req.method,
        req.path,
        req.version,
        tail
    )
}

fn response(config: &ParserConfig, buf: &[u8]) -> String {
    let mut headers = [EMPTY_HEADER; 4];
    let mut res = Response::new(&mut headers);
    let status = config.parse_response(&mut res, buf);
    let complete = matches!(status, Ok(Status::Complete(_)));
    let tail = if complete {
        show_headers(res.headers)
    } else {
        format!("slots={}", res.headers.len())
    };
    format!(
        "{}; version={:?} code={:?} reason={:?}; {}",
        show_status(status),
        res.version,
        res.code,
        res.reason,
        tail
    )
}

fn headers(buf: &[u8], slots: usize) -> String {
    let mut dst = vec![EMPTY_HEADER; slots];
    match parse_headers(buf, &mut dst) {
        Ok(Status::Complete((n, hs))) => format!("complete {}; {}", n, show_headers(hs)),
        Ok(Status::Partial) => "partial".to_string(),
        Err(e) => format!("error {:?}: {}", e, e),
    }
}

fn chunk(buf: &[u8]) -> String {
    match parse_chunk_size(buf) {
        Ok(Status::Complete((n, size))) => format!("complete offset={} size={}", n, size),
        Ok(Status::Partial) => "partial".to_string(),
        Err(e) => format!("error {:?}: {}", e, e),
    }
}

fn strict() -> ParserConfig {
    ParserConfig::default()
}

fn all_relaxed() -> ParserConfig {
    let mut config = ParserConfig::default();
    config
        .allow_spaces_after_header_name_in_responses(true)
        .allow_multiple_spaces_in_request_line_delimiters(true)
        .allow_multiple_spaces_in_response_status_delimiters(true)
        .allow_obsolete_multiline_headers_in_responses(true)
        .allow_space_before_first_header_name(true)
        .ignore_invalid_headers_in_responses(true)
        .ignore_invalid_headers_in_requests(true);
    config
}

fn request_connect_authority_form() -> String {
    request(&strict(), b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
}

fn request_browser_like_head() -> String {
    request(
        &strict(),
        b"GET /wp-content/uploads/2010/03/hello-kitty-darth-vader-pink.jpg HTTP/1.1\r\nHost: www.kittyhell.com\r\nUser-Agent: Mozilla/5.0 (Macintosh; U; Intel Mac OS X 10.6; ja-JP-mac; rv:1.9.2.3) Gecko/20100401 Firefox/3.6.3 Pathtraq/0.9\r\nAccept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nCookie: wp_ozh_wsa_visits=2; wp_ozh_wsa_visit_lasttime=xxxxxxxxxx; __utma=xxxxxxxxx.xxxxxxxxxx.xxxxxxxxxx.xxxxxxxxxx.xxxxxxxxxx.x; __utmz=xxxxxxxxx.xxxxxxxxxx.x.x.utmccn=(referral)|utmcsr=reader.livedoor.com|utmcct=/reader/|utmcmd=referral\r\n\r\n",
    )
}

fn request_five_headers_in_four_slots() -> String {
    request(&strict(), b"GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\nC: 3\r\nD: 4\r\nE: 5\r\n\r\n")
}

fn request_bare_lf_everywhere() -> String {
    request(&strict(), b"\n\nDELETE /item/9 HTTP/1.0\nIf-Match: \"abc\"\n\n")
}

fn request_cr_without_lf_after_version() -> String {
    request(&strict(), b"GET / HTTP/1.1\r\rHost: a\r\n\r\n")
}

fn request_nul_in_path() -> String {
    request(&strict(), b"GET /a\x00b HTTP/1.1\r\n\r\n")
}

fn request_path_with_percent_and_high_bytes() -> String {
    request(&strict(), b"GET /%E4%BD%A0/\xc3\xa9?q=\xf0\x9f\x98\x80 HTTP/1.1\r\n\r\n")
}

fn request_truncated_utf8_in_path() -> String {
    request(&strict(), b"GET /\xe4\xbd HTTP/1.1\r\n\r\n")
}

fn request_version_http_0_9_style() -> String {
    request(&strict(), b"GET /\r\n\r\n")
}

fn request_header_value_only_whitespace_then_eof() -> String {
    request(&strict(), b"GET / HTTP/1.1\r\nHost:   \t")
}

fn request_all_relaxations_messy_head() -> String {
    request(
        &all_relaxed(),
        b"\r\nGET    /messy   HTTP/1.1\r\n  First: 1\r\nBad Name: x\r\nSecond : 2\r\nThird: 3\r\n more\r\nFourth:4\r\n\r\ntrailing",
    )
}

fn request_ignored_line_with_nul_later() -> String {
    request(&all_relaxed(), b"GET / HTTP/1.1\r\nBad Name: abc\x00def\r\nGood: 1\r\n\r\n")
}

fn response_all_relaxations_messy_head() -> String {
    response(
        &all_relaxed(),
        b"HTTP/1.1    200    OK then\r\n \tFirst : 1\r\nFolded: a\r\n\tb\r\n c  \r\n@bad: x\r\nSpaced \t : 2\r\n\r\n",
    )
}

fn response_reason_with_high_bytes_and_headers() -> String {
    response(&strict(), b"HTTP/1.1 500 Erreur \xe9\r\nX: y\r\n\r\n")
}

fn response_code_followed_by_tab() -> String {
    response(&strict(), b"HTTP/1.1 200\tOK\r\n\r\n")
}

fn response_reason_ends_with_cr_then_eof() -> String {
    response(&strict(), b"HTTP/1.1 200 OK\r")
}

fn response_lowercase_version() -> String {
    response(&strict(), b"http/1.1 200 OK\r\n\r\n")
}

fn response_folding_allowed_ends_before_next_byte() -> String {
    let mut config = ParserConfig::default();
    config.allow_obsolete_multiline_headers_in_responses(true);
    response(&config, b"HTTP/1.1 200 OK\r\nA: b\r\n\r\n")
        + " || "
        + &response(&config, b"HTTP/1.1 200 OK\r\nA:\r\n")
        + " || "
        + &response(&config, b"HTTP/1.1 200 OK\r\nA:\r\nB: c\r\n\r\n")
}

fn response_ignore_invalid_only_bad_lines() -> String {
    let mut config = ParserConfig::default();
    config.ignore_invalid_headers_in_responses(true);
    response(&config, b"HTTP/1.1 200 OK\r\n: a\r\nb c\r\n d: e\r\n\r\n")
}

fn response_spaces_after_name_then_bad_byte() -> String {
    let mut config = ParserConfig::default();
    config.allow_spaces_after_header_name_in_responses(true);
    response(&config, b"HTTP/1.1 200 OK\r\nName  x: v\r\n\r\n")
}

fn headers_duplicate_names_and_case() -> String {
    headers(b"Set-Cookie: a=1\r\nset-cookie: b=2\r\nSET-COOKIE: c=3\r\n\r\n", 4)
}

fn headers_value_with_colons_and_commas() -> String {
    headers(b"Date: Tue, 15 Nov 1994 08:12:31 GMT\r\nVia: 1.1 a:80, 1.0 b\r\n\r\n", 4)
}

fn headers_block_starting_with_space() -> String {
    headers(b" A: b\r\n\r\n", 4)
}

fn headers_value_with_bare_cr_at_end_of_buffer() -> String {
    headers(b"A: b\r", 4)
}

fn headers_seventeen_in_sixteen_slots() -> String {
    let mut block = Vec::new();
    for i in 0..17 {
        block.extend_from_slice(format!("H{}: v{}\r\n", i, i).as_bytes());
    }
    block.extend_from_slice(b"\r\n");
    headers(&block, 16) + " || " + &headers(&block, 17)
}

fn chunk_size_table() -> String {
    let inputs: [&[u8]; 14] = [
        b"0\r\n",
        b"7fffffffffffffff\r\n",
        b"8000000000000000\r\n",
        b"DEADbeef ; a=b\r\nrest",
        b"1;\r",
        b"1 ;",
        b"1\t\t\r\n",
        b"1; ext 99\r\n",
        b"\t1\r\n",
        b"1\r\n\r\n",
        b"12 34\r\n",
        b"1;a\r\r\n",
        b"G\r\n",
        b"\r",
    ];
    let mut out = String::new();
    for input in inputs {
        out.push_str(&format!("{} => {}\n", show_value(input), chunk(input)));
    }
    out
}


fn debug_forms_of_parsed_values() -> String {
    let mut headers = [EMPTY_HEADER; 2];
    let mut res = Response::new(&mut headers);
    let status = res.parse(b"HTTP/1.0 302 Found\r\nLocation: /x\r\nBin: \x80\x81\r\n\r\n");
    format!("{:?}\n{:?}\n{:#?}", status, res, res.headers[1])
}

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("request_connect_authority_form", request_connect_authority_form),
        ("request_browser_like_head", request_browser_like_head),
        ("request_five_headers_in_four_slots", request_five_headers_in_four_slots),
        ("request_bare_lf_everywhere", request_bare_lf_everywhere),
        ("request_cr_without_lf_after_version", request_cr_without_lf_after_version),
        ("request_nul_in_path", request_nul_in_path),
        ("request_path_with_percent_and_high_bytes", request_path_with_percent_and_high_bytes),
        ("request_truncated_utf8_in_path", request_truncated_utf8_in_path),
        ("request_version_http_0_9_style", request_version_http_0_9_style),
        ("request_header_value_only_whitespace_then_eof", request_header_value_only_whitespace_then_eof),
        ("request_all_relaxations_messy_head", request_all_relaxations_messy_head),
        ("request_ignored_line_with_nul_later", request_ignored_line_with_nul_later),
        ("response_all_relaxations_messy_head", response_all_relaxations_messy_head),
        ("response_reason_with_high_bytes_and_headers", response_reason_with_high_bytes_and_headers),
        ("response_code_followed_by_tab", response_code_followed_by_tab),
        ("response_reason_ends_with_cr_then_eof", response_reason_ends_with_cr_then_eof),
        ("response_lowercase_version", response_lowercase_version),
        ("response_folding_allowed_ends_before_next_byte", response_folding_allowed_ends_before_next_byte),
        ("response_ignore_invalid_only_bad_lines", response_ignore_invalid_only_bad_lines),
        ("response_spaces_after_name_then_bad_byte", response_spaces_after_name_then_bad_byte),
        ("headers_duplicate_names_and_case", headers_duplicate_names_and_case),
        ("headers_value_with_colons_and_commas", headers_value_with_colons_and_commas),
        ("headers_block_starting_with_space", headers_block_starting_with_space),
        ("headers_value_with_bare_cr_at_end_of_buffer", headers_value_with_bare_cr_at_end_of_buffer),
        ("headers_seventeen_in_sixteen_slots", headers_seventeen_in_sixteen_slots),
        ("chunk_size_table", chunk_size_table),
        ("debug_forms_of_parsed_values", debug_forms_of_parsed_values),
    ]
}
