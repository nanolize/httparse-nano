# httparse-nano

[![nanolized by nanolize](https://img.shields.io/badge/nanolized_by-nanolize-76B900?style=flat&labelColor=050607)](https://nanolize.github.io/nanolize-project-page/)
[![Upstream](https://img.shields.io/badge/upstream-seanmonstar%2Fhttparse%40a0fa552e-050607?style=flat&labelColor=16181B)](https://github.com/seanmonstar/httparse/tree/a0fa552e4e0fa9a5914a736ef3a556748fef709b)
[![Source Tokens](https://img.shields.io/badge/source_tokens-%E2%88%9245.7%25-76B900?style=flat&labelColor=050607)](#2-size--scope-breakdown)
[![Behavior Checks](https://img.shields.io/badge/behavior_checks-22%2F22_pass-76B900?style=flat&labelColor=050607)](#3-verification--benchmarks)
[![License](https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4C7614?style=flat&labelColor=050607)](LICENSE-MIT)
[![Verification Demo](https://img.shields.io/badge/demo-verification_report-76B900?style=flat&labelColor=050607)](https://nanolize.github.io/nanolize-project-page/results/httparse/)

A [*nanolize*](https://nanolize.github.io/nanolize-project-page/) rewrite of [`seanmonstar/httparse`](https://github.com/seanmonstar/httparse/tree/a0fa552e4e0fa9a5914a736ef3a556748fef709b) at commit `a0fa552e` — **45.7% fewer source tokens** excluding embedded inline `#[cfg(test)]` modules (**−67.0%** as raw job-reported tokens), keeping all **9 / 9 capabilities** and passing all **22 / 22 frozen behavior checks** and **1 / 1 installation check**.

> The original upstream README is preserved in [`README.md`](README.md). To inspect the exact rewrite diff against the upstream snapshot, run `git diff 261b6528 11e9648b` (the upstream snapshot and the rewrite, the first two commits of this repository).

---

## 1. Nanolization Summary

| Field | Value |
|---|---|
| **Upstream Repository** | [`seanmonstar/httparse`](https://github.com/seanmonstar/httparse) |
| **Base Commit** | [`a0fa552e4e0fa9a5914a736ef3a556748fef709b`](https://github.com/seanmonstar/httparse/tree/a0fa552e4e0fa9a5914a736ef3a556748fef709b) (`a0fa552e`) |
| **License** | MIT OR Apache-2.0 ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) |
| **Domain / Language** | Zero-copy HTTP/1.x parser · Rust (`no_std`-compatible) |
| **Scope** | `all` — **9 / 9** capabilities retained (`6` verified, `1` partial `httparse`, `1` kept verbatim `simd-x86`, `1` rewritten without offline fuzz check `fuzz-targets`; `0` dropped) |
| **Source Size (excl. inline tests & kept)** | **−45.7%** (excluding ~`13,757` tokens of inline `#[cfg(test)] mod tests` in upstream `src/lib.rs`) |
| **Job-Reported Size (excl. kept)** | `37,092 → 12,250` tokens (**−67.0%**, 33.03% retained; includes removed inline `#[cfg(test)]` modules) · `3,759 → 1,239` code lines (`12 → 11` files) |
| **Kept Verbatim** | `6` files · `6,689` tokens (byte-identical to upstream, incl. `simd-x86` & benchmark) |
| **Behavior Checks** | **22 / 22 passed** (`784` test cases; `14` designed test files + `4` scenario files = `18` files under `tests/nanolize_contracts/`) |
| **Installation Checks** | **1 / 1 passed** (`cargo build` / library compile & check) |
| **Performance Criteria** | Not measured (`performance=off`) |
| **Run Status** | `completed_with_gaps` (see [Section 4](#4-verification-scope--known-gaps)) |
| **Harness & Agent** | *nanolize* (`main@e79de5dd`, v0.8.0) · Claude Fable 5.2 (`effort=high`, `scope=all`, `unattended=on`, `pair=on`, `parallel=on`, `untested=rewrite`) · `2026-12-02` |
| **Interactive Demo** | [nanolize.github.io/nanolize-project-page/results/httparse/](https://nanolize.github.io/nanolize-project-page/results/httparse/) |

---

## 2. Size & Scope Breakdown

Measured across source and configuration files (excluding external `tests/`; tiktoken `cl100k_base`):

| Category | Files (Orig → Nano) | Lines (Orig → Nano) | Tokens (Orig → Nano) | Token Change |
|---|---:|---:|---:|---:|
| **Rewritten `src/` (excl. inline `#[cfg(test)]`)** | — | — | ~18,217 → 9,381 | **−45.7%** *(~48.5% est. on 6 `src/` files)* |
| **Job-reported source & config (excl. kept)** | 12 → 11 (code) | 3,759 → 1,239 | 37,092 → 12,250 | **−67.0%** *(incl. removed inline tests)* |
| **Kept verbatim** (unchanged bytes) | 6 → 6 | — | 6,689 → 6,689 | 0.0% |

**Important note on Rust inline tests:**
- Upstream `src/lib.rs` (`24,985` tokens) contains approximately `13,757` tokens of inline `#[cfg(test)] mod tests` that are not present in the rewritten `src/lib.rs`. Excluding inline tests gives the adjusted **−45.7%** source-token reduction (raw source-only including inline tests is `32,373 → 9,777`, `−69.8%`).

**What was kept verbatim (`6` files, `6,689` tokens):**
- `simd-x86` scanners (`src/simd/avx2.rs`, `src/simd/sse42.rs`, `src/simd/runtime.rs`), `benches/parse.rs`, and preserved metadata/config files.

---

## 3. Verification & Benchmarks

### 3.1 Run Verification Summary

| Verification Track | Result | Notes |
|---|---|---|
| **Frozen behavior checks** | **22 / 22 pass** | `784` test cases (`14` designed test files + `4` scenario files with `76` cases under `tests/nanolize_contracts/`) |
| **Installation checks** | **1 / 1 pass** | Crate compiles and checks cleanly via Cargo |
| **Performance criteria** | Not measured | `performance=off` for the 2026-12-02 benchmark batch |

### 3.2 Project-Page Demo Reference

- The interactive demo at [nanolize.github.io/nanolize-project-page/results/httparse/](https://nanolize.github.io/nanolize-project-page/results/httparse/) verifies **6 / 6 byte-identical** parse outputs (GET request, split POST, 404 response, refused messages, chunk sizes, `ParserConfig` switches) on the code of this repository against commit `a0fa552e`, and times six parsing benchmarks: the nano parser runs at `0.50×`–`0.97×` of the original's speed (`0.67×` on a browser's GET request, `0.50×` on 128 short header lines).

---

## 4. Verification Scope & Known Gaps

*nanolize* reports verification outcomes and boundaries explicitly rather than claiming complete equivalence:

- **Recorded run gaps (`completed_with_gaps`)**:
  - `behavior_obligations_incomplete` / `original_coverage_incomplete` / `current full behavior comparison missing or failed`: `fuzz-targets` (`fuzz/`) could not be tested in the offline run environment because `libfuzzer-sys` was unavailable; per `untested=rewrite`, `fuzz-targets` was rewritten without a runtime behavior check, leaving parent capability `httparse` marked partial.
  - **Carried code join check**: `simd-x86` (`src/simd/avx2.rs`, `sse42.rs`, `runtime.rs`) was kept verbatim; nanolize's static `carried_joins` check was `not_checked` for Rust.
  - **Inline unit tests**: The `99` inline `#[cfg(test)]` unit tests and `6` doctests in upstream `src/lib.rs` were not automatically converted as frozen checks; instead, `18` external contract/scenario test files (`784` cases) were designed and frozen against upstream before rewrite.
- **No performance checks**: Run executed with `performance=off`.

---

## 5. Quick Start

### Installation / Build

Requires Rust (`cargo`, edition 2021).

```bash
git clone https://github.com/nanolize/httparse-nano.git
cd httparse-nano

cargo build --release
```

### Basic Usage

```rust
use httparse::{Request, EMPTY_HEADER};

let mut headers = [EMPTY_HEADER; 16];
let mut req = Request::new(&mut headers);
let buf = b"GET /index.html HTTP/1.1\r\nHost: example.com\r\n\r\n";
let res = req.parse(buf).unwrap();
assert!(res.is_complete());
assert_eq!(req.method, Some("GET"));
assert_eq!(req.path, Some("/index.html"));
```

### Running Tests

```bash
# Run library and integration tests
cargo test

# Run criterion benchmarks
cargo bench
```

---

## 6. Repository Layout & Differences from Upstream

### Layout

- `src/` — Core HTTP/1.x parser (`lib.rs`, `iter.rs`, `simd/` with scalar, SWAR, NEON, SSE4.2, AVX2 scanners)
- `benches/` — Criterion benchmark suite (`benches/parse.rs`, kept verbatim)
- `fuzz/` — Fuzz targets
- `tests/` — Integration tests plus `18` frozen contract & scenario test files under `tests/nanolize_contracts/`
- `Cargo.toml` — Crate manifest

### Key Differences from Upstream (`a0fa552e`)

- **Consolidated modules**: `src/macros.rs` was folded into the rewritten parser modules (`12 → 11` non-kept code files); inline `#[cfg(test)]` unit tests in `src/lib.rs` were replaced by external frozen contract tests under `tests/nanolize_contracts/`.
- **Non-functional repo files trimmed**: `.github/` workflows were removed during nanolization.
- **Preserved documentation**: Upstream [`README.md`](README.md) is kept at the repository root with a top notice linking here, and [`LICENSE-MIT`](LICENSE-MIT) / [`LICENSE-APACHE`](LICENSE-APACHE) are preserved verbatim.
- **Inspecting exact changes**: Commit 1 (`261b6528`) is the unmodified upstream snapshot at `a0fa552e`; Commit 2 (`11e9648b`) applies the nanolized rewrite and documentation. Later commits change this document only.

---

## 7. About *nanolize*, License & Citation

[*nanolize*](https://nanolize.github.io/nanolize-project-page/) rewrites a repository from scratch into a nano one — cutting code tokens while preserving selected behaviors under frozen verification.

- **Project Page**: [nanolize.github.io/nanolize-project-page/](https://nanolize.github.io/nanolize-project-page/)
- **Documentation**: [ggeeyyi.github.io/nanolize-docs/](https://ggeeyyi.github.io/nanolize-docs/)
- **Organization**: [github.com/nanolize](https://github.com/nanolize)

### License & Attribution

This repository is a derivative work of [httparse](https://github.com/seanmonstar/httparse) and remains dual-licensed under **MIT OR Apache-2.0** (see [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE)). All original copyrights belong to Sean McArthur and httparse contributors.

### Citation

```bibtex
@misc{httparse,
  title        = {httparse: A tiny, safe, speedy, zero-copy HTTP/1.x parser},
  author       = {Sean McArthur},
  howpublished = {\url{https://github.com/seanmonstar/httparse}},
  year         = {2015}
}

@techreport{nanolize2026,
  title  = {nanolize Code with Agents},
  author = {{nanolize Contributors}},
  year   = {2026}
}
```
