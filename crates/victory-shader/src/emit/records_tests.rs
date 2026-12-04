//! The view slot of a record (`lower`'s `record_slot`): with the slot hint
//! in the record's second half (`VICTORY_SLOT_HINT`), in title memory and in
//! the host's copy of the heap, and with the two probes alone.
//!
//! The test sets the translator's records for the process, so it runs
//! alone: `cargo test -p victory-shader records_slot -- --ignored
//! --test-threads=1`. `VICTORY_RECORDS_DUMP=<dir>` writes each DXIL
//! container there, for `llvm-dis` and `opt -passes=verify` on the bitcode
//! (`tools/dxil-bitcode.py` takes it out of the container).

use super::lower;
use crate::native::{
    ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};
use crate::{io, ir, resource, structure};

/// The table of views at s0: its third entry (a raw UAV) in s[20:23].
const TABLE: &[u32] = &[
    0xBE82_0300, // s_mov_b32 s2, s0
    0xBE83_0380, // s_mov_b32 s3, 0
    0xF408_0501, // s_load_dwordx4 s[20:23], s[2:3], 64
    0xFA00_0040,
];

/// s_load_dwordx8 s[8:15], s[6:7], s12: entry 1 of the view heap at s1.
const FROM_HEAP: &[u32] = &[
    0xBE86_0301, // s_mov_b32 s6, s1
    0xBE87_0380, // s_mov_b32 s7, 0
    0xBE8C_03A0, // s_mov_b32 s12, 32
    0xF40C_0203,
    0x1800_0000,
];

/// The texture's width and height in s4 and s5, from s[8:15].
const SIZES: &[u32] = &[
    0x9004_9E09, // s_lshr_b32 s4, s9, 30
    0x8F05_820A, // s_lshl_b32 s5, s10, 2
    0x8804_0504, // s_or_b32 s4, s4, s5
    0x8704_FF04, // s_and_b32 s4, s4, 0xffff
    0x0000_FFFF,
    0x9385_FF0A, // s_bfe_u32 s5, s10, 0x10000e
    0x0010_000E,
    0x8104_8104, // s_add_i32 s4, s4, 1
    0x8105_8105, // s_add_i32 s5, s5, 1
];

/// Stores s4 and s5 at bytes 0 and 4 of the UAV.
const STORE: &[u32] = &[
    0x7E08_0204, // v_mov_b32 v4, s4
    0x7E0A_0205, // v_mov_b32 v5, s5
    0xE070_0000, // buffer_store_dword v4, off, s[20:23], 0
    0x8005_0400,
    0xE070_0004, // buffer_store_dword v5, off, s[20:23], 0 offset:4
    0x8005_0500,
    0xBF81_0000, // s_endpgm
];

/// The DXIL container of a wave32 compute program of one thread with the
/// table of views at s0 and the view heap at s1 (a texture at the table's
/// first entry, a raw UAV at its third).
fn build(words: &[u32]) -> Vec<u8> {
    let param = |root, user_data| RootParam {
        root,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot: 0,
    };
    let range = |kind, table_offset_dwords, dwords| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords,
        lower_bound: 0,
        stride: 0,
        dwords,
        user_data: 0,
        slot: 0,
    };
    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 32,
        layout: vec![param(RootType::Table, 0), param(RootType::ResourceHeap, 1)],
        used: vec![
            range(ResourceType::Srv, 0, 8),
            range(ResourceType::Uav, 16, 4),
        ],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 2 << 1,
            threads: [1, 1, 1],
        }),
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    };
    let p = ir::build(&native.code, native.wave64, native.vgprs).expect("decodes");
    let st = structure::structure(&p).expect("structures");
    let res = resource::track(&p, &native.layout, native.stage, Some(&st)).expect("tracks");
    let io = io::raise(&p, &native).expect("raises");
    lower::lower(&lower::Parts {
        native: &native,
        p: &p,
        st: &st,
        io: &io,
        res: &res,
        inputs: Vec::new(),
        outputs: Vec::new(),
        prims: Vec::new(),
        mesh_stride: 0,
    })
    .expect("lowers")
    .dxil
}

/// A texture picked from the view heap and read through its record: each
/// way translates (and validates, where `dxil.dll` is), and only the ways
/// with the hint read the record's second half, so their code is longer.
#[test]
#[ignore = "sets the translator's records for the process: run alone"]
fn records_slot_with_and_without_its_hint() {
    let words = [TABLE, FROM_HEAP, SIZES, STORE].concat();
    super::shader::set_records(4096);
    let mut sizes = Vec::new();
    for (name, hint, copy) in [
        ("hint", true, false),
        ("hint-copy", true, true),
        ("probes", false, false),
        ("probes-copy", false, true),
    ] {
        super::shader::set_records_copy(copy);
        let words = words.clone();
        // (The switch is read once per thread.)
        let dxil = std::thread::spawn(move || {
            // SAFETY: the test runs alone (see above).
            unsafe { std::env::set_var("VICTORY_SLOT_HINT", if hint { "1" } else { "0" }) };
            build(&words)
        })
        .join()
        .unwrap_or_else(|_| panic!("{name}: the translation failed"));
        if let Some(dir) = std::env::var_os("VICTORY_RECORDS_DUMP") {
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.dxbc")), &dxil)
                .unwrap();
        }
        #[cfg(windows)]
        if let Ok(mut v) =
            super::validator::Validator::load(super::validator::Validator::default_path().as_deref())
        {
            v.validate(&mut dxil.clone())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        sizes.push((name, dxil.len()));
    }
    super::shader::set_records_copy(false);
    super::shader::set_records(0);
    // SAFETY: as above.
    unsafe { std::env::remove_var("VICTORY_SLOT_HINT") };
    assert!(sizes[0].1 > sizes[2].1 && sizes[1].1 > sizes[3].1, "{sizes:?}");
}
