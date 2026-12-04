//! `memcmp` of our own, in place of the C runtime's, for every comparison of
//! bytes in this program (slices compared with `==` among them).
//!
//! Under Wine the C runtime's `memcmp` compares eight bytes at a step (its
//! `ucrtbase.dll`), where Windows' compares 32: the threads that compare host
//! copies of title memory with what the title wrote spent 6.7 % of the
//! process's processor time in that loop (RTX 5060 prologue, run prof3).
//! Defined here, in the executable, the linker takes it before the import
//! library's; other modules keep their own. Thirty-two bytes at a step with
//! AVX2, four steps at a time: the program is built for x86-64-v3
//! (`build.sh`), and `run.rs` refuses a processor without AVX2. It was
//! sixteen bytes a step with SSE2; the 32-byte form is 1.2 to 1.6 times as
//! fast from 128 bytes up and the same under (timed on a 7800X3D,
//! docs/RESEARCH-CORE-PROCESSING.md, 3.6).
//!
//! On Windows itself the C runtime's own (`vcruntime140.dll`, 32 bytes a
//! step with AVX2) is called instead, found once: what runs there is what
//! ran before this file. Ours is used under Wine, or if that one is not found.

#[cfg(all(windows, target_arch = "x86_64"))]
type Compare = unsafe extern "C" fn(*const core::ffi::c_void, *const core::ffi::c_void, usize) -> i32;

/// The `memcmp` to call: 0 not decided yet, 1 ours ([`avx2`]), else the
/// address of the C runtime's.
#[cfg(all(windows, target_arch = "x86_64"))]
static CHOSEN: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[cfg(all(windows, target_arch = "x86_64"))]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> *mut core::ffi::c_void;
    fn LoadLibraryA(name: *const u8) -> *mut core::ffi::c_void;
    fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> usize;
}

/// Under Wine (its ntdll exports `wine_get_version`) ours; on Windows the C
/// runtime's. Neither lookup compares bytes with this program's `memcmp`.
#[cfg(all(windows, target_arch = "x86_64"))]
#[cold]
fn choose() -> usize {
    // SAFETY: plain module and export lookups with NUL-terminated names.
    let runtime = unsafe {
        let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
        if !ntdll.is_null() && GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()) != 0 {
            0
        } else {
            let mut module = GetModuleHandleA(c"vcruntime140.dll".as_ptr().cast());
            if module.is_null() {
                module = LoadLibraryA(c"vcruntime140.dll".as_ptr().cast());
            }
            if module.is_null() { 0 } else { GetProcAddress(module, c"memcmp".as_ptr().cast()) }
        }
    };
    let chosen = if runtime > 1 { runtime } else { 1 };
    CHOSEN.store(chosen, core::sync::atomic::Ordering::Relaxed);
    chosen
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const core::ffi::c_void, b: *const core::ffi::c_void, n: usize) -> i32 {
    let chosen = match CHOSEN.load(core::sync::atomic::Ordering::Relaxed) {
        0 => choose(),
        c => c,
    };
    if chosen == 1 {
        // SAFETY: as the caller promised.
        return unsafe { avx2(a, b, n) };
    }
    // SAFETY: the C runtime's `memcmp`, with what the caller passed.
    unsafe { core::mem::transmute::<usize, Compare>(chosen)(a, b, n) }
}

/// Ours: 32 bytes a step with AVX2, 128 bytes a turn, then single steps of
/// 32, one of 16 and the last bytes one at a time. Zero, or the difference of
/// the first two bytes that differ (as unsigned), as [`sse2`] gives it; the
/// callers (the C function's) take its sign.
#[cfg(all(windows, target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn avx2(a: *const core::ffi::c_void, b: *const core::ffi::c_void, n: usize) -> i32 {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    use core::arch::x86_64::{
        __m128i, __m256i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm256_and_si256,
        _mm256_cmpeq_epi8, _mm256_loadu_si256, _mm256_movemask_epi8,
    };
    // SAFETY: the caller passes `n` readable bytes at `a` and at `b`, as for
    // the C function; every load is a whole step inside them.
    unsafe {
        let mut i = 0usize;
        // The first differing byte of a step, by its mask of equal bytes
        // (the bits past the step set).
        let first = |at: usize, equal: u32| -> i32 {
            let k = at + (!equal).trailing_zeros() as usize;
            i32::from(*a.add(k)) - i32::from(*b.add(k))
        };
        let eq = |at: usize| {
            _mm256_cmpeq_epi8(
                _mm256_loadu_si256(a.add(at).cast::<__m256i>()),
                _mm256_loadu_si256(b.add(at).cast::<__m256i>()),
            )
        };
        while i + 128 <= n {
            let (e0, e1, e2, e3) = (eq(i), eq(i + 32), eq(i + 64), eq(i + 96));
            let all = _mm256_and_si256(_mm256_and_si256(e0, e1), _mm256_and_si256(e2, e3));
            if _mm256_movemask_epi8(all) != -1 {
                for (k, e) in [(0, e0), (32, e1), (64, e2), (96, e3)] {
                    let equal = _mm256_movemask_epi8(e) as u32;
                    if equal != u32::MAX {
                        return first(i + k, equal);
                    }
                }
            }
            i += 128;
        }
        while i + 32 <= n {
            let equal = _mm256_movemask_epi8(eq(i)) as u32;
            if equal != u32::MAX {
                return first(i, equal);
            }
            i += 32;
        }
        if i + 16 <= n {
            let equal = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(a.add(i).cast::<__m128i>()),
                _mm_loadu_si128(b.add(i).cast::<__m128i>()),
            )) as u32;
            if equal != 0xFFFF {
                return first(i, equal | !0xFFFF);
            }
            i += 16;
        }
        // The last bytes one at a time, read so that the compiler does not
        // make the loop a call of `memcmp` (this one).
        while i < n {
            let (x, y) = (core::ptr::read_volatile(a.add(i)), core::ptr::read_volatile(b.add(i)));
            if x != y {
                return i32::from(x) - i32::from(y);
            }
            i += 1;
        }
        0
    }
}

/// What ours was: sixteen bytes a step with SSE2. Kept for the tests, which
/// hold [`avx2`] against it.
#[cfg(all(test, windows, target_arch = "x86_64"))]
unsafe fn sse2(a: *const core::ffi::c_void, b: *const core::ffi::c_void, n: usize) -> i32 {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    use core::arch::x86_64::{__m128i, _mm_and_si128, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8};
    // SAFETY: the caller passes `n` readable bytes at `a` and at `b`, as for
    // the C function; unaligned loads read only inside them.
    unsafe {
        let mut i = 0usize;
        // The first differing byte of a 16-byte step whose mask is not full.
        let first = |at: usize, mask: i32| -> i32 {
            let k = at + (!(mask as u32) & 0xFFFF).trailing_zeros() as usize;
            i32::from(*a.add(k)) - i32::from(*b.add(k))
        };
        while i + 64 <= n {
            let eq = |k: usize| {
                _mm_cmpeq_epi8(
                    _mm_loadu_si128(a.add(i + k).cast::<__m128i>()),
                    _mm_loadu_si128(b.add(i + k).cast::<__m128i>()),
                )
            };
            let (e0, e1, e2, e3) = (eq(0), eq(16), eq(32), eq(48));
            let all = _mm_and_si128(_mm_and_si128(e0, e1), _mm_and_si128(e2, e3));
            if _mm_movemask_epi8(all) != 0xFFFF {
                for (k, e) in [(0, e0), (16, e1), (32, e2), (48, e3)] {
                    let mask = _mm_movemask_epi8(e);
                    if mask != 0xFFFF {
                        return first(i + k, mask);
                    }
                }
            }
            i += 64;
        }
        while i + 16 <= n {
            let mask = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(a.add(i).cast::<__m128i>()),
                _mm_loadu_si128(b.add(i).cast::<__m128i>()),
            ));
            if mask != 0xFFFF {
                return first(i, mask);
            }
            i += 16;
        }
        // The last bytes one at a time, read so that the compiler does not
        // make the loop a call of `memcmp` (this one).
        while i < n {
            let (x, y) = (core::ptr::read_volatile(a.add(i)), core::ptr::read_volatile(b.add(i)));
            if x != y {
                return i32::from(x) - i32::from(y);
            }
            i += 1;
        }
        0
    }
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod tests {
    /// The sign the C function gives, by the first differing byte (unsigned).
    fn reference(a: &[u8], b: &[u8]) -> i32 {
        for (x, y) in a.iter().zip(b) {
            if x != y {
                return i32::from(*x) - i32::from(*y);
            }
        }
        0
    }

    #[test]
    fn agrees_with_a_byte_at_a_time_at_every_length_and_place() {
        // To 300 bytes: turns of 128, steps of 32, the step of 16 and the
        // last bytes, each with the first difference at every place.
        let base: Vec<u8> = (0..304u32).map(|i| (i * 37 % 251) as u8).collect();
        for len in 0..=300 {
            for offset in 0..3 {
                let a = &base[offset..offset + len];
                // SAFETY: both slices hold `len` bytes.
                assert_eq!(unsafe { super::avx2(a.as_ptr().cast(), a.as_ptr().cast(), len) }, 0);
                // SAFETY: as above.
                assert_eq!(unsafe { super::sse2(a.as_ptr().cast(), a.as_ptr().cast(), len) }, 0);
                for at in 0..len {
                    for delta in [1u8, 0x80, 0xFF] {
                        let mut b = a.to_vec();
                        b[at] = b[at].wrapping_add(delta);
                        // What follows the first difference does not count.
                        if at + 1 < len {
                            b[len - 1] = !b[len - 1];
                        }
                        let want = reference(a, &b);
                        // SAFETY: as above.
                        let got = unsafe { super::avx2(a.as_ptr().cast(), b.as_ptr().cast(), len) };
                        assert_eq!(got, want, "len {len} at {at}");
                        // SAFETY: as above.
                        let back = unsafe { super::avx2(b.as_ptr().cast(), a.as_ptr().cast(), len) };
                        assert_eq!(back, -want, "the other way, len {len} at {at}");
                        // SAFETY: as above.
                        let before = unsafe { super::sse2(a.as_ptr().cast(), b.as_ptr().cast(), len) };
                        assert_eq!(before, want, "sse2, len {len} at {at}");
                        // SAFETY: as above.
                        let chosen = unsafe { super::memcmp(a.as_ptr().cast(), b.as_ptr().cast(), len) };
                        assert_eq!(chosen.signum(), want.signum(), "chosen, len {len} at {at}");
                    }
                }
            }
        }
    }

    /// What a compare of equal bytes costs (ignored: a measurement): the
    /// 32-byte form against the 16-byte one it replaced.
    #[test]
    #[ignore]
    fn compare_costs() {
        type Form = unsafe fn(*const core::ffi::c_void, *const core::ffi::c_void, usize) -> i32;
        // SAFETY: called below with two buffers of `n` bytes.
        let forms: [(&str, Form); 2] =
            [("sse2", |a, b, n| unsafe { super::sse2(a, b, n) }), ("avx2", |a, b, n| unsafe {
                super::avx2(a, b, n)
            })];
        for len in [16usize, 64, 128, 512, 4 << 10, 64 << 10] {
            let a: Vec<u8> = (0..len).map(|i| (i * 37 % 251) as u8).collect();
            let b = a.clone();
            let count = ((256usize << 20) / len).min(4_000_000);
            let mut line = format!("{len:>6} bytes:");
            for (name, form) in forms {
                let mut best = f64::MAX;
                for _ in 0..7 {
                    let began = std::time::Instant::now();
                    for _ in 0..count {
                        let (a, b) = (std::hint::black_box(a.as_ptr()), std::hint::black_box(b.as_ptr()));
                        // SAFETY: both hold `len` bytes.
                        assert_eq!(unsafe { form(a.cast(), b.cast(), len) }, 0);
                    }
                    best = best.min(began.elapsed().as_secs_f64());
                }
                line += &format!(
                    "  {name} {:.1} ns ({:.1} GB/s)",
                    best * 1e9 / count as f64,
                    count as f64 * len as f64 / best / 1e9
                );
            }
            println!("{line}");
        }
    }
}
