mod swar;

// Puts the items under `$when`, unless SIMD is switched off.
macro_rules! simd {
    ($when:meta: $($item:item)*) => {
        $(
            #[cfg(all(not(any(httparse_disable_simd, miri)), $when))]
            $item
        )*
    };
}

macro_rules! x86 {
    ($when:meta: $($item:item)*) => {
        simd! {
            all(any(target_arch = "x86", target_arch = "x86_64"), $when):
            $($item)*
        }
    };
}

x86! {
    all(any(feature = "std", target_feature = "sse4.2"), not(target_feature = "avx2")):
    mod sse42;
}

x86! {
    any(target_feature = "avx2", all(feature = "std", not(target_feature = "sse4.2"))):
    mod avx2;
}

x86! {
    all(feature = "std", not(any(target_feature = "sse4.2", target_feature = "avx2"))):
    mod runtime;
    pub use self::runtime::*;
}

x86! {
    any(target_feature = "sse4.2", target_feature = "avx2"):
    mod compile_time {
        #[cfg(target_feature = "avx2")]
        use super::avx2 as wide;
        #[cfg(not(target_feature = "avx2"))]
        use super::sse42 as wide;
        use crate::iter::Bytes;

        pub use super::swar::match_header_name_vectored;

        #[inline(always)]
        pub fn match_uri_vectored(bytes: &mut Bytes<'_>) {
            // SAFETY: the target feature of `wide` is enabled for the whole build.
            unsafe { wide::match_uri_vectored(bytes) }
        }

        #[inline(always)]
        pub fn match_header_value_vectored(bytes: &mut Bytes<'_>) {
            // SAFETY: as above.
            unsafe { wide::match_header_value_vectored(bytes) }
        }
    }
    pub use self::compile_time::*;
}

simd! {
    all(target_arch = "aarch64", target_feature = "neon"):
    mod neon;
    pub use self::neon::*;
}

#[cfg(not(all(
    not(any(httparse_disable_simd, miri)),
    any(
        all(target_arch = "aarch64", target_feature = "neon"),
        all(
            any(target_arch = "x86", target_arch = "x86_64"),
            any(feature = "std", target_feature = "sse4.2", target_feature = "avx2"),
        ),
    ),
)))]
pub use self::swar::*;
