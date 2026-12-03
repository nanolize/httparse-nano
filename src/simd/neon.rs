use super::swar;
use crate::iter::Bytes;
use core::arch::aarch64::*;

// `invalid` maps 16 input bytes to lanes that are all-ones where the byte is outside the class.
#[inline(always)]
fn scan(bytes: &mut Bytes, invalid: impl Fn(uint8x16_t) -> uint8x16_t, tail: fn(&mut Bytes)) {
    while bytes.len() >= 16 {
        // SAFETY: 16 bytes are readable at the cursor, and this module is only compiled with NEON.
        let stop = unsafe {
            let lanes = invalid(vld1q_u8(bytes.as_ptr()));
            // Narrowed to four bits per lane, in input order from the low end on little endian.
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(lanes))))
        };
        if stop != 0 {
            let zero_bits = if cfg!(target_endian = "little") {
                stop.trailing_zeros()
            } else {
                stop.leading_zeros()
            };
            // SAFETY: a nonzero mask has fewer than 16 leading zero nibbles.
            unsafe { bytes.advance(zero_bits as usize / 4) };
            return;
        }
        // SAFETY: 16 bytes are left.
        unsafe { bytes.advance(16) };
    }
    tail(bytes)
}

// TOKEN_ROWS[low nibble] has bit `high nibble` set for a header-name byte; none is above 0x7f.
const TOKEN_ROWS: [u8; 16] = {
    let mut rows = [0; 16];
    let mut b = 0;
    while b < 128 {
        if crate::is_tchar(b as u8) {
            rows[b & 15] |= 1 << (b >> 4);
        }
        b += 1;
    }
    rows
};
const NIBBLE_BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];

#[inline]
pub fn match_header_name_vectored(bytes: &mut Bytes) {
    scan(
        bytes,
        // SAFETY: NEON is enabled; the loads read two 16-byte constants.
        |v| unsafe {
            let row = vqtbl1q_u8(vld1q_u8(TOKEN_ROWS.as_ptr()), vandq_u8(v, vdupq_n_u8(15)));
            let bit = vqtbl1q_u8(vld1q_u8(NIBBLE_BITS.as_ptr()), vshrq_n_u8::<4>(v));
            vceqzq_u8(vandq_u8(row, bit))
        },
        swar::match_header_name_vectored,
    )
}

#[inline]
pub fn match_header_value_vectored(bytes: &mut Bytes) {
    scan(
        bytes,
        // SAFETY: NEON is enabled.
        |v| unsafe {
            let control = vbicq_u8(vcltq_u8(v, vdupq_n_u8(b' ')), vceqq_u8(v, vdupq_n_u8(b'\t')));
            vorrq_u8(control, vceqq_u8(v, vdupq_n_u8(0x7f)))
        },
        swar::match_header_value_vectored,
    )
}

#[inline]
pub fn match_uri_vectored(bytes: &mut Bytes) {
    scan(
        bytes,
        // SAFETY: NEON is enabled.
        |v| unsafe { vorrq_u8(vcltq_u8(v, vdupq_n_u8(b'!')), vceqq_u8(v, vdupq_n_u8(0x7f))) },
        swar::match_uri_vectored,
    )
}
