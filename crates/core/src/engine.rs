//! Public engine facade. The Tauri shell and the CLI both call this type; no
//! caller is allowed to hand the engine a path to delete.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::clean;
use crate::error::AppResult;
use crate::model::{CleanProgress, CleanReport, ScanProgress, ScanReport, VolumeInfo};
use crate::platform::{default_platform, Platform};
use crate::rules::RuleSet;
use crate::scan;

pub struct Engine {
    rules: RuleSet,
    platform: Arc<dyn Platform>,
}

impl Engine {
    pub fn new(rules: RuleSet) -> Self {
        Self {
            rules,
            platform: default_platform(),
        }
    }

    /// Injection point for tests and for hosts that provide their own
    /// primitives. Public signatures above stay unchanged.
    pub fn with_platform(rules: RuleSet, platform: Arc<dyn Platform>) -> Self {
        Self { rules, platform }
    }

    pub fn load_builtin() -> AppResult<Self> {
        Ok(Self::new(RuleSet::load_builtin()?))
    }

    pub fn rules(&self) -> &RuleSet {
        &self.rules
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    /// Scan every rule and return a report whose `rules` vector follows
    /// catalogue order.
    pub fn scan(
        &self,
        run_id: &str,
        progress: &(dyn Fn(ScanProgress) + Send + Sync),
        cancel: &AtomicBool,
    ) -> AppResult<ScanReport> {
        scan::scan_all(
            &self.rules,
            self.platform.as_ref(),
            run_id,
            progress,
            cancel,
        )
    }

    /// Clean the given rule ids from the last scan. Paths are re-resolved from
    /// the catalogue; `report` is only used to validate the selection and to
    /// report selected sizes.
    pub fn clean(
        &self,
        run_id: &str,
        report: &ScanReport,
        rule_ids: &[String],
        progress: &(dyn Fn(CleanProgress) + Send + Sync),
        cancel: &AtomicBool,
    ) -> AppResult<CleanReport> {
        clean::clean_rules(
            &self.rules,
            self.platform.as_ref(),
            report,
            rule_ids,
            run_id,
            progress,
            cancel,
        )
    }

    pub fn volumes(&self) -> Vec<VolumeInfo> {
        self.platform.volumes()
    }

    pub fn elevated(&self) -> bool {
        self.platform.is_elevated()
    }
}
