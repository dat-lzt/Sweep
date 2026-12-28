use std::collections::{HashMap, HashSet};

use crate::domain::optimize::{
    build_default_optimize_tasks, evaluate_optimize_task, OptimizeRunResult, OptimizeTask,
    OptimizeTaskResult, OptimizeTaskStatus,
};
use crate::infra::platform::PlatformAdapter;
use crate::infra::scanner::now_epoch_ms;

#[derive(Debug, Default)]
pub struct OptimizeService;

impl OptimizeService {
    pub fn new() -> Self {
        Self
    }

    pub fn list_tasks(&self, adapter: &dyn PlatformAdapter) -> Vec<OptimizeTask> {
        let preflight = adapter.optimize_preflight();
        build_default_optimize_tasks(adapter.os_kind(), &preflight)
    }

    pub fn run_tasks(
        &self,
        adapter: &dyn PlatformAdapter,
        task_ids: &[String],
    ) -> OptimizeRunResult {
        let preflight = adapter.optimize_preflight();
        let authoritative: HashMap<String, OptimizeTask> =
            build_default_optimize_tasks(adapter.os_kind(), &preflight)
                .into_iter()
                .map(|t| (t.id.clone(), t))
                .collect();

        let mut seen = HashSet::new();
        let mut results = Vec::new();
        let mut executed_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;

        for id in task_ids {
            if !seen.insert(id.as_str()) {
                continue;
            }
            let result = match authoritative.get(id) {
                None => OptimizeTaskResult {
                    id: id.clone(),
                    status: OptimizeTaskStatus::Skipped,
                    reason_key: Some("cap.notSupported".to_string()),
                    detail: None,
                },
                Some(task) if task.requires_privilege => OptimizeTaskResult {
                    id: id.clone(),
                    status: OptimizeTaskStatus::RequiresPrivilege,
                    reason_key: Some("optimize.skipPrivilege".to_string()),
                    detail: None,
                },
                Some(task) => {
                    if let Some(reason) =
                        evaluate_optimize_task(&task.id, task.requires_privilege, &preflight)
                    {
                        OptimizeTaskResult {
                            id: id.clone(),
                            status: OptimizeTaskStatus::Skipped,
                            reason_key: Some(reason.to_string()),
                            detail: None,
                        }
                    } else {
                        adapter.run_optimize_task(&task.id)
                    }
                }
            };

            match result.status {
                OptimizeTaskStatus::Executed => executed_count += 1,
                OptimizeTaskStatus::Skipped | OptimizeTaskStatus::RequiresPrivilege => {
                    skipped_count += 1;
                }
                OptimizeTaskStatus::Failed => failed_count += 1,
                OptimizeTaskStatus::Ready => {}
            }
            results.push(result);
        }

        OptimizeRunResult {
            timestamp_ms: now_epoch_ms(),
            executed_count,
            skipped_count,
            failed_count,
            results,
        }
    }
}
