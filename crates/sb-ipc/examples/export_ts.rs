//! Regenerate ui/src/ipc.generated.ts:
//!
//!   cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
//!
//! Prints the deterministic generated file to stdout; no file I/O here, which
//! keeps `std::fs` out of `sb-ipc` (architecture rule R5).

fn main() {
    print!("{}", sb_ipc::ts::typescript());
}
