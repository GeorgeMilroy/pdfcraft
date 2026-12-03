//! The tests of the free-pdf-sdk patches (`free-pdf-sdk:` commits): the hooks an embedding host
//! sets, each in its own module. A hook whose state is process-wide (the brand) has its own test
//! binary instead (`tests/brand.rs`).

mod profile;
mod profile_gates_a;
mod profile_gates_b;
mod profile_gates_c;
mod profile_gates_d1;
mod profile_gates_d2;
mod profile_gates_e;
mod profile_gates_f;
mod profile_gates_g;
mod profile_gates_h;
mod profile_gates_i;
mod profile_gates_j;
