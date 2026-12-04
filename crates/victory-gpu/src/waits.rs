#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::*;

pub(crate) const COMPUTE: u8 = 1;
pub(crate) const DRAWS: u8 = 2;
pub(crate) const SHADERS: u8 = COMPUTE | DRAWS;
const UNNAMED: u8 = 4;
/// A barrier of the group names indirect arguments final ([`finals`]).
const FINAL: u8 = 8;
/// What a group waits for beside shaders, when [`named_more`] is on: copies
/// and resolves, clears of unordered-access views, and everything (the
/// group's sync names "all"). Before, a group with any of these was
/// unnamed and went to the list as a legacy UAV barrier.
pub(crate) const COPIES: u8 = 16;
pub(crate) const CLEARS: u8 = 32;
pub(crate) const EVERY: u8 = 64;
/// Every bit [`after`] reads.
const WAITS: u8 = SHADERS | COPIES | CLEARS | EVERY;

const GLOBAL: u32 = 0;
const TEXTURE: u32 = 1;
const BUFFER: u32 = 2;
const MOST: u32 = 4096;

#[repr(C)]
struct Group {
    kind: u32,
    count: u32,
    barriers: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Scope {
    sync_before: u32,
    sync_after: u32,
    access_before: u32,
    access_after: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Asked(u8);

impl Asked {
    pub(crate) const ALL: Asked = Asked(SHADERS | UNNAMED);

    pub(crate) unsafe fn of(count: u32, groups: *const u8) -> Asked {
        if groups.is_null() || count > MOST {
            return Asked::ALL;
        }
        let mut asked = 0;
        for g in 0..count as usize {
            let group = unsafe { groups.cast::<Group>().add(g).read_unaligned() };
            let stride = match group.kind {
                GLOBAL => 16,
                TEXTURE => 64,
                BUFFER => 40,
                _ => return Asked::ALL,
            };
            if group.count > MOST || (group.count > 0 && group.barriers.is_null()) {
                return Asked::ALL;
            }
            for b in 0..group.count as usize {
                let scope = unsafe {
                    group
                        .barriers
                        .add(b * stride)
                        .cast::<Scope>()
                        .read_unaligned()
                };
                #[cfg(all(windows, feature = "diagnostics"))]
                seen(group.kind, scope);
                asked |= waited(group.kind, scope);
                if group.kind != TEXTURE && finals(scope) {
                    asked |= FINAL;
                }
            }
        }
        Asked(asked)
    }

    pub(crate) fn word(self) -> u64 {
        u64::from(self.0)
    }

    pub(crate) fn from_word(word: u64) -> Asked {
        Asked(word as u8 & (WAITS | UNNAMED | FINAL))
    }

    /// Whether the group names indirect arguments final: a barrier of a
    /// buffer, or of everything, to the indirect-argument access or the
    /// indirect execution's stage, or one that does not say
    /// (`crate::indirect::batch::final_only`).
    pub(crate) fn finals(self) -> bool {
        self.0 & (FINAL | UNNAMED) != 0
    }

    /// The shader stages the group waits for (what ends a batch of
    /// clamps, `crate::draw::State::group_synced`).
    pub(crate) fn stages(self) -> u8 {
        self.0 & SHADERS
    }

    /// What [`after`] is given for the group: its shader stages, and the
    /// copies, clears or everything it names ([`named_more`]).
    pub(crate) fn waits(self) -> u8 {
        self.0 & WAITS
    }

    pub(crate) fn named(self) -> bool {
        self.0 & UNNAMED == 0
    }
}

/// Whether what comes after `scope`'s barrier may read indirect arguments:
/// the indirect-argument access (0x200), the indirect execution's stage
/// (0x800), or every stage (0x1) with the common access (0), which allows
/// that read.
fn finals(scope: Scope) -> bool {
    const NO_ACCESS: u32 = 0x8000_0000;
    const ARGUMENT: u32 = 0x200;
    const EXECUTE: u32 = 0x800;
    const ALL: u32 = 0x1;
    (scope.access_after != NO_ACCESS && scope.access_after & ARGUMENT != 0)
        || scope.sync_after & EXECUTE != 0
        || (scope.sync_after & ALL != 0 && scope.access_after == 0)
}

fn waited(kind: u32, scope: Scope) -> u8 {
    const NONE: u32 = 0;
    const NO_ACCESS: u32 = 0x8000_0000;
    const UNORDERED: u32 = 0x10;
    const DRAWING: u32 = 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40;
    const COMPUTING: u32 = 0x80 | 0x800;
    const SHADING: u32 = 0x1000 | 0x2000;
    const READS: u32 = 0x1 | 0x2 | 0x4 | 0x40 | 0x80 | 0x200 | 0x800 | 0x2000 | 0x4000 | 0x1_0000;
    if scope.sync_before == NONE || scope.access_before == NO_ACCESS {
        return 0;
    }
    let reads = |access: u32| access != 0 && access & !READS == 0;
    if reads(scope.access_before) && (reads(scope.access_after) || scope.access_after == NO_ACCESS)
    {
        return 0;
    }
    if kind == TEXTURE {
        let unordered =
            |access: u32| access == 0 || (access != NO_ACCESS && access & UNORDERED != 0);
        if !unordered(scope.access_before) && !unordered(scope.access_after) {
            return 0;
        }
    }
    // Copy and resolve, clear of an unordered-access view, all.
    const COPYING: u32 = 0x200 | 0x400;
    const CLEARING: u32 = 0x8000;
    const ALL_SYNC: u32 = 0x1;
    let named = DRAWING | COMPUTING | SHADING;
    let more = if named_more() {
        COPYING | CLEARING | ALL_SYNC
    } else {
        0
    };
    if scope.sync_before & !(named | more) != 0 {
        return SHADERS | UNNAMED;
    }
    let mut stages = 0;
    if scope.sync_before & ALL_SYNC & more != 0 {
        stages |= SHADERS | COPIES | CLEARS | EVERY;
    }
    if scope.sync_before & COPYING & more != 0 {
        stages |= COPIES;
    }
    if scope.sync_before & CLEARING & more != 0 {
        stages |= CLEARS;
    }
    if scope.sync_before & (COMPUTING | SHADING) != 0 {
        stages |= COMPUTE;
    }
    if scope.sync_before & (DRAWING | SHADING) != 0 {
        stages |= DRAWS;
    }
    stages
}

/// Whether a title barrier group whose sync names copies, resolves, clears of
/// unordered-access views or everything is recorded as one precise barrier
/// that names them ([`after`]), not as a legacy UAV barrier: on unless
/// `VICTORY_NAMED_BARRIERS=0`. On the floor a legacy UAV barrier costs 0.75
/// microseconds a dispatch against 0.44 for a precise one (`indirect::floor`).
pub(crate) fn named_more() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_NAMED_BARRIERS").is_none_or(|v| v != "0"))
}

#[cfg(windows)]
pub(crate) fn precise() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let Some(host) = crate::host::host() else {
            return false;
        };
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut options).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && options.EnhancedBarriersSupported.as_bool()
    })
}

/// [`after`] for a list of `kind` as made (2: for the compute queue): there
/// only what that queue has, compute shading and copies after the barrier,
/// no vertex or index buffers.
#[cfg(windows)]
pub(crate) fn after_on(stages: u8, made_as: u8) -> D3D12_GLOBAL_BARRIER {
    let mut b = after(stages);
    if made_as == 2 {
        b.SyncBefore = D3D12_BARRIER_SYNC(
            b.SyncBefore.0
                & !(D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0),
        );
        if b.SyncBefore.0 == 0 {
            b.SyncBefore = D3D12_BARRIER_SYNC_COMPUTE_SHADING;
        }
        // No resolves there, and "all shading" is compute shading.
        b.SyncBefore = D3D12_BARRIER_SYNC(b.SyncBefore.0 & !D3D12_BARRIER_SYNC_RESOLVE.0);
        if b.SyncAfter.0 & D3D12_BARRIER_SYNC_ALL_SHADING.0 != 0 {
            b.SyncAfter = D3D12_BARRIER_SYNC(
                b.SyncAfter.0 & !D3D12_BARRIER_SYNC_ALL_SHADING.0
                    | D3D12_BARRIER_SYNC_COMPUTE_SHADING.0,
            );
        }
        b.AccessBefore =
            D3D12_BARRIER_ACCESS(b.AccessBefore.0 & !D3D12_BARRIER_ACCESS_RESOLVE_DEST.0);
        b.AccessAfter = D3D12_BARRIER_ACCESS(
            b.AccessAfter.0
                & !(D3D12_BARRIER_ACCESS_VERTEX_BUFFER.0 | D3D12_BARRIER_ACCESS_INDEX_BUFFER.0),
        );
    }
    b
}

#[cfg(windows)]
pub(crate) fn after(stages: u8) -> D3D12_GLOBAL_BARRIER {
    let mut before = 0;
    let mut access_before = D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    let mut sync_after = D3D12_BARRIER_SYNC_ALL_SHADING.0;
    let mut access_after = D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    if stages & COMPUTE != 0 {
        before |= D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
    }
    if stages & DRAWS != 0 {
        before |= D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0;
    }
    if stages & CLEARS != 0 {
        before |= D3D12_BARRIER_SYNC_CLEAR_UNORDERED_ACCESS_VIEW.0;
        sync_after |= D3D12_BARRIER_SYNC_CLEAR_UNORDERED_ACCESS_VIEW.0;
    }
    if stages & (COPIES | EVERY) != 0 {
        // What a copy or resolve wrote is read by any later step, and a
        // later copy may overwrite what shaders read.
        before |= D3D12_BARRIER_SYNC_COPY.0 | D3D12_BARRIER_SYNC_RESOLVE.0;
        access_before |= D3D12_BARRIER_ACCESS_COPY_DEST.0 | D3D12_BARRIER_ACCESS_RESOLVE_DEST.0;
        sync_after = D3D12_BARRIER_SYNC_ALL.0;
        access_after |= D3D12_BARRIER_ACCESS_COPY_SOURCE.0
            | D3D12_BARRIER_ACCESS_COPY_DEST.0
            | D3D12_BARRIER_ACCESS_SHADER_RESOURCE.0
            | D3D12_BARRIER_ACCESS_CONSTANT_BUFFER.0
            | D3D12_BARRIER_ACCESS_INDIRECT_ARGUMENT.0
            | D3D12_BARRIER_ACCESS_VERTEX_BUFFER.0
            | D3D12_BARRIER_ACCESS_INDEX_BUFFER.0;
    }
    if stages & EVERY != 0 {
        before = D3D12_BARRIER_SYNC_ALL.0;
    }
    D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC(before),
        SyncAfter: D3D12_BARRIER_SYNC(sync_after),
        AccessBefore: D3D12_BARRIER_ACCESS(access_before),
        AccessAfter: D3D12_BARRIER_ACCESS(access_after),
    }
}

#[cfg(windows)]
pub(crate) const CLAMPED: D3D12_GLOBAL_BARRIER = D3D12_GLOBAL_BARRIER {
    SyncBefore: D3D12_BARRIER_SYNC_COMPUTE_SHADING,
    SyncAfter: D3D12_BARRIER_SYNC_EXECUTE_INDIRECT,
    AccessBefore: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
    AccessAfter: D3D12_BARRIER_ACCESS_INDIRECT_ARGUMENT,
};

/// [`CLAMPED`] after a clamp pass that renewed the list's budget: later
/// passes, which charge it, wait for the renewal too.
#[cfg(windows)]
pub(crate) const CLAMPED_RENEWED: D3D12_GLOBAL_BARRIER = D3D12_GLOBAL_BARRIER {
    SyncBefore: D3D12_BARRIER_SYNC_COMPUTE_SHADING,
    SyncAfter: D3D12_BARRIER_SYNC(
        D3D12_BARRIER_SYNC_EXECUTE_INDIRECT.0 | D3D12_BARRIER_SYNC_COMPUTE_SHADING.0,
    ),
    AccessBefore: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
    AccessAfter: D3D12_BARRIER_ACCESS(
        D3D12_BARRIER_ACCESS_INDIRECT_ARGUMENT.0 | D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0,
    ),
};

#[cfg(windows)]
pub(crate) unsafe fn record(list: &ID3D12GraphicsCommandList7, barrier: &D3D12_GLOBAL_BARRIER) {
    #[cfg(feature = "diagnostics")]
    let _sample = crate::host::rtstamps::sample(|| list, "port: named barrier");
    unsafe {
        list.Barrier(&[D3D12_BARRIER_GROUP {
            Type: D3D12_BARRIER_TYPE_GLOBAL,
            NumBarriers: 1,
            Anonymous: D3D12_BARRIER_GROUP_0 {
                pGlobalBarriers: barrier,
            },
        }]);
    }
}

#[cfg(all(windows, feature = "diagnostics"))]
#[derive(Clone, Copy)]
pub(crate) enum Count {
    Groups,
    GroupsNothing,
    GroupsCompute,
    GroupsDraws,
    GroupsUnnamed,
    Syncs,
    ClampsAfterWait,
    ClampsAsRecorded,
}

#[cfg(all(windows, feature = "diagnostics"))]
static COUNTS: [std::sync::atomic::AtomicU64; 8] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 8];

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn count(what: Count) {
    COUNTS[what as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn count_groups(asked: Asked, precise: bool) {
    count(Count::Groups);
    count(match (precise && asked.named(), asked.stages()) {
        (false, _) => Count::GroupsUnnamed,
        (true, 0) => Count::GroupsNothing,
        (true, COMPUTE) => Count::GroupsCompute,
        (true, _) => Count::GroupsDraws,
    });
}

#[cfg(all(windows, feature = "diagnostics"))]
#[cfg(all(windows, feature = "diagnostics"))]
static SEEN: std::sync::Mutex<Option<std::collections::HashMap<(u32, Scope), u64>>> =
    std::sync::Mutex::new(None);

#[cfg(all(windows, feature = "diagnostics"))]
fn seen(kind: u32, scope: Scope) {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_default();
    if seen.len() < 256 || seen.contains_key(&(kind, scope)) {
        *seen.entry((kind, scope)).or_default() += 1;
    }
}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn line(frames: f64) {
    let c = COUNTS
        .each_ref()
        .map(|c| c.swap(0, std::sync::atomic::Ordering::Relaxed) as f64 / frames);
    if c.iter().all(|&v| v == 0.0) {
        return;
    }
    tracing::info!(
        "waits per frame (precise {}): {:.0} barrier group calls of the title ({:.0} wait for nothing, {:.0} for compute, {:.0} for draws too, {:.0} for every shader), {:.0} pipeline syncs; clamp passes: {:.0} after a wait of their own, {:.0} as recorded",
        precise(),
        c[0],
        c[1],
        c[2],
        c[3],
        c[4],
        c[5],
        c[6],
        c[7]
    );
    let mut seen: Vec<_> = SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .unwrap_or_default()
        .into_iter()
        .collect();
    seen.sort_by_key(|&(shape, count)| {
        (
            std::cmp::Reverse(count),
            shape.0,
            shape.1.sync_before,
            shape.1.access_before,
        )
    });
    let top: Vec<String> = seen
        .iter()
        .take(24)
        .map(|((kind, s), count)| {
            format!(
                "{:.1}x {}{:#x}/{:#x}>{:#x}/{:#x}={}",
                *count as f64 / frames,
                ["global ", "texture ", "buffer "]
                    .get(*kind as usize)
                    .copied()
                    .unwrap_or("? "),
                s.sync_before,
                s.access_before,
                s.sync_after,
                s.access_after,
                waited(*kind, *s)
            )
        })
        .collect();
    tracing::info!(
        "the title's barriers per frame, sync/access before>after=stages waited for: {}",
        top.join("; ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one group of buffer barriers with these scopes asks for.
    fn asked(scopes: &[[u32; 4]]) -> Asked {
        let mut bytes = vec![0u8; scopes.len() * 40];
        for (i, scope) in scopes.iter().enumerate() {
            for (w, word) in scope.iter().enumerate() {
                bytes[i * 40 + w * 4..][..4].copy_from_slice(&word.to_le_bytes());
            }
        }
        let group = Group {
            kind: BUFFER,
            count: scopes.len() as u32,
            barriers: bytes.as_ptr(),
        };
        // SAFETY: one group whose barriers are `bytes`, 40 bytes each.
        unsafe { Asked::of(1, (&raw const group).cast()) }
    }

    /// A buffer handed from shader writes to the indirect-argument access
    /// names arguments final, and still does after the threaded recorder
    /// carried it as a word; a plain write-after-write barrier does not.
    #[test]
    fn a_group_that_names_arguments_final_says_so_through_a_word() {
        // ALL_SHADING/UNORDERED_ACCESS > EXECUTE_INDIRECT/INDIRECT_ARGUMENT.
        let finals = asked(&[[0x1000, 0x800, 0x10, 0x200]]);
        assert!(finals.finals() && finals.named());
        assert_eq!(finals.stages(), SHADERS);
        let carried = Asked::from_word(finals.word());
        assert_eq!(carried, finals);
        assert!(carried.finals());
        // ALL_SHADING/UNORDERED_ACCESS > ALL_SHADING/UNORDERED_ACCESS.
        let plain = asked(&[[0x1000, 0x1000, 0x10, 0x10]]);
        assert!(!plain.finals() && !Asked::from_word(plain.word()).finals());
        assert_eq!(plain.stages(), SHADERS);
        // One final barrier among others makes the group final.
        assert!(asked(&[[0x1000, 0x1000, 0x10, 0x10], [0x80, 0x800, 0x10, 0x200]]).finals());
        // A group that cannot be read ends batches as before.
        assert!(Asked::ALL.finals() && Asked::from_word(Asked::ALL.word()).finals());
    }
}
