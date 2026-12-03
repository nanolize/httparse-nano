// Tests of the byte cursor `Bytes`, reached the way the crate's benchmarks reach it:
// `httparse::_benchable::Bytes`.
//
// Every unsafe call below stays inside the bounds its documentation asks for
// (never advancing past the end, never skipping more than was advanced).

use httparse::_benchable::Bytes;

fn rest<'b>(b: &'b Bytes<'_>) -> &'b [u8] {
    b.as_ref()
}

fn new_starts_at_the_first_byte() {
    let input: &[u8] = b"abc";
    let b = Bytes::new(input);
    assert_eq!(b.pos(), 0);
    assert_eq!(b.len(), 3);
    assert!(!b.is_empty());
    assert_eq!(b.peek(), Some(b'a'));
    assert_eq!(rest(&b), b"abc");
}

fn empty_input_has_nothing_to_read() {
    let input: &[u8] = b"";
    let mut b = Bytes::new(input);
    assert_eq!(b.pos(), 0);
    assert_eq!(b.len(), 0);
    assert!(b.is_empty());
    assert_eq!(b.peek(), None);
    assert_eq!(b.peek_n::<1>(), None);
    assert_eq!(b.peek_n::<0>(), Some([0u8; 0]));
    // SAFETY: 0 <= len()
    assert_eq!(unsafe { b.peek_ahead(0) }, None);
    assert_eq!(rest(&b), b"");
    assert_eq!(b.next(), None);
    assert_eq!(b.next(), None);
    assert_eq!(b.pos(), 0);
    assert_eq!(b.slice(), b"");
    assert_eq!(b.pos(), 0);
    assert!(b.is_empty());
}

fn single_byte_input() {
    let input: &[u8] = b"Z";
    let mut b = Bytes::new(input);
    assert_eq!(b.len(), 1);
    assert!(!b.is_empty());
    assert_eq!(b.peek(), Some(b'Z'));
    assert_eq!(b.peek_n::<1>(), Some([b'Z']));
    assert_eq!(b.peek_n::<2>(), None);
    assert_eq!(b.next(), Some(b'Z'));
    assert_eq!(b.pos(), 1);
    assert_eq!(b.len(), 0);
    assert!(b.is_empty());
    assert_eq!(b.peek(), None);
    assert_eq!(b.next(), None);
    assert_eq!(b.pos(), 1);
    assert_eq!(b.slice(), b"Z");
}

fn next_yields_each_byte_then_none() {
    let input: &[u8] = b"hey";
    let mut b = Bytes::new(input);
    assert_eq!(b.next(), Some(b'h'));
    assert_eq!((b.pos(), b.len()), (1, 2));
    assert_eq!(b.next(), Some(b'e'));
    assert_eq!((b.pos(), b.len()), (2, 1));
    assert_eq!(b.next(), Some(b'y'));
    assert_eq!((b.pos(), b.len()), (3, 0));
    assert!(b.is_empty());
    // At the end the cursor stays where it is, however often it is asked.
    assert_eq!(b.next(), None);
    assert_eq!(b.next(), None);
    assert_eq!((b.pos(), b.len()), (3, 0));
    assert_eq!(rest(&b), b"");
}

fn iterator_adapters_see_the_remaining_bytes() {
    let input: &[u8] = b"hello world";
    let all: Vec<u8> = Bytes::new(input).collect();
    assert_eq!(all, b"hello world".to_vec());

    let mut b = Bytes::new(input);
    // SAFETY: 6 <= len() == 11
    unsafe { b.advance(6) };
    let tail: Vec<u8> = b.by_ref().collect();
    assert_eq!(tail, b"world".to_vec());
    assert_eq!(b.pos(), 11);
    assert_eq!(b.next(), None);

    assert_eq!(Bytes::new(input).count(), 11);
    assert_eq!(Bytes::new(b"").count(), 0);
}

fn peek_does_not_move_the_cursor() {
    let input: &[u8] = b"xy";
    let mut b = Bytes::new(input);
    assert_eq!(b.peek(), Some(b'x'));
    assert_eq!(b.peek(), Some(b'x'));
    assert_eq!((b.pos(), b.len()), (0, 2));
    assert_eq!(b.next(), Some(b'x'));
    assert_eq!(b.peek(), Some(b'y'));
    assert_eq!(b.peek(), Some(b'y'));
    assert_eq!((b.pos(), b.len()), (1, 1));
    assert_eq!(b.next(), Some(b'y'));
    assert_eq!(b.peek(), None);
    assert_eq!((b.pos(), b.len()), (2, 0));
}

fn peek_n_needs_n_remaining_bytes() {
    let input: &[u8] = b"HTTP/1.1";
    let mut b = Bytes::new(input);
    assert_eq!(b.peek_n::<0>(), Some([0u8; 0]));
    assert_eq!(b.peek_n::<4>(), Some(*b"HTTP"));
    assert_eq!(b.peek_n::<7>(), Some(*b"HTTP/1."));
    assert_eq!(b.peek_n::<8>(), Some(*b"HTTP/1.1"));
    assert_eq!(b.peek_n::<9>(), None);
    assert_eq!(b.peek_n::<64>(), None);
    // Peeking leaves the cursor alone.
    assert_eq!((b.pos(), b.len()), (0, 8));

    // SAFETY: 5 <= len() == 8
    unsafe { b.advance(5) };
    assert_eq!(b.peek_n::<3>(), Some(*b"1.1"));
    assert_eq!(b.peek_n::<4>(), None);
    assert_eq!(b.peek_n::<8>(), None);

    // SAFETY: 3 <= len() == 3
    unsafe { b.advance(3) };
    assert_eq!(b.peek_n::<0>(), Some([0u8; 0]));
    assert_eq!(b.peek_n::<1>(), None);
}

fn peek_ahead_reads_relative_to_the_cursor() {
    let input: &[u8] = b"POST /";
    let mut b = Bytes::new(input);
    // SAFETY: every n is <= len() == 6
    unsafe {
        assert_eq!(b.peek_ahead(0), Some(b'P'));
        assert_eq!(b.peek_ahead(0), b.peek());
        assert_eq!(b.peek_ahead(4), Some(b' '));
        assert_eq!(b.peek_ahead(5), Some(b'/'));
        assert_eq!(b.peek_ahead(6), None);
    }
    assert_eq!((b.pos(), b.len()), (0, 6));

    // SAFETY: 4 <= len() == 6; then every n is <= len() == 2
    unsafe {
        b.advance(4);
        assert_eq!(b.peek_ahead(0), Some(b' '));
        assert_eq!(b.peek_ahead(1), Some(b'/'));
        assert_eq!(b.peek_ahead(2), None);
    }
    assert_eq!((b.pos(), b.len()), (4, 2));
}

fn advance_and_bump_move_the_cursor() {
    let input: &[u8] = b"0123456789";
    let mut b = Bytes::new(input);
    // SAFETY: the advances sum to 10 == len()
    unsafe {
        b.advance(0);
        assert_eq!((b.pos(), b.len(), b.peek()), (0, 10, Some(b'0')));
        b.bump();
        assert_eq!((b.pos(), b.len(), b.peek()), (1, 9, Some(b'1')));
        b.advance(1);
        assert_eq!((b.pos(), b.len(), b.peek()), (2, 8, Some(b'2')));
        b.advance(5);
        assert_eq!((b.pos(), b.len(), b.peek()), (7, 3, Some(b'7')));
        assert_eq!(rest(&b), b"789");
        b.bump();
        b.bump();
        assert_eq!((b.pos(), b.len(), b.peek()), (9, 1, Some(b'9')));
        assert!(!b.is_empty());
        b.advance(1);
    }
    assert_eq!((b.pos(), b.len(), b.peek()), (10, 0, None));
    assert!(b.is_empty());
    assert_eq!(rest(&b), b"");
    assert_eq!(b.next(), None);
}

fn as_ref_is_the_unread_tail() {
    let input: &[u8] = b"key: value";
    let mut b = Bytes::new(input);
    assert_eq!(rest(&b), b"key: value");
    assert_eq!(b.next(), Some(b'k'));
    assert_eq!(rest(&b), b"ey: value");
    // SAFETY: 4 <= len() == 9
    unsafe { b.advance(4) };
    assert_eq!(rest(&b), b"value");
    assert_eq!(rest(&b).len(), b.len());
    // A commit does not change what is left to read.
    b.commit();
    assert_eq!(rest(&b), b"value");
    // SAFETY: 5 <= len() == 5
    unsafe { b.advance(5) };
    assert_eq!(rest(&b), b"");
}

fn slice_takes_what_was_read_since_the_last_commit() {
    let input: &[u8] = b"GET /x HTTP";
    let mut b = Bytes::new(input);
    // Nothing read yet: an empty slice.
    assert_eq!(b.slice(), b"");
    assert_eq!((b.pos(), b.len()), (0, 11));

    // SAFETY: 3 <= len() == 11
    unsafe { b.advance(3) };
    assert_eq!(b.pos(), 3);
    assert_eq!(b.slice(), b"GET");
    // Taking the slice commits: the position counts from the commit now,
    // the unread tail is untouched.
    assert_eq!((b.pos(), b.len()), (0, 8));
    assert_eq!(rest(&b), b" /x HTTP");
    // A second slice straight away is empty.
    assert_eq!(b.slice(), b"");
    assert_eq!((b.pos(), b.len()), (0, 8));

    assert_eq!(b.next(), Some(b' '));
    assert_eq!(b.slice(), b" ");
    assert_eq!(b.next(), Some(b'/'));
    assert_eq!(b.next(), Some(b'x'));
    assert_eq!(b.pos(), 2);
    assert_eq!(b.slice(), b"/x");

    // SAFETY: 5 <= len() == 5
    unsafe { b.advance(5) };
    assert_eq!(b.slice(), b" HTTP");
    assert_eq!((b.pos(), b.len()), (0, 0));
    assert_eq!(b.slice(), b"");
}

fn slice_of_everything() {
    let input: &[u8] = b"whole";
    let mut b = Bytes::new(input);
    while b.next().is_some() {}
    assert_eq!(b.pos(), 5);
    assert_eq!(b.slice(), b"whole");
    assert_eq!((b.pos(), b.len()), (0, 0));
    assert!(b.is_empty());
}

fn slice_outlives_the_cursor() {
    let input: Vec<u8> = b"Host: a".to_vec();
    let taken: &[u8];
    {
        let mut b = Bytes::new(&input);
        // SAFETY: 4 <= len() == 7
        unsafe { b.advance(4) };
        taken = b.slice();
    }
    assert_eq!(taken, b"Host");
}

fn slice_skip_leaves_out_the_last_bytes_read() {
    let input: &[u8] = b"GET /x\r\nrest";
    let mut b = Bytes::new(input);
    // SAFETY: 4 <= len() == 12, and 1 <= 4 advanced
    let method = unsafe {
        b.advance(4);
        b.slice_skip(1)
    };
    assert_eq!(method, b"GET");
    // The skipped byte is committed with the rest: nothing of it comes back.
    assert_eq!((b.pos(), b.len()), (0, 8));
    assert_eq!(rest(&b), b"/x\r\nrest");
    assert_eq!(b.slice(), b"");

    // SAFETY: 4 <= len() == 8, and 2 <= 4 advanced
    let path = unsafe {
        b.advance(4);
        b.slice_skip(2)
    };
    assert_eq!(path, b"/x");
    assert_eq!((b.pos(), b.len()), (0, 4));

    // SAFETY: 4 <= len() == 4, and 0 <= 4 advanced
    let all = unsafe {
        b.advance(4);
        b.slice_skip(0)
    };
    assert_eq!(all, b"rest");
    assert_eq!((b.pos(), b.len()), (0, 0));
}

fn slice_skip_of_all_that_was_read_is_empty() {
    let input: &[u8] = b"abcdef";
    let mut b = Bytes::new(input);
    // SAFETY: 3 <= len() == 6, and 3 <= 3 advanced
    let none = unsafe {
        b.advance(3);
        b.slice_skip(3)
    };
    assert_eq!(none, b"");
    assert_eq!((b.pos(), b.len()), (0, 3));
    assert_eq!(rest(&b), b"def");
    // SAFETY: nothing advanced since the commit, and 0 is skipped
    assert_eq!(unsafe { b.slice_skip(0) }, b"");
}

fn commit_restarts_the_position() {
    let input: &[u8] = b"abcdef";
    let mut b = Bytes::new(input);
    // A commit before anything was read changes nothing.
    b.commit();
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 6, Some(b'a')));

    assert_eq!(b.next(), Some(b'a'));
    assert_eq!(b.next(), Some(b'b'));
    assert_eq!(b.pos(), 2);
    b.commit();
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 4, Some(b'c')));
    // Committing twice is the same as once.
    b.commit();
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 4, Some(b'c')));

    assert_eq!(b.next(), Some(b'c'));
    assert_eq!(b.pos(), 1);
    // What was committed is not part of a later slice.
    assert_eq!(b.slice(), b"c");
    assert_eq!(rest(&b), b"def");
}

fn advance_and_commit_skips_without_keeping() {
    let input: &[u8] = b"\r\nName: v";
    let mut b = Bytes::new(input);
    // SAFETY: 2 <= len() == 9
    unsafe { b.advance_and_commit(2) };
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 7, Some(b'N')));
    assert_eq!(b.slice(), b"");

    // SAFETY: 4 <= len() == 7
    unsafe { b.advance(4) };
    assert_eq!(b.slice(), b"Name");

    // SAFETY: 0 <= len()
    unsafe { b.advance_and_commit(0) };
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 3, Some(b':')));

    assert_eq!(b.next(), Some(b':'));
    // SAFETY: 1 <= len() == 2
    unsafe { b.advance_and_commit(1) };
    // The byte read before it is committed too.
    assert_eq!((b.pos(), b.len()), (0, 1));
    assert_eq!(b.next(), Some(b'v'));
    assert_eq!(b.slice(), b"v");
    assert!(b.is_empty());
}

fn pointers_follow_start_cursor_and_end() {
    let input: &[u8] = b"0123456789";
    let base = input.as_ptr();
    let mut b = Bytes::new(input);
    assert!(b.start() == base);
    assert!(b.as_ptr() == base);
    assert!(b.end() == base.wrapping_add(10));

    // SAFETY: 4 <= len() == 10
    unsafe { b.advance(4) };
    assert!(b.start() == base);
    assert!(b.as_ptr() == base.wrapping_add(4));
    assert!(b.end() == base.wrapping_add(10));

    b.commit();
    assert!(b.start() == base.wrapping_add(4));
    assert!(b.as_ptr() == base.wrapping_add(4));
    assert!(b.end() == base.wrapping_add(10));

    assert_eq!(b.next(), Some(b'4'));
    assert!(b.start() == base.wrapping_add(4));
    assert!(b.as_ptr() == base.wrapping_add(5));

    assert_eq!(b.slice(), b"4");
    assert!(b.start() == base.wrapping_add(5));

    // SAFETY: 5 <= len() == 5
    unsafe { b.advance(5) };
    assert!(b.as_ptr() == b.end());
    assert!(b.start() == base.wrapping_add(5));
    assert!(b.end() == base.wrapping_add(10));
    // The pointers and the counters tell the same story.
    assert_eq!(b.as_ptr() as usize - b.start() as usize, b.pos());
    assert_eq!(b.pos(), 5);
    assert_eq!(b.end() as usize - b.as_ptr() as usize, b.len());
    assert_eq!(b.len(), 0);
}

fn pointers_of_an_empty_input_coincide() {
    let input: &[u8] = &[];
    let b = Bytes::new(input);
    assert!(b.start() == input.as_ptr());
    assert!(b.as_ptr() == input.as_ptr());
    assert!(b.end() == input.as_ptr());
}

fn set_cursor_moves_within_the_buffer() {
    let input: &[u8] = b"abcdefgh";
    let base = input.as_ptr();
    let mut b = Bytes::new(input);

    // SAFETY: start() + 5 lies inside the 8 bytes of the buffer
    unsafe { b.set_cursor(b.start().add(5)) };
    assert_eq!((b.pos(), b.len(), b.peek()), (5, 3, Some(b'f')));
    assert!(b.as_ptr() == base.wrapping_add(5));
    assert_eq!(rest(&b), b"fgh");

    // Backwards, to where the last commit was.
    // SAFETY: start() <= start() <= end()
    unsafe { b.set_cursor(b.start()) };
    assert_eq!((b.pos(), b.len(), b.peek()), (0, 8, Some(b'a')));

    // To the very end.
    // SAFETY: start() <= end() <= end()
    unsafe { b.set_cursor(b.end()) };
    assert_eq!((b.pos(), b.len(), b.peek()), (8, 0, None));
    assert!(b.is_empty());
    assert_eq!(b.next(), None);
    assert_eq!(b.slice(), b"abcdefgh");
}

fn set_cursor_after_a_commit_counts_from_the_commit() {
    let input: &[u8] = b"abcdefgh";
    let mut b = Bytes::new(input);
    // SAFETY: 3 <= len() == 8
    unsafe { b.advance_and_commit(3) };
    // SAFETY: as_ptr() + 2 lies between start() and end()
    unsafe { b.set_cursor(b.as_ptr().add(2)) };
    assert_eq!((b.pos(), b.len(), b.peek()), (2, 3, Some(b'f')));
    assert_eq!(b.slice(), b"de");
    assert_eq!(rest(&b), b"fgh");
}

fn every_byte_value_passes_through_unchanged() {
    let input: Vec<u8> = (0u16..=255).map(|v| v as u8).collect();
    let mut b = Bytes::new(&input);
    assert_eq!(b.len(), 256);
    assert_eq!(b.peek(), Some(0u8));
    assert_eq!(b.peek_n::<3>(), Some([0u8, 1, 2]));
    // SAFETY: 255 <= len() == 256
    unsafe { b.advance(255) };
    assert_eq!(b.pos(), 255);
    assert_eq!(b.peek(), Some(0xFFu8));
    assert_eq!(b.next(), Some(0xFFu8));
    assert_eq!(b.pos(), 256);
    assert_eq!(b.next(), None);
    let all = b.slice();
    assert_eq!(all.len(), 256);
    assert_eq!(all, &input[..]);
}

fn positions_beyond_a_byte_are_counted() {
    let input: Vec<u8> = (0u32..1000).map(|v| (v % 251) as u8).collect();
    let mut b = Bytes::new(&input);
    assert_eq!(b.len(), 1000);
    // SAFETY: 700 <= len() == 1000
    unsafe { b.advance(700) };
    assert_eq!((b.pos(), b.len()), (700, 300));
    assert_eq!(b.peek(), Some((700u32 % 251) as u8));
    assert_eq!(b.peek_n::<2>(), Some([(700u32 % 251) as u8, (701u32 % 251) as u8]));
    // SAFETY: 299 <= len() == 300
    assert_eq!(unsafe { b.peek_ahead(299) }, Some((999u32 % 251) as u8));
    // SAFETY: 300 <= len() == 300
    assert_eq!(unsafe { b.peek_ahead(300) }, None);
    // SAFETY: 200 <= 700 advanced
    let head = unsafe { b.slice_skip(200) };
    assert_eq!(head, &input[..500]);
    assert_eq!((b.pos(), b.len()), (0, 300));
    assert_eq!(rest(&b), &input[700..]);
}

fn two_cursors_over_one_buffer_are_independent() {
    let input: &[u8] = b"shared";
    let mut first = Bytes::new(input);
    let mut second = Bytes::new(input);
    // SAFETY: 4 <= len() == 6
    unsafe { first.advance(4) };
    assert_eq!(first.slice(), b"shar");
    assert_eq!((second.pos(), second.len(), second.peek()), (0, 6, Some(b's')));
    assert_eq!(second.next(), Some(b's'));
    assert_eq!((first.pos(), first.len(), first.peek()), (0, 2, Some(b'e')));
    assert_eq!(second.slice(), b"s");
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("new_starts_at_the_first_byte", new_starts_at_the_first_byte),
        ("empty_input_has_nothing_to_read", empty_input_has_nothing_to_read),
        ("single_byte_input", single_byte_input),
        ("next_yields_each_byte_then_none", next_yields_each_byte_then_none),
        ("iterator_adapters_see_the_remaining_bytes", iterator_adapters_see_the_remaining_bytes),
        ("peek_does_not_move_the_cursor", peek_does_not_move_the_cursor),
        ("peek_n_needs_n_remaining_bytes", peek_n_needs_n_remaining_bytes),
        ("peek_ahead_reads_relative_to_the_cursor", peek_ahead_reads_relative_to_the_cursor),
        ("advance_and_bump_move_the_cursor", advance_and_bump_move_the_cursor),
        ("as_ref_is_the_unread_tail", as_ref_is_the_unread_tail),
        ("slice_takes_what_was_read_since_the_last_commit", slice_takes_what_was_read_since_the_last_commit),
        ("slice_of_everything", slice_of_everything),
        ("slice_outlives_the_cursor", slice_outlives_the_cursor),
        ("slice_skip_leaves_out_the_last_bytes_read", slice_skip_leaves_out_the_last_bytes_read),
        ("slice_skip_of_all_that_was_read_is_empty", slice_skip_of_all_that_was_read_is_empty),
        ("commit_restarts_the_position", commit_restarts_the_position),
        ("advance_and_commit_skips_without_keeping", advance_and_commit_skips_without_keeping),
        ("pointers_follow_start_cursor_and_end", pointers_follow_start_cursor_and_end),
        ("pointers_of_an_empty_input_coincide", pointers_of_an_empty_input_coincide),
        ("set_cursor_moves_within_the_buffer", set_cursor_moves_within_the_buffer),
        ("set_cursor_after_a_commit_counts_from_the_commit", set_cursor_after_a_commit_counts_from_the_commit),
        ("every_byte_value_passes_through_unchanged", every_byte_value_passes_through_unchanged),
        ("positions_beyond_a_byte_are_counted", positions_beyond_a_byte_are_counted),
        ("two_cursors_over_one_buffer_are_independent", two_cursors_over_one_buffer_are_independent),
    ]
}
