//! The title's buffer copies, done on the card at their place in the list.
//!
//! A buffer copy was done in title memory when its list was submitted, before
//! any draw of the submission ran, and the host copies refreshed after it.
//! That is another order than the list's: draws ahead of the copy read what
//! it put; of two copies to the same bytes with a draw behind each, both
//! draws read the second; a source that a dispatch of the same submission
//! writes first was read as it was before it; and a destination the
//! submissions in the air still read changed under them (where its host copy
//! has one side only, `crate::shadow::card_all`).
//!
//! Now the list copies, in the destination's host copy: out of the source's
//! host copy where shaders write that one, else out of upload memory of the
//! list that takes the source's bytes when the list is submitted (a source
//! shaders never wrote is the title's CPU's, or a copy's put there earlier in
//! the submission). What is written there is a shader's write from then on:
//! the bytes are declared, and what the card made of them is put into title
//! memory before the title is told of the submission.
//!
//! Title memory takes the copy at submission as well, as it did: fills of
//! upload memory, textures and host copies that lie over the same bytes read
//! it there. The reference of the destination's host copy takes the same
//! bytes ([`Shadow::placed_copy`]), so what the landing finds is what the card
//! made of them afterwards (a counter copied to zero and counted up; a source
//! that a shader wrote in between), and nothing is sent up over it. Where
//! flights in the air may write the source or the destination this is left to
//! the landing: what they wrote is not in title memory yet, and what they
//! will put there must not stand over this copy's bytes. If a step of the
//! submission reads the destination on the CPU, it waits for them instead
//! ([`Placed::waits`]).
//!
//! Copies to memory that has no host copy yet are done as before: nothing on
//! the card has read or written it. So are those of more than 8 MiB out of
//! memory shaders do not write (streaming).

use super::*;
use crate::shadow::Shadow;

/// The most bytes copied out of memory shaders do not write.
const MOST: usize = 8 << 20;

/// Since the last frame-rate line: copies at their place, their bytes, those
/// out of a host copy, and texture copies out of one.
pub(super) static STATS: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// What the CPU does at submission for a copy at its place in a list.
pub(super) struct Placed {
    pub(super) dst: usize,
    pub(super) src: usize,
    pub(super) len: usize,
    /// The destination's host copy.
    pub(super) shadow: std::sync::Arc<Shadow>,
    /// Upload memory the list copies from, to be given the source's bytes.
    from: Option<usize>,
    card_only: bool,
}

impl Placed {
    pub(super) fn card_only(&self) -> bool {
        self.card_only
    }

    /// Whether flights that write `written` are waited for.
    pub(super) fn waits(&self, written: &[(usize, usize)]) -> Waits {
        let source = touches(written, self.src, self.src + self.len);
        if source && self.from.is_some() {
            return Waits::Yes;
        }
        if self.card_only {
            return Waits::No;
        }
        match source || touches(written, self.dst, self.dst + self.len) {
            true => Waits::ForReaders,
            false => Waits::No,
        }
    }

    /// At submission, in the order of the steps: the list's upload memory
    /// takes the source's bytes and, if `free` (no flight in the air may write
    /// source or destination), title memory at the destination does. Gives
    /// the bytes if it took them.
    pub(super) fn prepare(&self, free: bool) -> Option<Vec<u8>> {
        if !free && self.from.is_none() {
            return None;
        }
        let mut bytes = vec![0u8; self.len];
        // (What is not there reads as zeros, as any copy's source.)
        copy_mapped(bytes.as_mut_ptr(), self.src as *const u8, self.len, false);
        if let Some(to) = self.from {
            // SAFETY: the list's own upload memory of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), to as *mut u8, self.len) };
        }
        if !free || self.card_only {
            return None;
        }
        copy_mapped(self.dst as *mut u8, bytes.as_ptr(), self.len, true);
        crate::watch::wrote(self.dst, self.len);
        // Title memory that is not all there was left alone.
        let mut there = vec![0u8; self.len];
        (read_into(self.dst as *const u8, &mut there) && there == bytes).then_some(bytes)
    }
}

/// Whether a copy waits for flights before its submission is prepared: not;
/// yes, as it takes a source on the CPU that they may write; or only if
/// another step of the submission reads its destination on the CPU.
pub(super) enum Waits {
    No,
    ForReaders,
    Yes,
}

/// Whether a step of `runs` reads on the CPU what one of their copies at its
/// place, ahead of it, waits for its readers ([`Waits::ForReaders`]) with.
pub(super) fn read_by(runs: &[&HostList], written: &[(usize, usize)]) -> bool {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let waits = |p: &Placed| matches!(p.waits(written), Waits::ForReaders);
    runs.iter().any(|list| {
        list.deferred().copies.iter().any(|step| {
            // What reads, by kind ([`READERS`]).
            let (read, kind) = match step {
                Step::Placed(p) => {
                    let read = p.from.is_some() && touches(&ranges, p.src, p.src + p.len);
                    if waits(p) {
                        join_ranges(&mut ranges, [(p.dst, p.dst + p.len)]);
                    }
                    (read, 0)
                }
                _ if ranges.is_empty() => (false, 0),
                &Step::Copy(_, src, len) => (touches(&ranges, src, src + len), 1),
                &Step::Fill(_, src, len) => (touches(&ranges, src, src + len), 2),
                Step::Texture(staging) => {
                    let (at, len) = staging.memory();
                    (touches(&ranges, at, at + len), 3)
                }
                Step::Host(_, (from, to)) => (touches(&ranges, *from, *to), 4),
                _ => (false, 0),
            };
            #[cfg(feature = "diagnostics")]
            if read {
                READERS[kind].fetch_add(1, Ordering::Relaxed);
            }
            let _ = kind;
            read
        })
    })
}

/// Diagnostics: the steps found reading what a copy at its place writes
/// ([`read_by`]) since the last frame line: another such copy, a buffer copy,
/// a fill, a texture, a step of ours.
#[cfg(feature = "diagnostics")]
pub(super) static READERS: [std::sync::atomic::AtomicU64; 5] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 5];

/// Everything recorded so far is done, and seen, before what follows.
///
/// # Safety
/// An open list.
pub(super) unsafe fn wait_for_all(host: &Host, list: &ID3D12GraphicsCommandList) {
    super::HOST_BARRIERS[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    static ENHANCED: OnceLock<bool> = OnceLock::new();
    let enhanced = *ENHANCED.get_or_init(|| {
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        // SAFETY: a feature structure of its size.
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut o).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && o.EnhancedBarriersSupported.as_bool()
    });
    // SAFETY: the caller's.
    unsafe {
        if enhanced && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
            let all = [D3D12_GLOBAL_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL,
                SyncAfter: D3D12_BARRIER_SYNC_ALL,
                AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
            }];
            list.Barrier(&[D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_GLOBAL,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pGlobalBarriers: all.as_ptr(),
                },
            }]);
            return;
        }
        let alias = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Aliasing: std::mem::ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                    pResourceBefore: std::mem::ManuallyDrop::new(None),
                    pResourceAfter: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        let uav = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        list.ResourceBarrier(&[alias, uav]);
    }
}

/// Whether copies of ours in a list wait with barriers that name what ran
/// since the list's last wait ([`HostList::since_wait`]) and copies, in
/// place of a full wait before and after each: on unless
/// `VICTORY_PRECISE_COPIES=0`. A full wait (`SYNC_ALL`, `ACCESS_COMMON`)
/// empties the card and every cache it can; nothing renders into a buffer,
/// so a copy needs neither.
pub(crate) fn precise_copies() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PRECISE_COPIES").is_none_or(|v| v != "0"))
}

/// Since the last frame line: waits before a copy of ours that named only
/// copies (nothing else ran since the list's last wait), that named
/// compute, that named draws (`[2]` counts both kinds of shader).
pub(crate) static NARROW: [std::sync::atomic::AtomicU64; 3] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 3];

/// The sync of the steps that may have written, or may still read, a buffer
/// a copy of ours is about to read or write: what `ran` names, and copies,
/// resolves and clears of unordered-access views always (cheap: the
/// driver's copies and clears are its own compute work).
fn ran_sync(ran: u8) -> i32 {
    let mut sync = D3D12_BARRIER_SYNC_COPY.0
        | D3D12_BARRIER_SYNC_RESOLVE.0
        | D3D12_BARRIER_SYNC_CLEAR_UNORDERED_ACCESS_VIEW.0;
    if ran & crate::waits::COMPUTE != 0 {
        sync |= D3D12_BARRIER_SYNC_COMPUTE_SHADING.0 | D3D12_BARRIER_SYNC_EXECUTE_INDIRECT.0;
    }
    if ran & crate::waits::DRAWS != 0 {
        sync |= D3D12_BARRIER_SYNC_DRAW.0 | D3D12_BARRIER_SYNC_EXECUTE_INDIRECT.0;
    }
    sync
}

/// One global barrier on `list`.
///
/// # Safety
/// An open list.
unsafe fn global(list: &ID3D12GraphicsCommandList7, barrier: D3D12_GLOBAL_BARRIER) {
    // SAFETY: the caller's; one barrier that lives through the call.
    unsafe {
        list.Barrier(&[D3D12_BARRIER_GROUP {
            Type: D3D12_BARRIER_TYPE_GLOBAL,
            NumBarriers: 1,
            Anonymous: D3D12_BARRIER_GROUP_0 {
                pGlobalBarriers: &barrier,
            },
        }]);
    }
}

impl HostList {
    /// Before a copy of ours at this place of the list: what ran since the
    /// last wait is done with the bytes ([`precise_copies`]), or everything
    /// is ([`wait_for_all`]).
    ///
    /// # Safety
    /// An open list.
    pub(super) unsafe fn wait_before_copy(&self, host: &Host) {
        let precise = precise_copies().then(|| self.list.precise()).flatten();
        let Some(precise) = precise else {
            // SAFETY: the caller's.
            unsafe { wait_for_all(host, &self.list) };
            self.waited(crate::waits::EVERY);
            return;
        };
        // (A list made for the compute queue runs no draws.)
        let ran = if self.made_as() == 2 {
            self.since_wait() & !crate::waits::DRAWS
        } else {
            self.since_wait()
        };
        NARROW[match ran & crate::waits::SHADERS {
            0 => 0,
            crate::waits::COMPUTE => 1,
            _ => 2,
        }]
        .fetch_add(1, Ordering::Relaxed);
        // (Nor resolves.)
        let (sync, resolve) = if self.made_as() == 2 {
            (ran_sync(ran) & !D3D12_BARRIER_SYNC_RESOLVE.0, 0)
        } else {
            (ran_sync(ran), D3D12_BARRIER_ACCESS_RESOLVE_DEST.0)
        };
        // SAFETY: the caller's.
        unsafe {
            global(
                precise,
                D3D12_GLOBAL_BARRIER {
                    SyncBefore: D3D12_BARRIER_SYNC(sync),
                    SyncAfter: D3D12_BARRIER_SYNC_COPY,
                    AccessBefore: D3D12_BARRIER_ACCESS(
                        D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0
                            | D3D12_BARRIER_ACCESS_COPY_DEST.0
                            | resolve,
                    ),
                    AccessAfter: D3D12_BARRIER_ACCESS(
                        D3D12_BARRIER_ACCESS_COPY_SOURCE.0 | D3D12_BARRIER_ACCESS_COPY_DEST.0,
                    ),
                },
            );
        }
        self.waited(ran);
    }

    /// After a copy of ours: what it wrote is seen by every later step
    /// ([`precise_copies`]), or everything is done ([`wait_for_all`]).
    ///
    /// # Safety
    /// An open list.
    pub(super) unsafe fn wait_after_copy(&self, host: &Host) {
        let precise = precise_copies().then(|| self.list.precise()).flatten();
        let Some(precise) = precise else {
            // SAFETY: the caller's.
            unsafe { wait_for_all(host, &self.list) };
            self.waited(crate::waits::EVERY);
            return;
        };
        // SAFETY: the caller's.
        unsafe {
            global(
                precise,
                D3D12_GLOBAL_BARRIER {
                    SyncBefore: D3D12_BARRIER_SYNC_COPY,
                    SyncAfter: D3D12_BARRIER_SYNC_ALL,
                    AccessBefore: D3D12_BARRIER_ACCESS_COPY_DEST,
                    AccessAfter: D3D12_BARRIER_ACCESS(
                        D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0
                            | D3D12_BARRIER_ACCESS_SHADER_RESOURCE.0
                            | D3D12_BARRIER_ACCESS_CONSTANT_BUFFER.0
                            | D3D12_BARRIER_ACCESS_INDIRECT_ARGUMENT.0
                            | D3D12_BARRIER_ACCESS_COPY_SOURCE.0
                            | D3D12_BARRIER_ACCESS_COPY_DEST.0
                            | if self.made_as() == 2 {
                                0
                            } else {
                                D3D12_BARRIER_ACCESS_VERTEX_BUFFER.0
                                    | D3D12_BARRIER_ACCESS_INDEX_BUFFER.0
                            },
                    ),
                },
            );
        }
        self.waited(crate::waits::COPIES);
    }
}

/// The host copy of `[src, src + len)` if shaders write it: what it holds at
/// a place in a list is not what title memory holds at submission.
fn shaders_own(src: usize, len: usize) -> Option<std::sync::Arc<Shadow>> {
    if crate::um::placeable(src as u64, len as u64)
        && let Some(placed) = crate::shadow::find(src as u64, len as u64).filter(|s| s.in_place())
    {
        return Some(placed);
    }
    crate::shadow::peek(src as u64, len as u64).filter(|s| s.in_place())
}

impl HostList {
    /// Copies `len` bytes of title memory at `src` to `dst`, at this place of
    /// the list (see the file). `false` if it is to be done at submission.
    pub(crate) fn place_copy(&self, dst: usize, src: usize, len: usize) -> bool {
        let Some(host) = host() else {
            return false;
        };
        let placed = crate::um::placeable(dst as u64, len as u64)
            .then(|| crate::shadow::find(dst as u64, len as u64).filter(|s| s.in_place()))
            .flatten();
        let Some(to) = placed.or_else(|| crate::shadow::peek(dst as u64, len as u64)) else {
            return false;
        };
        let card_only = to.in_place();
        let own = shaders_own(src, len);
        let scratch = match &own {
            Some(_) => None,
            None if len <= MOST => match self.scratch_at(len as u64) {
                Some(scratch) => Some(scratch),
                None => return false,
            },
            None => return false,
        };
        let at = to.offset(dst as u64);
        #[cfg(feature = "diagnostics")]
        let _port = super::rtstamps::port(|| &self.list, "port: placed copy");
        // What the title's CPU wrote around and under it so far goes first.
        if !card_only {
            to.refresh(self, dst as u64, len as u64);
        }
        // SAFETY (both): an open list; live buffers (the list holds the
        // copies and its scratch memory), ranges inside them.
        unsafe { self.wait_before_copy(host) };
        match (&own, &scratch) {
            (Some(from), _) => {
                if !from.in_place() {
                    from.refresh(self, src as u64, len as u64);
                }
                let offset = from.offset(src as u64);
                if from.buffer.as_raw() == to.buffer.as_raw() {
                    let Some(between) = self.between(host, len as u64) else {
                        return false;
                    };
                    unsafe {
                        self.list
                            .CopyBufferRegion(&between, 0, &from.buffer, offset, len as u64);
                        self.list.ResourceBarrier(&[transition(
                            &between,
                            D3D12_RESOURCE_STATE_COPY_DEST,
                            D3D12_RESOURCE_STATE_COPY_SOURCE,
                        )]);
                        // (The transition orders the two copies; the full
                        // wait stays only without precise copies.)
                        if !precise_copies() || self.list.precise().is_none() {
                            wait_for_all(host, &self.list);
                        }
                        self.list
                            .CopyBufferRegion(&to.buffer, at, &between, 0, len as u64);
                    }
                } else {
                    unsafe {
                        self.list
                            .CopyBufferRegion(&to.buffer, at, &from.buffer, offset, len as u64)
                    };
                }
                STATS[2].fetch_add(1, Ordering::Relaxed);
            }
            (None, Some((from, offset, _))) => unsafe {
                self.list
                    .CopyBufferRegion(&to.buffer, at, from, *offset, len as u64);
            },
            (None, None) => return false,
        }
        unsafe { self.wait_after_copy(host) };
        STATS[0].fetch_add(1, Ordering::Relaxed);
        STATS[1].fetch_add(len as u64, Ordering::Relaxed);
        to.gpu_writes(self, dst as u64, len as u64);
        let mut deferred = self.deferred();
        deferred.copies.push(Step::Placed(Placed {
            dst,
            src,
            len,
            shadow: to,
            from: scratch.map(|s| s.2 as usize),
            card_only,
        }));
        if !card_only {
            deferred.title_written();
        }
        self.changed_something();
        true
    }

    /// For a copy of `[src, src + len)` into a texture: a buffer (readable by
    /// copies) that holds what shaders wrote there, at this place of the list.
    /// `None` where shaders do not write it.
    pub(crate) fn place_source(&self, src: usize, len: usize) -> Option<ID3D12Resource> {
        let host = host()?;
        let from = shaders_own(src, len)?;
        let between = self.between(host, len as u64)?;
        if !from.in_place() {
            from.refresh(self, src as u64, len as u64);
        }
        STATS[3].fetch_add(1, Ordering::Relaxed);
        // SAFETY: an open list; live buffers, ranges inside them.
        unsafe {
            self.wait_before_copy(host);
            self.list.CopyBufferRegion(
                &between,
                0,
                &from.buffer,
                from.offset(src as u64),
                len as u64,
            );
            self.list.ResourceBarrier(&[transition(
                &between,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            // (The transition orders the texture copy after this one; only
            // the buffer it read stays to be ordered, and nothing writes it.)
            if !precise_copies() || self.list.precise().is_none() {
                wait_for_all(host, &self.list);
            }
        }
        Some(between)
    }

    /// A buffer on the card for this recording alone.
    fn between(&self, host: &Host, len: u64) -> Option<ID3D12Resource> {
        let buffer = host.uav_buffer(len.next_multiple_of(1 << 16))?;
        name(&buffer, || "bytes between copies".into());
        self.keep(&buffer);
        Some(buffer)
    }
}

#[cfg(test)]
mod tests {
    /// What copies with two sides cost to make: buffers of 64 KiB on the card
    /// and in the PC's memory.
    #[test]
    #[ignore]
    fn small_buffers_cost() {
        let Some(host) = super::host() else {
            return;
        };
        const N: usize = 1000;
        let used = || host.video_memory().map_or(0, |m| m[1] >> 20);
        let before = used();
        let t = crate::clock::Instant::now();
        let card: Vec<_> = (0..N).map(|_| host.uav_buffer(1 << 16)).collect();
        let card_us = t.elapsed().as_micros() as f64 / N as f64;
        let after = used();
        let t = crate::clock::Instant::now();
        let pc: Vec<_> = (0..N).map(|_| host.shared_buffer(1 << 16)).collect();
        let pc_us = t.elapsed().as_micros() as f64 / N as f64;
        println!(
            "{N} buffers of 64 KiB: on the card {card_us:.0} us each, {} MB of its memory; in the PC's memory {pc_us:.0} us each",
            after.saturating_sub(before)
        );
        drop((card, pc));
    }
}
