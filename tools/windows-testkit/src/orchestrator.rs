//! Benchmark plans and live events shared by the desktop and scenario runner.

use crate::report::Step;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Preset {
    Express,
    Standard,
    Deep,
}

impl Preset {
    pub(crate) const ALL: [Self; 3] = [Self::Express, Self::Standard, Self::Deep];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Express => "express",
            Self::Standard => "standard",
            Self::Deep => "deep",
        }
    }

    pub(crate) fn idle_seconds(self) -> u64 {
        match self {
            Self::Express => 35,
            Self::Standard | Self::Deep => 90,
        }
    }

    pub(crate) fn fixture_seconds(self) -> u64 {
        match self {
            Self::Express => 25,
            Self::Standard => 210,
            Self::Deep => 1220,
        }
    }

    pub(crate) fn datasets(self) -> &'static str {
        match self {
            Self::Express => "1000",
            Self::Standard => "1000,10000",
            Self::Deep => "1000,10000,50000",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Stage {
    Hardware,
    Package,
    FirstLaunch,
    WindowLifecycle,
    Subsystems,
    Media,
    Export,
}

impl Stage {
    pub(crate) const ALL: [Self; 7] = [
        Self::Hardware,
        Self::Package,
        Self::FirstLaunch,
        Self::WindowLifecycle,
        Self::Subsystems,
        Self::Media,
        Self::Export,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Hardware => "Phần cứng",
            Self::Package => "Gói và runtime",
            Self::FirstLaunch => "Mở lần đầu",
            Self::WindowLifecycle => "Cửa sổ và khay",
            Self::Subsystems => "Subsystem với dữ liệu giả",
            Self::Media => "Media tổng hợp",
            Self::Export => "Xuất báo cáo",
        }
    }

    pub(crate) fn estimate(self, preset: Preset) -> u64 {
        match self {
            Self::Hardware => 8,
            Self::Package | Self::Export => 5,
            Self::FirstLaunch => 24,
            Self::WindowLifecycle => 62 + preset.idle_seconds(),
            Self::Subsystems => preset.fixture_seconds() + 8,
            Self::Media => 10,
        }
    }
}

pub(crate) enum Event {
    Started(Stage),
    Detail(String),
    Sample {
        cpu: Option<f64>,
        private: Option<u64>,
    },
    Completed(Stage, Vec<Step>),
    Finished(Result<(PathBuf, bool), ()>),
}
