//! The end-to-end tests of the engine, all in one program: real engines, sessions and files on the loopback.
//!
//! One program and not one for each file: most of these tests wait for something most of the time, and the tests of
//! one program wait side by side, where programs run one after the other; and it is linked once. A test that looks at
//! what belongs to the whole process (its sockets, its environment, its allocator) has a program of its own beside this
//! folder: `net_audit`, `net_audit_v6`, `env_proxy`, `silent_bus`, `big_list`.

#[path = "../common/mod.rs"]
mod common;

mod a_minute;
mod apart;
mod borders;
mod call_back;
mod controls;
mod delete_files;
mod direct;
mod disk_files;
mod disk_jobs;
mod features;
mod i2p;
mod left_out;
mod links;
mod moved;
mod netx;
mod no_files;
mod parts;
mod parts_beside;
mod pieces;
mod placing;
mod play;
mod ports;
mod protocol;
mod review_fixes;
mod seed;
mod session_ctl;
mod share_limits;
mod stands;
mod update_torrent;
mod v2;
mod video;
mod vpn;
