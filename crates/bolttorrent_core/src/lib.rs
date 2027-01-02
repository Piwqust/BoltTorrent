//! The torrent engine of bolttorrent.
//!
//! * `engine` runs Air through the configured adapter and Intake through its own adapter or system routing.
//! * `preflight` checks a .torrent against a folder without hashing.
//! * `store` remembers what is being seeded.

/// A file to the disk, on a share of another computer too.
pub use librqbit::sync;

pub mod adapter;
pub mod adding;
pub mod behaviour;
pub mod category;
pub mod child;
pub mod config;
pub mod copied;
pub mod direct;
pub mod disk;
mod disk_jobs;
pub mod engine;
mod file_found;
#[cfg(target_os = "linux")]
pub mod flatpak;
pub mod i2p;
pub mod identity;
pub mod known_vpn;
pub mod memory;
pub mod miles;
mod more_peers;
mod moved;
#[cfg(target_os = "linux")]
mod mounts;
pub mod names;
pub mod netx;
pub mod peer_facts;
pub mod preflight;
pub mod qb_import;
mod qb_names;
pub mod rotation;
pub mod share;
pub mod slow;
pub mod speed_rules;
pub mod status;
pub mod store;
pub mod task;
mod telemetry;
pub use telemetry::SHARED_SECS;
pub mod tracker_server;
pub mod trend;
mod unwanted;
pub mod video;
pub mod web_seeds;

pub use adapter::{AdapterInfo, AdapterProbe, AdapterRow, SystemProbe};
pub use adding::{
    AddOptions, AddingSettings, Carried, ContentLayout, FolderNameProblem, RemoveMode,
    StopCondition, TmmChange, TorrentFileAfter, WatchFolder, folder_name_problem,
};
pub use config::{Config, DnsServer, EXAMPLE_DIR};
pub use copied::{CopiedTrouble, SignIn, SignedLink, copied_request};
/// BEP 52: the format of a torrent being created (v1, v2, hybrid).
pub use librqbit::TorrentFormat;
pub use engine::{
    KEPT_FOR,
    AddRequest, Batch, CompleteFile, CompleteReport, CreateRequest, Created, DeletedFiles, Engine,
    EngineOptions, ExtraFiles, ExtraLine, ExtrasDone, ExtrasWay, FileDeletion, FileStream, InUse, JournalFilter, JournalLine, LEAST_LIMIT_KIB,
    LogEvent, MOST_EXTRA_LINES, MOST_LIMIT_KIB, Preview, PreviewFile, RestartHold, Likeness, Offered, Source, TorrentMeta,
    UpdateFile, UpdatePlan, likeness, validate_proxy,
};
/// Issue #37: what the journal tells, and what a DHT search by hand did.
pub use librqbit::{
    DhtSearch, JournalEvent, JournalLevel, JournalTopic, JournalWire, PeerEnd,
    dht::SearchNow as DhtSearchResult,
};
/// A magnet link as it was meant, when its `?` came encoded.
pub use librqbit::mended_magnet;
pub use disk_jobs::{DiskJob, JobCounts, JobKind, JobState, JobUnit, WaitsFor};
pub use direct::{DirectLook, DirectRetry, DirectRow, Fits, NewLink};
pub use i2p::{I2pSettings, I2pState, I2pView};
pub use known_vpn::{KnownVpn, VpnQuestion};
pub use miles::copy_milestones;
pub use moved::Moved;
pub use librqbit::{EnvProxy, HttpRoute, ReadCacheStats, ReadMode, read_cache::TTL as READ_CACHE_TTL};
pub use netx::{BanRule, HttpUser, NetExtras, NetExtrasStatus, NetExtrasView, http_route};
pub use preflight::{Analysis, analyze};
pub use category::{AutoAssign, CategoryRules, DownloadPath};
pub use share::{
    CategoryShare, Given, Hits, LimitChoice, Origin, Origins, OwnLimits, Resolved, SeedLimits, ShareAction,
    ShareSettings, ShareTry, TorrentTry,
};
pub use engine::Looking as LookingForVideo;
pub use video::{VideoLink, VideoLook, VideoPick, VideoTools};
pub use speed_rules::{AltSpeed, PeerRules};
pub use file_found::{
    CutFiles, FileFound, FileVerdict, FilesCheckEnd, FilesCheckRow, FilesChecked,
};
pub use status::{
    AirReach, Asked, CheckPhase, CheckRow, CheckingFile, ConnStat, DhtPart, DhtStats, Event, EventKind,
    FileCheck,
    FileRow, FolderLook, FoundFiles, History, IntakeLink, IntakeReach, Link, PartsGone, PeerDetail,
    PeerRow,
    RemovedTracker, RestRow, Sample, SeedState, SessionStats, Snapshot, Startup, StartupStep, TorrentInfo,
    TorrentRecord, TorrentRow, TrackerListRow, TrackerReplace, TrackerReplaceFailure, TrackerRow, TrackerState,
    TrackerSummary, WindowShare, host_of, tracker_summary,
};
pub use store::{
    AirHour, Category, DailyArchive, DayHours, DayPeak, DayTotals, EncryptionMode, EngineSettings,
    FilePriority, Kind, PartsIn, PauseReason, SpeedMode, TrackerEntry, UpDown,
};
pub use trend::{
    BestGiven, ChartSpan, GivenDays, LastUploads, MonthGiven, Received, UploadDays,
};
