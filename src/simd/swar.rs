use crate::{is_header_name_token, is_header_value_token, is_uri_token, Bytes};

const WORD: usize = core::mem::size_of::<usize>();

const fn splat(b: u8) -> usize {
    usize::from_ne_bytes([b; WORD])
}

// `stops` maps a word to zero when all its bytes are in the class; otherwise its first nonzero
// byte, in memory order, is at or before the first byte outside the class. A stop at a byte of
// the class is sorted out by `is_token`.
#[inline(always)]
fn scan(bytes: &mut Bytes, stops: impl Fn([u8; WORD]) -> usize, is_token: fn(u8) -> bool) {
    loop {
        if let Some(word) = bytes.peek_n::<WORD>() {
            let stop = stops(word);
            // Kept as a branch: a constant step lets long runs go at more than one word per
            // load-to-count latency.
            if stop == 0 {
                // SAFETY: WORD bytes were peeked.
                unsafe { bytes.advance(WORD) };
                continue;
            }
            let zero_bits = if cfg!(target_endian = "little") {
                stop.trailing_zeros()
            } else {
                stop.leading_zeros()
            };
            // SAFETY: a nonzero word has fewer than WORD leading zero bytes.
            unsafe { bytes.advance(zero_bits as usize / 8) };
        }
        match bytes.peek() {
            // SAFETY: peek found a byte at the cursor.
            Some(b) if is_token(b) => unsafe { bytes.bump() },
            _ => return,
        }
    }
}

// Sets the high bit of each byte that is below `min` or DEL. A borrow can also flag a byte of
// the class, but only a more significant one than a byte flagged by right.
#[inline(always)]
fn invisible(word: [u8; WORD], min: u8) -> usize {
    let x = usize::from_ne_bytes(word);
    let below_min = x.wrapping_sub(splat(1) * min as usize) & !x;
    let y = x ^ splat(0x7f);
    let is_del = y.wrapping_sub(splat(1)) & !y;
    (below_min | is_del) & splat(0x80)
}

#[inline]
pub fn match_uri_vectored(bytes: &mut Bytes) {
    scan(bytes, |word| invisible(word, b'!'), is_uri_token)
}

#[inline]
pub fn match_header_value_vectored(bytes: &mut Bytes) {
    scan(bytes, |word| invisible(word, b' '), is_header_value_token)
}

#[inline]
pub fn match_header_name_vectored(bytes: &mut Bytes) {
    scan(
        bytes,
        |word| usize::from_ne_bytes(word.map(|b| !is_header_name_token(b) as u8)),
        is_header_name_token,
    )
}
