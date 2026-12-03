// parse_chunk_size of the httparse crate, through its public API.
use httparse::{parse_chunk_size, InvalidChunkSize, Status};

fn sizes_and_offsets() {
    assert_eq!(parse_chunk_size(b"4\r\nRust\r\n0\r\n\r\n"), Ok(Status::Complete((3, 4))));
    assert_eq!(parse_chunk_size(b"0\r\n"), Ok(Status::Complete((3, 0))));
    assert_eq!(parse_chunk_size(b"12\r\nchunk"), Ok(Status::Complete((4, 18))));
    assert_eq!(parse_chunk_size(b"3086d\r\n"), Ok(Status::Complete((7, 198765))));
    assert_eq!(parse_chunk_size(b"FF\r\n"), Ok(Status::Complete((4, 255))));
    assert_eq!(parse_chunk_size(b"aBcDeF\r\n"), Ok(Status::Complete((8, 0xabcdef))));
    assert_eq!(parse_chunk_size(b"0010\r\n"), Ok(Status::Complete((6, 16))));
    assert_eq!(parse_chunk_size(b"9\r\n"), Ok(Status::Complete((3, 9))));
    assert_eq!(parse_chunk_size(b"a\r\n"), Ok(Status::Complete((3, 10))));
    assert_eq!(parse_chunk_size(b"F\r\n"), Ok(Status::Complete((3, 15))));
}

fn sixteen_digits_is_the_limit() {
    assert_eq!(
        parse_chunk_size(b"ffffffffffffffff\r\n"),
        Ok(Status::Complete((18, u64::MAX)))
    );
    assert_eq!(
        parse_chunk_size(b"0000000000000000\r\n"),
        Ok(Status::Complete((18, 0)))
    );
    assert_eq!(
        parse_chunk_size(b"123456789abcdef0\r\n"),
        Ok(Status::Complete((18, 0x1234_5678_9abc_def0)))
    );
    assert_eq!(
        parse_chunk_size(b"fffffffffffffff\r\n"),
        Ok(Status::Complete((17, 0x0fff_ffff_ffff_ffff)))
    );
    // A seventeenth digit is refused, whatever its value, and before the line ends.
    assert_eq!(parse_chunk_size(b"1ffffffffffffffff\r\n"), Err(InvalidChunkSize));
    assert_eq!(parse_chunk_size(b"Affffffffffffffff\r\n"), Err(InvalidChunkSize));
    assert_eq!(parse_chunk_size(b"fffffffffffffffff\r\n"), Err(InvalidChunkSize));
    assert_eq!(parse_chunk_size(b"00000000000000001\r\n"), Err(InvalidChunkSize));
    assert_eq!(parse_chunk_size(b"00000000000000000"), Err(InvalidChunkSize));
    assert_eq!(parse_chunk_size(b"0000000000000000"), Ok(Status::Partial));
}

fn extensions_and_whitespace() {
    assert_eq!(
        parse_chunk_size(b"3735AB1;foo bar*\r\n"),
        Ok(Status::Complete((18, 57891505)))
    );
    assert_eq!(
        parse_chunk_size(b"3735ab1 ; baz \r\n"),
        Ok(Status::Complete((16, 57891505)))
    );
    assert_eq!(parse_chunk_size(b"1;\r\n"), Ok(Status::Complete((4, 1))));
    assert_eq!(parse_chunk_size(b"1;a=b;c=\"d\"\r\nX"), Ok(Status::Complete((13, 1))));
    assert_eq!(parse_chunk_size(b"1 \t \r\n"), Ok(Status::Complete((6, 1))));
    assert_eq!(parse_chunk_size(b"1\t;x\r\n"), Ok(Status::Complete((6, 1))));
    // Inside an extension any byte is ignored, digits and a bare LF too.
    assert_eq!(parse_chunk_size(b"2;12ab\x00\xff\n;\r\n"), Ok(Status::Complete((12, 2))));
    // No digit at all is the size 0.
    assert_eq!(parse_chunk_size(b"\r\n"), Ok(Status::Complete((2, 0))));
    assert_eq!(parse_chunk_size(b";ext\r\n"), Ok(Status::Complete((6, 0))));
}

fn unfinished_line_is_partial() {
    assert_eq!(parse_chunk_size(b""), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"ab"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"77a65\r"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"1 "), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"1;ext"), Ok(Status::Partial));
    assert_eq!(parse_chunk_size(b"1;ext\r"), Ok(Status::Partial));
    let full: &[u8] = b"1f40 ;name=value\r\n";
    for end in 0..full.len() {
        assert_eq!(parse_chunk_size(&full[..end]), Ok(Status::Partial), "prefix {}", end);
    }
    assert_eq!(parse_chunk_size(full), Ok(Status::Complete((18, 8000))));
}

fn invalid_lines() {
    let bad: [&[u8]; 14] = [
        b"567f8a\rfoo",
        b"567xf8a\r\n",
        b"g\r\n",
        b"0x10\r\n",
        b"-1\r\n",
        b"+1\r\n",
        // A digit after whitespace that ended the size.
        b"1 2\r\n",
        b" 1\r\n",
        // A bare LF outside an extension.
        b"1\n",
        b"\n",
        b"1\r\r\n",
        b"1;ext\rX\n",
        b"1 x\r\n",
        b"1,2\r\n",
    ];
    for buf in bad {
        assert_eq!(parse_chunk_size(buf), Err(InvalidChunkSize), "{:?}", buf);
    }
}

fn error_value_formats() {
    let err = parse_chunk_size(b"zz\r\n").unwrap_err();
    assert_eq!(err, InvalidChunkSize);
    assert_eq!(err.to_string(), "invalid chunk size");
    assert_eq!(format!("{:?}", err), "InvalidChunkSize");
    assert_eq!(format!("[{:>20}]", err.to_string()), "[  invalid chunk size]");
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("sizes_and_offsets", sizes_and_offsets),
        ("sixteen_digits_is_the_limit", sixteen_digits_is_the_limit),
        ("extensions_and_whitespace", extensions_and_whitespace),
        ("unfinished_line_is_partial", unfinished_line_is_partial),
        ("invalid_lines", invalid_lines),
        ("error_value_formats", error_value_formats),
    ]
}
