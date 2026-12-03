use core::marker::PhantomData;
use core::slice;

// Invariant: start <= cursor <= end, all inside (or one past) the same slice.
// `start` is the window start: the position of the last commit.
#[allow(missing_docs)]
pub struct Bytes<'a> {
    start: *const u8,
    cursor: *const u8,
    end: *const u8,
    phantom: PhantomData<&'a [u8]>,
}

#[allow(missing_docs)]
impl<'a> Bytes<'a> {
    #[inline]
    pub fn new(slice: &'a [u8]) -> Bytes<'a> {
        let range = slice.as_ptr_range();
        Bytes {
            start: range.start,
            cursor: range.start,
            end: range.end,
            phantom: PhantomData,
        }
    }

    #[inline]
    pub fn pos(&self) -> usize {
        self.cursor as usize - self.start as usize
    }

    #[inline]
    pub fn peek(&self) -> Option<u8> {
        self.as_ref().first().copied()
    }

    /// # Safety
    ///
    /// `n <= self.len()`.
    #[inline]
    pub unsafe fn peek_ahead(&self, n: usize) -> Option<u8> {
        debug_assert!(n <= self.len());
        self.as_ref().get(n).copied()
    }

    #[inline]
    pub fn peek_n<const N: usize>(&self) -> Option<[u8; N]> {
        if self.len() < N {
            return None;
        }
        // SAFETY: at least N bytes are readable at the cursor, and arrays of u8 have alignment 1.
        Some(unsafe { *self.cursor.cast::<[u8; N]>() })
    }

    /// # Safety
    ///
    /// The cursor is not at the end.
    #[inline]
    pub unsafe fn bump(&mut self) {
        self.advance(1)
    }

    /// # Safety
    ///
    /// `n <= self.len()`.
    #[inline]
    pub unsafe fn advance(&mut self, n: usize) {
        debug_assert!(n <= self.len());
        self.cursor = self.cursor.add(n);
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.end as usize - self.cursor as usize
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cursor == self.end
    }

    #[inline]
    pub fn slice(&mut self) -> &'a [u8] {
        // SAFETY: skipping nothing is always in range.
        unsafe { self.slice_skip(0) }
    }

    /// # Safety
    ///
    /// `skip <= self.pos()`.
    #[inline]
    pub unsafe fn slice_skip(&mut self, skip: usize) -> &'a [u8] {
        debug_assert!(skip <= self.pos());
        let head = slice::from_raw_parts(self.start, self.pos() - skip);
        self.commit();
        head
    }

    #[inline]
    pub fn commit(&mut self) {
        self.start = self.cursor
    }

    /// # Safety
    ///
    /// `n <= self.len()`.
    #[inline]
    pub unsafe fn advance_and_commit(&mut self, n: usize) {
        self.advance(n);
        self.commit();
    }

    #[inline]
    pub fn as_ptr(&self) -> *const u8 {
        self.cursor
    }

    #[inline]
    pub fn start(&self) -> *const u8 {
        self.start
    }

    #[inline]
    pub fn end(&self) -> *const u8 {
        self.end
    }

    /// # Safety
    ///
    /// `self.start() <= ptr && ptr <= self.end()`.
    #[inline]
    pub unsafe fn set_cursor(&mut self, ptr: *const u8) {
        debug_assert!(self.start <= ptr && ptr <= self.end);
        self.cursor = ptr;
    }
}

impl AsRef<[u8]> for Bytes<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        // SAFETY: cursor..end lies inside the slice the cursor was made from.
        unsafe { slice::from_raw_parts(self.cursor, self.len()) }
    }
}

impl Iterator for Bytes<'_> {
    type Item = u8;

    #[inline]
    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        // SAFETY: peek found a byte at the cursor.
        unsafe { self.bump() };
        Some(b)
    }
}
