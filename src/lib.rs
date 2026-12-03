#![cfg_attr(not(any(test, feature = "std")), no_std)]
#![deny(missing_docs)]

//! A push parser for HTTP/1.x requests, responses, header blocks and chunk sizes.
//!
//! Everything returned borrows from the caller's buffer; nothing is allocated.

use core::mem::{self, MaybeUninit};
use core::{fmt, result, str};

use crate::iter::Bytes;

mod iter;
mod simd;

// For the crate's own benchmarks only.
#[doc(hidden)]
pub mod _benchable {
    pub use super::iter::Bytes;
    pub use super::{parse_method, parse_uri, parse_version};
}

macro_rules! next {
    ($bytes:ident) => {
        match $bytes.next() {
            Some(b) => b,
            None => return Ok(Status::Partial),
        }
    };
}

macro_rules! complete {
    ($result:expr) => {
        match $result? {
            Status::Complete(value) => value,
            Status::Partial => return Ok(Status::Partial),
        }
    };
}

// Consumes the LF that has to follow a CR just read.
macro_rules! line_feed {
    ($bytes:ident, $err:expr) => {
        if next!($bytes) != b'\n' {
            return Err($err);
        }
    };
}

macro_rules! byte_map {
    ($in_class:expr) => {{
        let mut map = [false; 256];
        let mut i = 0;
        while i < 256 {
            map[i] = $in_class(i as u8);
            i += 1;
        }
        map
    }};
}

// tchar of RFC 7230: the bytes of methods and header names.
const fn is_tchar(b: u8) -> bool {
    matches!(b,
        b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'!' | b'#'..=b'\'' | b'*' | b'+' | b'-'
        | b'.' | b'^'..=b'`' | b'|' | b'~')
}

const fn is_visible(b: u8) -> bool {
    b > b' ' && b != 0x7f
}

const fn is_visible_or_blank(b: u8) -> bool {
    is_visible(b) || is_blank(b)
}

const fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

static URI_MAP: [bool; 256] = byte_map!(is_visible);
static TOKEN_MAP: [bool; 256] = byte_map!(is_tchar);
static HEADER_VALUE_MAP: [bool; 256] = byte_map!(is_visible_or_blank);

#[inline]
pub(crate) fn is_uri_token(b: u8) -> bool {
    URI_MAP[b as usize]
}

#[inline]
pub(crate) fn is_header_name_token(b: u8) -> bool {
    TOKEN_MAP[b as usize]
}

#[inline]
pub(crate) fn is_header_value_token(b: u8) -> bool {
    HEADER_VALUE_MAP[b as usize]
}

/// Why a buffer is not valid HTTP.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// A byte that cannot be part of a header name.
    HeaderName,
    /// A byte that cannot be part of a header value.
    HeaderValue,
    /// A malformed line ending.
    NewLine,
    /// A malformed response status code or reason.
    Status,
    /// A malformed method or request target.
    Token,
    /// More headers than the caller's slice can hold.
    TooManyHeaders,
    /// A version other than HTTP/1.0 or HTTP/1.1.
    Version,
}

impl Error {
    fn description_str(&self) -> &'static str {
        match self {
            Error::HeaderName => "invalid header name",
            Error::HeaderValue => "invalid header value",
            Error::NewLine => "invalid new line",
            Error::Status => "invalid response status",
            Error::Token => "invalid token",
            Error::TooManyHeaders => "too many headers",
            Error::Version => "invalid HTTP version",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description_str())
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {
    fn description(&self) -> &str {
        self.description_str()
    }
}

/// The error of [`parse_chunk_size`].
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidChunkSize;

impl fmt::Display for InvalidChunkSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid chunk size")
    }
}

/// What a parse returns: an [`Error`] for invalid input, `Ok(Status::Partial)` for input that
/// is valid so far but ends too early.
pub type Result<T> = result::Result<Status<T>, Error>;

/// The outcome of a parse over input without errors.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Status<T> {
    /// The whole item was in the buffer.
    Complete(T),
    /// The buffer ended before the item did.
    Partial,
}

impl<T> Status<T> {
    /// Whether this is `Complete`.
    #[inline]
    pub fn is_complete(&self) -> bool {
        matches!(self, Status::Complete(_))
    }

    /// Whether this is `Partial`.
    #[inline]
    pub fn is_partial(&self) -> bool {
        !self.is_complete()
    }

    /// The `Complete` value; panics on `Partial`.
    #[inline]
    pub fn unwrap(self) -> T {
        match self {
            Status::Complete(value) => value,
            Status::Partial => panic!("Tried to unwrap Status::Partial"),
        }
    }
}

macro_rules! parser_config {
    ($($(#[$doc:meta])* $option:ident $(, $getter:ident)?;)*) => {
        /// Relaxations of the parser; all are off by default.
        #[derive(Clone, Debug, Default)]
        pub struct ParserConfig {
            $($option: bool,)*
        }

        impl ParserConfig {
            $(
                $(#[$doc])*
                pub fn $option(&mut self, value: bool) -> &mut Self {
                    self.$option = value;
                    self
                }

                $(
                    /// Whether the relaxation of the setter with the matching name is on.
                    pub fn $getter(&self) -> bool {
                        self.$option
                    }
                )?
            )*
        }
    };
}

parser_config! {
    /// Accept spaces and tabs between a header name and its colon in responses.
    allow_spaces_after_header_name_in_responses;
    /// Accept response header values folded over lines that start with a space or tab. The
    /// value then keeps the line breaks.
    allow_obsolete_multiline_headers_in_responses,
        obsolete_multiline_headers_in_responses_are_allowed;
    /// Accept several spaces (the space byte only) between the parts of a request line.
    allow_multiple_spaces_in_request_line_delimiters,
        multiple_spaces_in_request_line_delimiters_are_allowed;
    /// Accept several spaces (the space byte only) between the parts of a status line.
    allow_multiple_spaces_in_response_status_delimiters,
        multiple_spaces_in_response_status_delimiters_are_allowed;
    /// Skip spaces and tabs in front of the first header name.
    allow_space_before_first_header_name, space_before_first_header_name_are_allowed;
    /// Skip invalid header lines in responses instead of failing. A NUL byte or a CR without
    /// LF in such a line is still an error.
    ignore_invalid_headers_in_responses;
    /// Skip invalid header lines in requests, as `ignore_invalid_headers_in_responses` does.
    ignore_invalid_headers_in_requests;
}

impl ParserConfig {
    /// Parses a request head with this configuration.
    pub fn parse_request<'buf>(
        &self,
        request: &mut Request<'_, 'buf>,
        buf: &'buf [u8],
    ) -> Result<usize> {
        parse_message(request, buf, self)
    }

    /// Like `parse_request`, with the headers written to an uninitialized slice.
    pub fn parse_request_with_uninit_headers<'headers, 'buf>(
        &self,
        request: &mut Request<'headers, 'buf>,
        buf: &'buf [u8],
        headers: &'headers mut [MaybeUninit<Header<'buf>>],
    ) -> Result<usize> {
        parse_message_uninit(request, buf, self, headers)
    }

    /// Parses a response head with this configuration.
    pub fn parse_response<'buf>(
        &self,
        response: &mut Response<'_, 'buf>,
        buf: &'buf [u8],
    ) -> Result<usize> {
        parse_message(response, buf, self)
    }

    /// Like `parse_response`, with the headers written to an uninitialized slice.
    pub fn parse_response_with_uninit_headers<'headers, 'buf>(
        &self,
        response: &mut Response<'headers, 'buf>,
        buf: &'buf [u8],
        headers: &'headers mut [MaybeUninit<Header<'buf>>],
    ) -> Result<usize> {
        parse_message_uninit(response, buf, self, headers)
    }
}

#[derive(Default)]
struct HeaderParserConfig {
    allow_spaces_after_header_name: bool,
    allow_obsolete_multiline_headers: bool,
    allow_space_before_first_header_name: bool,
    ignore_invalid_headers: bool,
}

trait Message<'h, 'b: 'h> {
    fn headers(&mut self) -> &mut &'h mut [Header<'b>];

    // Parses the first line with its line end and tells how the headers after it are read.
    fn parse_start_line(
        &mut self,
        bytes: &mut Bytes<'b>,
        config: &ParserConfig,
    ) -> Result<HeaderParserConfig>;
}

// Leaves the message's own headers untouched unless the parse completes.
fn parse_message_uninit<'h, 'b: 'h, M: Message<'h, 'b>>(
    message: &mut M,
    buf: &'b [u8],
    config: &ParserConfig,
    headers: &'h mut [MaybeUninit<Header<'b>>],
) -> Result<usize> {
    let mut bytes = Bytes::new(buf);
    complete!(skip_empty_lines(&mut bytes));
    let header_config = complete!(message.parse_start_line(&mut bytes, config));
    *message.headers() = complete!(parse_headers_uninit(headers, &mut bytes, &header_config));
    Ok(Status::Complete(buf.len() - bytes.len()))
}

fn parse_message<'h, 'b: 'h, M: Message<'h, 'b>>(
    message: &mut M,
    buf: &'b [u8],
    config: &ParserConfig,
) -> Result<usize> {
    let headers: &'h mut [Header<'b>] = mem::take(message.headers());
    let headers: *mut [Header<'b>] = headers;
    // SAFETY: the pointer comes from the unique borrow just taken out of the message, and
    // the parser only ever writes initialized headers into the slice.
    let uninit = unsafe { &mut *(headers as *mut [MaybeUninit<Header<'b>>]) };
    let result = parse_message_uninit(message, buf, config, uninit);
    if !matches!(result, Ok(Status::Complete(_))) {
        // SAFETY: the parse kept no borrow of the slice, so the message gets it back whole.
        *message.headers() = unsafe { &mut *headers };
    }
    result
}

/// A request head. A field is `None` until a parse got past it, so the fields that a
/// `Partial` parse did reach can be read.
#[derive(Debug, Eq, PartialEq)]
pub struct Request<'headers, 'buf> {
    /// The method, such as `GET`.
    pub method: Option<&'buf str>,
    /// The request target, such as `/about-us`.
    pub path: Option<&'buf str>,
    /// The minor version: `1` for `HTTP/1.1`.
    pub version: Option<u8>,
    /// The headers; after a complete parse, only the parsed ones.
    pub headers: &'headers mut [Header<'buf>],
}

impl<'h, 'b> Request<'h, 'b> {
    /// A request without parsed fields that stores its headers in `headers`.
    #[inline]
    pub fn new(headers: &'h mut [Header<'b>]) -> Request<'h, 'b> {
        Request {
            method: None,
            path: None,
            version: None,
            headers,
        }
    }

    /// Like `parse`, with the headers written to an uninitialized slice.
    pub fn parse_with_uninit_headers(
        &mut self,
        buf: &'b [u8],
        headers: &'h mut [MaybeUninit<Header<'b>>],
    ) -> Result<usize> {
        parse_message_uninit(self, buf, &ParserConfig::default(), headers)
    }

    /// Parses a request head and returns the offset in `buf` at which the body starts.
    ///
    /// Re-parsing a growing buffer after every `Partial` costs time quadratic in its size;
    /// callers should bound the buffer.
    pub fn parse(&mut self, buf: &'b [u8]) -> Result<usize> {
        parse_message(self, buf, &ParserConfig::default())
    }
}

impl<'h, 'b> Message<'h, 'b> for Request<'h, 'b> {
    fn headers(&mut self) -> &mut &'h mut [Header<'b>] {
        &mut self.headers
    }

    #[inline]
    fn parse_start_line(
        &mut self,
        bytes: &mut Bytes<'b>,
        config: &ParserConfig,
    ) -> Result<HeaderParserConfig> {
        let multiple_spaces = config.allow_multiple_spaces_in_request_line_delimiters;
        self.method = Some(complete!(parse_method(bytes)));
        if multiple_spaces {
            complete!(skip_spaces(bytes));
        }
        self.path = Some(complete!(parse_uri(bytes)));
        if multiple_spaces {
            complete!(skip_spaces(bytes));
        }
        self.version = Some(complete!(parse_version(bytes)));
        match next!(bytes) {
            b'\r' => line_feed!(bytes, Error::NewLine),
            b'\n' => {}
            _ => return Err(Error::NewLine),
        }
        bytes.commit();
        Ok(Status::Complete(HeaderParserConfig {
            allow_space_before_first_header_name: config.allow_space_before_first_header_name,
            ignore_invalid_headers: config.ignore_invalid_headers_in_requests,
            ..Default::default()
        }))
    }
}

/// A response head; its fields are filled as those of [`Request`] are.
#[derive(Debug, Eq, PartialEq)]
pub struct Response<'headers, 'buf> {
    /// The minor version: `1` for `HTTP/1.1`.
    pub version: Option<u8>,
    /// The status code, such as `200`.
    pub code: Option<u16>,
    /// The reason phrase, such as `OK`; empty when it is missing or holds non-ASCII bytes.
    pub reason: Option<&'buf str>,
    /// The headers; after a complete parse, only the parsed ones.
    pub headers: &'headers mut [Header<'buf>],
}

impl<'h, 'b> Response<'h, 'b> {
    /// A response without parsed fields that stores its headers in `headers`.
    #[inline]
    pub fn new(headers: &'h mut [Header<'b>]) -> Response<'h, 'b> {
        Response {
            version: None,
            code: None,
            reason: None,
            headers,
        }
    }

    /// Parses a response head and returns the offset in `buf` at which the body starts.
    ///
    /// Re-parsing a growing buffer after every `Partial` costs time quadratic in its size;
    /// callers should bound the buffer.
    pub fn parse(&mut self, buf: &'b [u8]) -> Result<usize> {
        parse_message(self, buf, &ParserConfig::default())
    }
}

impl<'h, 'b> Message<'h, 'b> for Response<'h, 'b> {
    fn headers(&mut self) -> &mut &'h mut [Header<'b>] {
        &mut self.headers
    }

    #[inline]
    fn parse_start_line(
        &mut self,
        bytes: &mut Bytes<'b>,
        config: &ParserConfig,
    ) -> Result<HeaderParserConfig> {
        let multiple_spaces = config.allow_multiple_spaces_in_response_status_delimiters;
        self.version = Some(complete!(parse_version(bytes)));
        if next!(bytes) != b' ' {
            return Err(Error::Version);
        }
        if multiple_spaces {
            complete!(skip_spaces(bytes));
        }

        let mut code = 0;
        for _ in 0..3 {
            match next!(bytes) {
                digit @ b'0'..=b'9' => code = code * 10 + u16::from(digit - b'0'),
                _ => return Err(Error::Status),
            }
        }
        self.code = Some(code);

        // The reason and the space before it are optional.
        self.reason = Some(match next!(bytes) {
            b' ' => {
                if multiple_spaces {
                    complete!(skip_spaces(bytes));
                }
                bytes.commit();
                simd::match_header_value_vectored(bytes);
                let line_end = match next!(bytes) {
                    b'\r' => {
                        line_feed!(bytes, Error::Status);
                        2
                    }
                    b'\n' => 1,
                    _ => return Err(Error::Status),
                };
                // SAFETY: the line end was consumed after the reason.
                let reason = unsafe { bytes.slice_skip(line_end) };
                match str::from_utf8(reason) {
                    Ok(text) if text.is_ascii() => text,
                    _ => "",
                }
            }
            b'\r' => {
                line_feed!(bytes, Error::Status);
                ""
            }
            b'\n' => "",
            _ => return Err(Error::Status),
        });
        bytes.commit();
        Ok(Status::Complete(HeaderParserConfig {
            allow_spaces_after_header_name: config.allow_spaces_after_header_name_in_responses,
            allow_obsolete_multiline_headers: config.allow_obsolete_multiline_headers_in_responses,
            allow_space_before_first_header_name: config.allow_space_before_first_header_name,
            ignore_invalid_headers: config.ignore_invalid_headers_in_responses,
        }))
    }
}

#[inline]
fn skip_empty_lines(bytes: &mut Bytes<'_>) -> Result<()> {
    loop {
        match bytes.peek() {
            Some(b'\r') => {
                bytes.next();
                line_feed!(bytes, Error::NewLine);
            }
            Some(b'\n') => {
                bytes.next();
            }
            Some(_) => {
                bytes.commit();
                return Ok(Status::Complete(()));
            }
            None => return Ok(Status::Partial),
        }
    }
}

#[inline]
fn skip_spaces(bytes: &mut Bytes<'_>) -> Result<()> {
    while bytes.peek() == Some(b' ') {
        bytes.next();
    }
    bytes.commit();
    Ok(if bytes.is_empty() {
        Status::Partial
    } else {
        Status::Complete(())
    })
}

/// One header: its name and its value, both borrowed from the parsed buffer.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct Header<'a> {
    /// The name; header names are ASCII.
    pub name: &'a str,
    /// The value; it may hold bytes that are not UTF-8.
    pub value: &'a [u8],
}

impl fmt::Debug for Header<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut f = f.debug_struct("Header");
        f.field("name", &self.name);
        match str::from_utf8(self.value) {
            Ok(text) => f.field("value", &text),
            Err(_) => f.field("value", &self.value),
        };
        f.finish()
    }
}

/// A header with an empty name and value, to fill a header array before parsing.
pub const EMPTY_HEADER: Header<'static> = Header {
    name: "",
    value: b"",
};

#[inline]
#[doc(hidden)]
#[allow(missing_docs)]
pub fn parse_version(bytes: &mut Bytes) -> Result<u8> {
    let minor = match bytes.peek_n::<8>() {
        Some([b'H', b'T', b'T', b'P', b'/', b'1', b'.', minor @ b'0'..=b'1']) => minor - b'0',
        Some(_) => return Err(Error::Version),
        // A valid beginning is Partial, anything else is already wrong.
        None if b"HTTP/1.".starts_with(bytes.as_ref()) => return Ok(Status::Partial),
        None => return Err(Error::Version),
    };
    // SAFETY: eight bytes were peeked.
    unsafe { bytes.advance(8) };
    Ok(Status::Complete(minor))
}

// A run of at least one byte that `scan` accepts, starting at the window start and ended by a
// space, which is consumed.
#[inline]
fn parse_until_space<'a>(bytes: &mut Bytes<'a>, scan: fn(&mut Bytes)) -> Result<&'a [u8]> {
    scan(bytes);
    if next!(bytes) != b' ' || bytes.pos() == 1 {
        return Err(Error::Token);
    }
    // SAFETY: the space was consumed after the run.
    Ok(Status::Complete(unsafe { bytes.slice_skip(1) }))
}

#[inline]
#[doc(hidden)]
#[allow(missing_docs)]
pub fn parse_method<'a>(bytes: &mut Bytes<'a>) -> Result<&'a str> {
    let method = complete!(parse_until_space(bytes, simd::match_header_name_vectored));
    // SAFETY: header-name bytes are ASCII.
    Ok(Status::Complete(unsafe { str::from_utf8_unchecked(method) }))
}

#[inline]
#[doc(hidden)]
#[allow(missing_docs)]
pub fn parse_uri<'a>(bytes: &mut Bytes<'a>) -> Result<&'a str> {
    let uri = complete!(parse_until_space(bytes, simd::match_uri_vectored));
    match str::from_utf8(uri) {
        Ok(uri) => Ok(Status::Complete(uri)),
        Err(_) => Err(Error::Token),
    }
}

/// Parses a header block up to and including its final empty line.
///
/// On completion, returns the offset in `src` after that line and the part of `dst` that
/// holds the parsed headers.
pub fn parse_headers<'b: 'h, 'h>(
    src: &'b [u8],
    dst: &'h mut [Header<'b>],
) -> Result<(usize, &'h [Header<'b>])> {
    let mut bytes = Bytes::new(src);
    let dst: *mut [Header<'b>] = dst;
    // SAFETY: `dst` is a unique borrow for 'h, and the parser only ever writes initialized
    // headers into it.
    let dst = unsafe { &mut *(dst as *mut [MaybeUninit<Header<'b>>]) };
    let headers = complete!(parse_headers_uninit(
        dst,
        &mut bytes,
        &HeaderParserConfig::default()
    ));
    Ok(Status::Complete((src.len() - bytes.len(), headers)))
}

enum HeaderLine<'b> {
    BlockEnd,
    Header(Header<'b>),
    // The error and the offending byte, which was consumed.
    Invalid(Error, u8),
}

// Expects the window to start at the cursor, and leaves it so after a header.
#[inline]
fn parse_header_line<'b>(
    bytes: &mut Bytes<'b>,
    config: &HeaderParserConfig,
    is_first: bool,
) -> Result<HeaderLine<'b>> {
    macro_rules! skip_blanks {
        () => {
            while matches!(bytes.peek(), Some(b' ' | b'\t')) {
                bytes.next();
            }
            bytes.commit();
        };
    }

    if is_first && config.allow_space_before_first_header_name {
        skip_blanks!();
    }
    let mut b = next!(bytes);
    if b == b'\r' {
        line_feed!(bytes, Error::NewLine);
        return Ok(Status::Complete(HeaderLine::BlockEnd));
    }
    if b == b'\n' {
        return Ok(Status::Complete(HeaderLine::BlockEnd));
    }
    if !is_header_name_token(b) {
        return Ok(Status::Complete(HeaderLine::Invalid(Error::HeaderName, b)));
    }

    simd::match_header_name_vectored(bytes);
    b = next!(bytes);
    // SAFETY: one byte was consumed after the name, and header-name bytes are ASCII.
    let name = unsafe { str::from_utf8_unchecked(bytes.slice_skip(1)) };
    if config.allow_spaces_after_header_name {
        while is_blank(b) {
            b = next!(bytes);
        }
        bytes.commit();
    }
    if b != b':' {
        return Ok(Status::Complete(HeaderLine::Invalid(Error::HeaderName, b)));
    }

    let mut value = loop {
        // Blanks in front of the value are no part of it; with folding, neither are lines
        // that hold nothing else.
        if bytes.pos() == 0 {
            skip_blanks!();
        }
        simd::match_header_value_vectored(bytes);
        b = next!(bytes);
        let line_end = match b {
            b'\r' => {
                line_feed!(bytes, Error::HeaderValue);
                2
            }
            b'\n' => 1,
            _ => return Ok(Status::Complete(HeaderLine::Invalid(Error::HeaderValue, b))),
        };
        if config.allow_obsolete_multiline_headers {
            match bytes.peek() {
                None => return Ok(Status::Partial),
                Some(b' ' | b'\t') => {
                    if bytes.pos() == line_end {
                        bytes.commit();
                    }
                    continue;
                }
                Some(_) => {}
            }
        }
        // SAFETY: the line end was consumed after the value.
        break unsafe { bytes.slice_skip(line_end) };
    };
    while let [rest @ .., b' ' | b'\t' | b'\r' | b'\n'] = value {
        value = rest;
    }
    Ok(Status::Complete(HeaderLine::Header(Header { name, value })))
}

// Writes only initialized headers into `headers` and returns the ones written.
fn parse_headers_uninit<'h, 'b>(
    headers: &'h mut [MaybeUninit<Header<'b>>],
    bytes: &mut Bytes<'b>,
    config: &HeaderParserConfig,
) -> Result<&'h mut [Header<'b>]> {
    let mut count = 0;
    loop {
        match complete!(parse_header_line(bytes, config, count == 0)) {
            HeaderLine::BlockEnd => break,
            HeaderLine::Header(header) => {
                match headers.get_mut(count) {
                    Some(slot) => *slot = MaybeUninit::new(header),
                    None => return Err(Error::TooManyHeaders),
                }
                count += 1;
            }
            HeaderLine::Invalid(err, mut b) => {
                if !config.ignore_invalid_headers {
                    return Err(err);
                }
                loop {
                    match b {
                        b'\r' => {
                            line_feed!(bytes, err);
                            break;
                        }
                        b'\n' => break,
                        0 => return Err(err),
                        _ => b = next!(bytes),
                    }
                }
                bytes.commit();
            }
        }
    }
    let parsed: *mut [MaybeUninit<Header<'b>>] = &mut headers[..count];
    // SAFETY: the first `count` slots were written above, and `headers` is not used again.
    Ok(Status::Complete(unsafe { &mut *(parsed as *mut [Header<'b>]) }))
}

/// Parses the size line of a chunk of the chunked transfer coding.
///
/// On completion, returns the offset in `buf` after the line end and the chunk size.
pub fn parse_chunk_size(buf: &[u8]) -> result::Result<Status<(usize, u64)>, InvalidChunkSize> {
    enum Part {
        Digits,
        Blanks,
        Extension,
    }

    let mut bytes = Bytes::new(buf);
    let mut size: u64 = 0;
    let mut digits = 0;
    let mut part = Part::Digits;
    loop {
        match (next!(bytes), &part) {
            (b'\r', _) => {
                line_feed!(bytes, InvalidChunkSize);
                break;
            }
            (_, Part::Extension) => {}
            (b';', _) => part = Part::Extension,
            (b' ' | b'\t', _) => part = Part::Blanks,
            (b, Part::Digits) => match (b as char).to_digit(16) {
                // Sixteen digits are all that fit a u64.
                Some(digit) if digits < 16 => {
                    digits += 1;
                    size = size << 4 | u64::from(digit);
                }
                _ => return Err(InvalidChunkSize),
            },
            _ => return Err(InvalidChunkSize),
        }
    }
    Ok(Status::Complete((bytes.pos(), size)))
}
