// Scenarios of the byte cursor `Bytes`, reached the way the crate's benchmarks reach it:
// `httparse::_benchable::Bytes`. Each case walks one input and returns what the cursor
// showed on the way. Every unsafe call stays inside the bounds its documentation asks for.

use httparse::_benchable::Bytes;

fn state(b: &Bytes<'_>) -> String {
    let rest: &[u8] = b.as_ref();
    format!(
        "pos={} len={} empty={} peek={:?} rest={:?}",
        b.pos(),
        b.len(),
        b.is_empty(),
        b.peek(),
        String::from_utf8_lossy(rest)
    )
}

fn text(s: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(s))
}

fn empty_input() -> String {
    let mut b = Bytes::new(b"");
    let mut out = vec![state(&b)];
    out.push(format!("next={:?}", b.next()));
    out.push(format!("peek_n0={:?} peek_n1={:?}", b.peek_n::<0>(), b.peek_n::<1>()));
    out.push(format!("slice={}", text(b.slice())));
    out.push(state(&b));
    out.join("\n")
}

fn next_until_exhausted_and_twice_more() -> String {
    let mut b = Bytes::new(b"a\r\n");
    let mut out = vec![state(&b)];
    for _ in 0..5 {
        out.push(format!("next={:?} -> {}", b.next(), state(&b)));
    }
    out.join("\n")
}

fn request_line_taken_token_by_token() -> String {
    let mut b = Bytes::new(b"GET /path HTTP/1.1\r\n");
    let mut out = vec![state(&b)];
    // SAFETY: 4 <= len() == 20 and 1 <= 4 advanced
    let method = unsafe {
        b.advance(4);
        b.slice_skip(1)
    };
    out.push(format!("method={} -> {}", text(method), state(&b)));
    // SAFETY: 6 <= len() == 16 and 1 <= 6 advanced
    let path = unsafe {
        b.advance(6);
        b.slice_skip(1)
    };
    out.push(format!("path={} -> {}", text(path), state(&b)));
    out.push(format!("peek_n8={:?}", b.peek_n::<8>().map(|v| String::from_utf8_lossy(&v).into_owned())));
    // SAFETY: 8 <= len() == 10
    unsafe { b.advance(8) };
    out.push(format!("version={} -> {}", text(b.slice()), state(&b)));
    // SAFETY: 2 <= len() == 2
    unsafe { b.advance_and_commit(2) };
    out.push(format!("after_newline -> {}", state(&b)));
    out.push(format!("slice={}", text(b.slice())));
    out.join("\n")
}

fn slice_called_twice_in_a_row() -> String {
    let mut b = Bytes::new(b"twice");
    // SAFETY: 3 <= len() == 5
    unsafe { b.advance(3) };
    let first = text(b.slice());
    let second = text(b.slice());
    format!("first={} second={} -> {}", first, second, state(&b))
}

fn commit_between_reads() -> String {
    let mut b = Bytes::new(b"abcdef");
    let mut out = Vec::new();
    b.commit();
    out.push(format!("commit_at_start -> {}", state(&b)));
    b.next();
    b.next();
    out.push(format!("two_read -> {}", state(&b)));
    b.commit();
    out.push(format!("commit -> {}", state(&b)));
    b.commit();
    out.push(format!("commit_again -> {}", state(&b)));
    b.next();
    out.push(format!("slice={} -> {}", text(b.slice()), state(&b)));
    out.join("\n")
}

fn peek_n_of_every_size_up_to_one_past_the_end() -> String {
    let mut b = Bytes::new(b"abcd");
    b.next();
    let shown = |v: Option<&[u8]>| match v {
        Some(s) => text(s),
        None => "None".to_string(),
    };
    let out = vec![
        format!("0={}", shown(b.peek_n::<0>().as_ref().map(|a| &a[..]))),
        format!("1={}", shown(b.peek_n::<1>().as_ref().map(|a| &a[..]))),
        format!("2={}", shown(b.peek_n::<2>().as_ref().map(|a| &a[..]))),
        format!("3={}", shown(b.peek_n::<3>().as_ref().map(|a| &a[..]))),
        format!("4={}", shown(b.peek_n::<4>().as_ref().map(|a| &a[..]))),
        state(&b),
    ];
    out.join("\n")
}

fn peek_ahead_at_each_offset_to_the_end() -> String {
    let mut b = Bytes::new(b"wxyz");
    b.next();
    let mut out = Vec::new();
    for n in 0..=b.len() {
        // SAFETY: n <= len()
        out.push(format!("{}={:?}", n, unsafe { b.peek_ahead(n) }));
    }
    out.push(state(&b));
    out.join("\n")
}

fn set_cursor_forward_back_and_to_the_end() -> String {
    let mut b = Bytes::new(b"abcdefgh");
    let mut out = Vec::new();
    // SAFETY: start() + 5 lies inside the 8 bytes
    unsafe { b.set_cursor(b.start().add(5)) };
    out.push(format!("forward5 -> {}", state(&b)));
    // SAFETY: start() + 1 lies inside the 8 bytes
    unsafe { b.set_cursor(b.start().add(1)) };
    out.push(format!("back_to1 -> {}", state(&b)));
    // SAFETY: end() is the upper bound
    unsafe { b.set_cursor(b.end()) };
    out.push(format!("to_end -> {}", state(&b)));
    out.push(format!(
        "offsets cursor={} end={}",
        b.as_ptr() as usize - b.start() as usize,
        b.end() as usize - b.start() as usize
    ));
    out.push(format!("slice={} -> {}", text(b.slice()), state(&b)));
    out.push(format!(
        "offsets cursor={} end={}",
        b.as_ptr() as usize - b.start() as usize,
        b.end() as usize - b.start() as usize
    ));
    out.join("\n")
}

fn slice_skip_with_each_allowed_skip() -> String {
    let mut out = Vec::new();
    for skip in 0..=4usize {
        let mut b = Bytes::new(b"abcdXY");
        // SAFETY: 4 <= len() == 6 and skip <= 4 advanced
        let head = unsafe {
            b.advance(4);
            b.slice_skip(skip)
        };
        out.push(format!("skip{}={} -> {}", skip, text(head), state(&b)));
    }
    out.join("\n")
}

fn high_and_zero_bytes() -> String {
    let input: [u8; 5] = [0x00, 0xFF, 0x80, 0x7F, 0x0A];
    let mut b = Bytes::new(&input);
    let mut out = Vec::new();
    out.push(format!("peek_n5={:?}", b.peek_n::<5>()));
    while let Some(v) = b.next() {
        out.push(format!("next={} pos={} len={}", v, b.pos(), b.len()));
    }
    out.push(format!("slice={:?}", b.slice()));
    out.join("\n")
}

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("empty_input", empty_input),
        ("next_until_exhausted_and_twice_more", next_until_exhausted_and_twice_more),
        ("request_line_taken_token_by_token", request_line_taken_token_by_token),
        ("slice_called_twice_in_a_row", slice_called_twice_in_a_row),
        ("commit_between_reads", commit_between_reads),
        ("peek_n_of_every_size_up_to_one_past_the_end", peek_n_of_every_size_up_to_one_past_the_end),
        ("peek_ahead_at_each_offset_to_the_end", peek_ahead_at_each_offset_to_the_end),
        ("set_cursor_forward_back_and_to_the_end", set_cursor_forward_back_and_to_the_end),
        ("slice_skip_with_each_allowed_skip", slice_skip_with_each_allowed_skip),
        ("high_and_zero_bytes", high_and_zero_bytes),
    ]
}
