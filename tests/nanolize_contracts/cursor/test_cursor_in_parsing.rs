// The byte cursor seen through the crate's documented parsers: every one of them
// walks its input with the cursor, hands out the slices it took between two commits
// and reports how far the cursor came. Only documented items are used here.

use httparse::{
    parse_chunk_size, parse_headers, Header, Request, Response, Status, EMPTY_HEADER,
};

fn request_reports_how_far_the_cursor_came() {
    let buf: &[u8] = b"GET /index.html HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\n\r\nBODY";
    let mut headers = [EMPTY_HEADER; 4];
    let mut req = Request::new(&mut headers);
    let status = req.parse(buf);
    // The consumed length stops in front of the body.
    assert_eq!(status, Ok(Status::Complete(60)));
    assert_eq!(&buf[60..], b"BODY");
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/index.html"));
    assert_eq!(req.version, Some(1));
    assert_eq!(req.headers.len(), 2);
    assert_eq!(req.headers[0], Header { name: "Host", value: b"example.com" });
    assert_eq!(req.headers[1], Header { name: "Accept", value: b"*/*" });
}

fn request_slices_are_exactly_the_bytes_between_delimiters() {
    let buf: &[u8] = b"POST /a?b=c HTTP/1.0\r\nX: 1\r\n\r\n";
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(buf.len())));
    assert_eq!(buf.len(), 30);
    assert_eq!(req.method, Some("POST"));
    assert_eq!(req.path, Some("/a?b=c"));
    assert_eq!(req.version, Some(0));
    assert_eq!(req.headers.len(), 1);
    assert_eq!(req.headers[0].name, "X");
    assert_eq!(req.headers[0].value, b"1");
}

fn request_cut_short_is_partial_at_every_length() {
    let buf: &[u8] = b"GET / HTTP/1.1\r\nA: b\r\n\r\n";
    assert_eq!(buf.len(), 24);
    for cut in 0..buf.len() {
        let mut headers = [EMPTY_HEADER; 2];
        let mut req = Request::new(&mut headers);
        assert_eq!(req.parse(&buf[..cut]), Ok(Status::Partial), "cut at {}", cut);
    }
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(24)));
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/"));
    assert_eq!(req.headers[0], Header { name: "A", value: b"b" });
}

fn request_keeps_what_it_took_before_the_input_ended() {
    let buf: &[u8] = b"GET /partial HTTP/1.1\r\nHo";
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Partial));
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/partial"));
    assert_eq!(req.version, Some(1));
}

fn empty_request_is_partial() {
    let mut headers = [EMPTY_HEADER; 1];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(b""), Ok(Status::Partial));
    assert_eq!(req.method, None);
    assert_eq!(req.path, None);
    assert_eq!(req.version, None);
}

fn request_skips_leading_empty_lines_and_counts_them() {
    let buf: &[u8] = b"\r\n\r\nGET / HTTP/1.1\r\n\r\n";
    let mut headers = [EMPTY_HEADER; 1];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(22)));
    assert_eq!(req.method, Some("GET"));
    assert_eq!(req.path, Some("/"));
    assert_eq!(req.headers.len(), 0);
}

fn long_request_line_and_header_value_come_back_whole() {
    // Longer than any block a scanning backend reads at once.
    let path: String = std::iter::once('/').chain(std::iter::repeat('p').take(99)).collect();
    let value: String = std::iter::repeat('v').take(130).collect();
    let text = format!("GET {} HTTP/1.1\r\nLong-Header-Name-Here: {}\r\n\r\ntail", path, value);
    let buf = text.as_bytes();
    let mut headers = [EMPTY_HEADER; 2];
    let mut req = Request::new(&mut headers);
    assert_eq!(req.parse(buf), Ok(Status::Complete(buf.len() - 4)));
    assert_eq!(buf.len() - 4, 4 + 100 + 11 + 23 + 130 + 4);
    assert_eq!(req.path, Some(path.as_str()));
    assert_eq!(req.headers.len(), 1);
    assert_eq!(req.headers[0].name, "Long-Header-Name-Here");
    assert_eq!(req.headers[0].value, value.as_bytes());
}

fn response_reports_how_far_the_cursor_came() {
    let buf: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\nno";
    let mut headers = [EMPTY_HEADER; 4];
    let mut res = Response::new(&mut headers);
    assert_eq!(res.parse(buf), Ok(Status::Complete(45)));
    assert_eq!(&buf[45..], b"no");
    assert_eq!(res.version, Some(1));
    assert_eq!(res.code, Some(404));
    assert_eq!(res.reason, Some("Not Found"));
    assert_eq!(res.headers.len(), 1);
    assert_eq!(res.headers[0], Header { name: "Content-Length", value: b"2" });
}

fn response_cut_short_is_partial() {
    let buf: &[u8] = b"HTTP/1.1 200 OK\r\n\r\n";
    assert_eq!(buf.len(), 19);
    for cut in 0..buf.len() {
        let mut headers = [EMPTY_HEADER; 1];
        let mut res = Response::new(&mut headers);
        assert_eq!(res.parse(&buf[..cut]), Ok(Status::Partial), "cut at {}", cut);
    }
    let mut headers = [EMPTY_HEADER; 1];
    let mut res = Response::new(&mut headers);
    assert_eq!(res.parse(buf), Ok(Status::Complete(19)));
    assert_eq!(res.code, Some(200));
    assert_eq!(res.reason, Some("OK"));
}

fn headers_alone_report_offset_and_slices() {
    let buf: &[u8] = b"Host: foo.bar\r\nAccept: */*\r\n\r\nblah blah";
    let mut headers = [EMPTY_HEADER; 4];
    let (count, parsed) = match parse_headers(buf, &mut headers) {
        Ok(Status::Complete(done)) => done,
        other => panic!("expected complete headers, got {:?}", other),
    };
    assert_eq!(count, 30);
    assert_eq!(&buf[count..], b"blah blah");
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0], Header { name: "Host", value: b"foo.bar" });
    assert_eq!(parsed[1], Header { name: "Accept", value: b"*/*" });
}

fn headers_of_empty_and_unfinished_input_are_partial() {
    let mut headers = [EMPTY_HEADER; 2];
    assert_eq!(parse_headers(b"", &mut headers), Ok(Status::Partial));
    let mut headers = [EMPTY_HEADER; 2];
    assert_eq!(parse_headers(b"Host: foo", &mut headers), Ok(Status::Partial));
    let mut headers = [EMPTY_HEADER; 2];
    assert_eq!(parse_headers(b"Host: foo\r\n", &mut headers), Ok(Status::Partial));
    // The empty line alone ends a block without headers, two bytes in.
    let mut headers = [EMPTY_HEADER; 2];
    match parse_headers(b"\r\nrest", &mut headers) {
        Ok(Status::Complete((count, parsed))) => {
            assert_eq!(count, 2);
            assert_eq!(parsed.len(), 0);
        }
        other => panic!("expected complete headers, got {:?}", other),
    }
}

fn chunk_size_reports_the_cursor_position() {
    assert_eq!(parse_chunk_size(b"0\r\n"), Ok(Status::Complete((3, 0))));
    assert_eq!(parse_chunk_size(b"4\r\nRust\r\n0\r\n\r\n"), Ok(Status::Complete((3, 4))));
    assert_eq!(parse_chunk_size(b"Ff\r\nmore"), Ok(Status::Complete((4, 255))));
    assert_eq!(parse_chunk_size(b"3   ;ext=1\r\nabc"), Ok(Status::Complete((12, 3))));
    assert_eq!(
        parse_chunk_size(b"567f8a\r\nrest"),
        Ok(Status::Complete((8, 0x567f8a)))
    );
}

fn chunk_size_cut_short_is_partial() {
    assert_eq!(parse_chunk_size(b""), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"1"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"12"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"12\r"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"12\r\n"), Ok(Status::Complete((4, 0x12))));
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("request_reports_how_far_the_cursor_came", request_reports_how_far_the_cursor_came),
        ("request_slices_are_exactly_the_bytes_between_delimiters", request_slices_are_exactly_the_bytes_between_delimiters),
        ("request_cut_short_is_partial_at_every_length", request_cut_short_is_partial_at_every_length),
        ("request_keeps_what_it_took_before_the_input_ended", request_keeps_what_it_took_before_the_input_ended),
        ("empty_request_is_partial", empty_request_is_partial),
        ("request_skips_leading_empty_lines_and_counts_them", request_skips_leading_empty_lines_and_counts_them),
        ("long_request_line_and_header_value_come_back_whole", long_request_line_and_header_value_come_back_whole),
        ("response_reports_how_far_the_cursor_came", response_reports_how_far_the_cursor_came),
        ("response_cut_short_is_partial", response_cut_short_is_partial),
        ("headers_alone_report_offset_and_slices", headers_alone_report_offset_and_slices),
        ("headers_of_empty_and_unfinished_input_are_partial", headers_of_empty_and_unfinished_input_are_partial),
        ("chunk_size_reports_the_cursor_position", chunk_size_reports_the_cursor_position),
        ("chunk_size_cut_short_is_partial", chunk_size_cut_short_is_partial),
    ]
}
