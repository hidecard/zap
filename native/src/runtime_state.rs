use std::fmt;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use crate::async_runtime::{AsyncRuntime, Cancellable, CancellationToken};
use crate::{Function, Value};
use std::sync::atomic::AtomicU64;

pub(crate) type ModuleCacheEntry = (HashMap<String, Value>, HashMap<String, Rc<Function>>);

pub(crate) const DEFAULT_MEMORY_BUDGET_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_CONFIGURED_MEMORY_BUDGET_BYTES: u64 = 256 * 1024 * 1024;
pub(crate) const DEFAULT_MEMORY_BUDGET_TASKS: u64 = 1_024;
pub(crate) const DEFAULT_MEMORY_BUDGET_OUTPUT_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) const MAX_CONFIGURED_OUTPUT_BUDGET_BYTES: u64 = 64 * 1024 * 1024;
/// Default execution-depth limit: nested block/function execution frames.
/// Unchanged normal profile; see `configured_execution_depth_limit`.
pub(crate) const DEFAULT_EXECUTION_DEPTH_LIMIT: usize = 256;
/// Cap for the opt-in `ZEPA_EXECUTION_DEPTH_LIMIT` verification profile.
/// Depth is native-stack-backed (each unit is a Rust evaluator frame
/// chain), so the cap stays bounded: 4096 is 16x the default and ~4x
/// the deepest seed-gate recursion (bytecode validation recurses once
/// per instruction; the largest gate fixture is ~1004 instructions).
/// It is not a general recursion allowance for applications.
pub(crate) const MAX_CONFIGURED_EXECUTION_DEPTH_LIMIT: usize = 4096;
pub(crate) const LOGICAL_OBJECT_BASE_BYTES: u64 = 64;
pub(crate) const LOGICAL_OBJECT_FIELD_BYTES: u64 = 32;
/// Logical charge for one additional list slot. `append` grows a list by
/// exactly one slot: the existing elements and the appended element were
/// already charged when they were materialized, so charging the full
/// logical size of the resulting list on every append makes building a
/// list by repeated append quadratic in the budget (and in practice
/// unusable past a few hundred elements). Charging the slot delta keeps
/// append-built lists linear while the budget still trips on genuine
/// allocation blowup, because every element and slot is charged once.
pub(crate) const LOGICAL_LIST_SLOT_BYTES: u64 = 8;

/// Resolve a configured budget profile: an explicit value at or above the
/// default is honoured up to the configured cap; anything else (unset,
/// unparsable, or below the default) keeps the default profile. This is
/// the same rule `ZEPA_MEMORY_BUDGET_BYTES` already used; it now also
/// covers `ZEPA_OUTPUT_BUDGET_BYTES` so bounded verification profiles
/// (e.g. the seed-lowering gate, whose expected stdout exceeds the
/// default 8 MiB output budget) can raise output without weakening the
/// normal application profile.
fn configured_budget_bytes(value: Option<String>, default: u64, max: u64) -> u64 {
    value
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value >= default)
        .map(|value| value.min(max))
        .unwrap_or(default)
}

/// Resolve the execution-depth limit with the same bounded-profile rule
/// as the budgets: `ZEPA_EXECUTION_DEPTH_LIMIT` at or above the default
/// is honoured up to the configured cap; anything else (unset,
/// unparsable, or below the default) keeps the default 256. Bounded
/// verification profiles (e.g. the seed-lowering gate, whose Zepa-owned
/// compiler/validator recursion exceeds 256 on deeply nested fixtures)
/// can raise depth without weakening the normal application profile.
fn configured_execution_depth_limit(value: Option<String>) -> usize {
    configured_budget_bytes(
        value,
        DEFAULT_EXECUTION_DEPTH_LIMIT as u64,
        MAX_CONFIGURED_EXECUTION_DEPTH_LIMIT as u64,
    ) as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemoryBudgetCheckpoint {
    used_bytes: u64,
    used_output_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemoryBudget {
    max_bytes: u64,
    used_bytes: u64,
    max_tasks: u64,
    admitted_tasks: u64,
    max_output_bytes: u64,
    used_output_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MemoryBudgetStats {
    pub(crate) max_bytes: u64,
    pub(crate) used_bytes: u64,
    pub(crate) max_tasks: u64,
    pub(crate) admitted_tasks: u64,
    pub(crate) max_output_bytes: u64,
    pub(crate) used_output_bytes: u64,
}

#[allow(dead_code)]
impl MemoryBudget {
    pub(crate) fn new() -> Self {
        let max_bytes = configured_budget_bytes(
            crate::env_compat::env_var("ZEPA_MEMORY_BUDGET_BYTES").ok(),
            DEFAULT_MEMORY_BUDGET_BYTES,
            MAX_CONFIGURED_MEMORY_BUDGET_BYTES,
        );
        let max_output_bytes = configured_budget_bytes(
            crate::env_compat::env_var("ZEPA_OUTPUT_BUDGET_BYTES").ok(),
            DEFAULT_MEMORY_BUDGET_OUTPUT_BYTES,
            MAX_CONFIGURED_OUTPUT_BUDGET_BYTES,
        );
        Self {
            max_bytes,
            max_tasks: DEFAULT_MEMORY_BUDGET_TASKS,
            max_output_bytes,
            used_bytes: 0,
            admitted_tasks: 0,
            used_output_bytes: 0,
        }
    }

    pub(crate) fn reserve_object(
        &mut self,
        class_name_bytes: usize,
        field_count: usize,
    ) -> Result<(), String> {
        let class_name_bytes = u64::try_from(class_name_bytes)
            .map_err(|_| "memory budget exceeded: object class name is too large".to_string())?;
        let field_count = u64::try_from(field_count)
            .map_err(|_| "memory budget exceeded: object field count is too large".to_string())?;
        let field_bytes = field_count
            .checked_mul(LOGICAL_OBJECT_FIELD_BYTES)
            .ok_or_else(|| "memory budget exceeded: object field charge overflow".to_string())?;
        let charge = LOGICAL_OBJECT_BASE_BYTES
            .checked_add(class_name_bytes)
            .and_then(|value| value.checked_add(field_bytes))
            .ok_or_else(|| "memory budget exceeded: object charge overflow".to_string())?;
        self.reserve_bytes(charge)
    }

    pub(crate) fn reserve_bytes(&mut self, bytes: u64) -> Result<(), String> {
        let next = self
            .used_bytes
            .checked_add(bytes)
            .ok_or_else(|| "memory budget exceeded: logical byte counter overflow".to_string())?;
        if next > self.max_bytes {
            return Err(format!(
                "memory budget exceeded: requested {bytes} bytes with {}/{} bytes used",
                self.used_bytes, self.max_bytes
            ));
        }
        self.used_bytes = next;
        Ok(())
    }

    pub(crate) fn release_bytes(&mut self, bytes: u64) {
        self.used_bytes = self.used_bytes.saturating_sub(bytes);
    }

    pub(crate) fn release_output(&mut self, bytes: u64) {
        self.used_output_bytes = self.used_output_bytes.saturating_sub(bytes);
    }

    pub(crate) fn checkpoint(&self) -> MemoryBudgetCheckpoint {
        MemoryBudgetCheckpoint {
            used_bytes: self.used_bytes,
            used_output_bytes: self.used_output_bytes,
        }
    }

    pub(crate) fn rollback_to(&mut self, checkpoint: MemoryBudgetCheckpoint) {
        self.used_bytes = checkpoint.used_bytes;
        self.used_output_bytes = checkpoint.used_output_bytes;
    }

    pub(crate) fn admit_task(&mut self) -> Result<(), String> {
        let next = self.admitted_tasks.saturating_add(1);
        if next > self.max_tasks {
            return Err(format!(
                "task budget exceeded: maximum is {} admitted tasks",
                self.max_tasks
            ));
        }
        self.admitted_tasks = next;
        Ok(())
    }

    pub(crate) fn complete_task(&mut self) {
        self.admitted_tasks = self.admitted_tasks.saturating_sub(1);
    }

    pub(crate) fn reserve_output(&mut self, bytes: u64) -> Result<(), String> {
        let next = self
            .used_output_bytes
            .checked_add(bytes)
            .ok_or_else(|| "output budget exceeded: logical byte counter overflow".to_string())?;
        if next > self.max_output_bytes {
            return Err(format!(
                "output budget exceeded: requested {bytes} bytes with {}/{} bytes used",
                self.used_output_bytes, self.max_output_bytes
            ));
        }
        self.used_output_bytes = next;
        Ok(())
    }

    pub(crate) fn usage(&self) -> (u64, u64, u64) {
        (self.used_bytes, self.admitted_tasks, self.used_output_bytes)
    }

    pub(crate) fn stats(&self) -> MemoryBudgetStats {
        MemoryBudgetStats {
            max_bytes: self.max_bytes,
            used_bytes: self.used_bytes,
            max_tasks: self.max_tasks,
            admitted_tasks: self.admitted_tasks,
            max_output_bytes: self.max_output_bytes,
            used_output_bytes: self.used_output_bytes,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_limits(&mut self, max_bytes: u64, max_tasks: u64, max_output_bytes: u64) {
        self.max_bytes = max_bytes;
        self.max_tasks = max_tasks;
        self.max_output_bytes = max_output_bytes;
    }
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ObjectStore {
    live_objects: usize,
    object_allocations: u64,
    object_deallocations: u64,
    cleanup_attempts: u64,
    cleanup_successes: u64,
    cleanup_failures: u64,
    validation_runs: u64,
}

impl ObjectStore {
    pub(crate) fn record_allocation(&mut self) {
        self.live_objects = self.live_objects.saturating_add(1);
        self.object_allocations = self.object_allocations.saturating_add(1);
    }

    pub(crate) fn record_deallocation(&mut self) {
        self.live_objects = self.live_objects.saturating_sub(1);
        self.object_deallocations = self.object_deallocations.saturating_add(1);
    }

    pub(crate) fn record_cleanup_attempt(&mut self) {
        self.cleanup_attempts = self.cleanup_attempts.saturating_add(1);
    }

    pub(crate) fn record_cleanup_success(&mut self) {
        self.cleanup_successes = self.cleanup_successes.saturating_add(1);
    }

    pub(crate) fn record_cleanup_failure(&mut self) {
        self.cleanup_failures = self.cleanup_failures.saturating_add(1);
    }

    pub(crate) fn record_validation(&mut self) {
        self.validation_runs = self.validation_runs.saturating_add(1);
    }

    pub(crate) fn stats(&self) -> (usize, u64, u64) {
        (
            self.live_objects,
            self.object_allocations,
            self.object_deallocations,
        )
    }

    pub(crate) fn lifecycle_stats(&self) -> (u64, u64, u64, u64) {
        (
            self.cleanup_attempts,
            self.cleanup_successes,
            self.cleanup_failures,
            self.validation_runs,
        )
    }
}

pub(crate) type LanguageTaskId = u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LanguageTaskError {
    UnknownTask,
    AlreadyJoined,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LanguageTaskState {
    Pending,
    Ready,
    Cancelled,
    TimedOut,
    Joined,
}

struct LanguageTaskRecord {
    output: Rc<RefCell<Option<Result<Value, LanguageTaskError>>>>,
    token: CancellationToken,
    state: LanguageTaskState,
}

#[derive(Default)]
struct LanguageScheduler {
    runtime: AsyncRuntime,
    tasks: HashMap<LanguageTaskId, LanguageTaskRecord>,
    next_id: LanguageTaskId,
}

impl fmt::Debug for LanguageScheduler {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LanguageScheduler")
            .field("pending_tasks", &self.runtime.pending_tasks())
            .field("tracked_tasks", &self.tasks.len())
            .field("next_id", &self.next_id)
            .finish()
    }
}

impl LanguageScheduler {
    fn schedule(&mut self, value: Value) -> Result<LanguageTaskId, String> {
        let id = self.next_id.saturating_add(1);
        self.next_id = id;
        let output = Rc::new(RefCell::new(None));
        let task_output = output.clone();
        let token = CancellationToken::new();
        let task_token = token.clone();
        self.runtime
            .spawn_limited(async move {
                let result = Cancellable::new(async move { value }, task_token)
                    .await
                    .map_err(|_| LanguageTaskError::Cancelled);
                *task_output.borrow_mut() = Some(result);
            })
            .map_err(|_| "language task scheduler rejected the task".to_string())?;
        self.tasks.insert(
            id,
            LanguageTaskRecord {
                output,
                token,
                state: LanguageTaskState::Pending,
            },
        );
        Ok(id)
    }

    fn run_until_idle(&mut self) {
        self.runtime.run_until_idle();
        self.refresh_states();
    }

    fn refresh_states(&mut self) {
        for record in self.tasks.values_mut() {
            if record.state == LanguageTaskState::Pending
                && record.output.borrow().as_ref().is_some()
            {
                record.state = match record.output.borrow().as_ref() {
                    Some(Err(LanguageTaskError::Cancelled)) => LanguageTaskState::Cancelled,
                    Some(_) => LanguageTaskState::Ready,
                    None => LanguageTaskState::Pending,
                };
            }
        }
    }

    fn is_ready(&self, id: LanguageTaskId) -> bool {
        self.tasks.get(&id).is_some_and(|record| {
            matches!(
                record.state,
                LanguageTaskState::Ready
                    | LanguageTaskState::Cancelled
                    | LanguageTaskState::TimedOut
            ) || record.output.borrow().as_ref().is_some()
        })
    }

    fn cancel(&mut self, id: LanguageTaskId) -> bool {
        let Some(record) = self.tasks.get_mut(&id) else {
            return false;
        };
        if !matches!(record.state, LanguageTaskState::Pending) || record.token.is_cancelled() {
            return false;
        }
        record.token.cancel();
        true
    }

    fn join(
        &mut self,
        id: LanguageTaskId,
        poll_budget: Option<usize>,
    ) -> (Result<Value, LanguageTaskError>, bool) {
        if !self.tasks.contains_key(&id) {
            return (Err(LanguageTaskError::UnknownTask), false);
        }
        if self
            .tasks
            .get(&id)
            .is_some_and(|record| record.state == LanguageTaskState::Joined)
        {
            return (Err(LanguageTaskError::AlreadyJoined), false);
        }
        match poll_budget {
            Some(budget) => {
                self.runtime.run_with_budget(budget);
                self.refresh_states();
                if !self.is_ready(id) {
                    if let Some(record) = self.tasks.get_mut(&id) {
                        record.state = LanguageTaskState::TimedOut;
                        record.token.cancel();
                    }
                    self.runtime.run_with_budget(1);
                    self.refresh_states();
                }
            }
            None => self.run_until_idle(),
        }
        self.refresh_states();
        let Some(record) = self.tasks.get_mut(&id) else {
            return (Err(LanguageTaskError::UnknownTask), false);
        };
        let result = match record.state {
            LanguageTaskState::TimedOut => Err(LanguageTaskError::TimedOut),
            LanguageTaskState::Cancelled => Err(LanguageTaskError::Cancelled),
            LanguageTaskState::Ready => record
                .output
                .borrow_mut()
                .take()
                .unwrap_or(Err(LanguageTaskError::Cancelled)),
            LanguageTaskState::Pending => Err(LanguageTaskError::Cancelled),
            LanguageTaskState::Joined => Err(LanguageTaskError::AlreadyJoined),
        };
        record.state = LanguageTaskState::Joined;
        (result, true)
    }
}

/// Per-run mutable state that must not leak between independent executions.
///
/// The first runtime-state migration slice owns module caching, import-cycle
/// tracking, and execution-depth accounting instead of process-global state.
#[derive(Debug)]
pub(crate) struct RuntimeState {
    workspace_root: Option<PathBuf>,
    memory_budget: MemoryBudget,
    object_store: Rc<RefCell<ObjectStore>>,
    module_loading: Vec<PathBuf>,
    module_cache: HashMap<PathBuf, ModuleCacheEntry>,
    execution_depth: Rc<Cell<usize>>,
    execution_depth_limit: usize,
    language_scheduler: LanguageScheduler,
    atomic_write_counter: AtomicU64,
    web_request_ids: AtomicU64,
    /// A `raise` unwinding through expression evaluation (function and
    /// method calls return `Result<Value, String>`, so the raised value
    /// cannot travel as `Flow::Raise`). Set where a call converts
    /// `Flow::Raise` to the `raised error: ...` string error, taken by
    /// the nearest enclosing `try`/`except` so the binding receives the
    /// original value, not its rendered text.
    pending_raise: Option<Value>,
    /// Guest SQLite handles (`db_open`/`db_exec`/`db_query`/`db_close`)
    /// owned by this run. Interior mutability because builtin dispatch
    /// receives `&ExecutionContext`; see `stdlib_db`.
    #[cfg_attr(not(feature = "host"), allow(dead_code))]
    guest_dbs: RefCell<crate::stdlib_db::GuestDbStore>,
    /// Optional capture sink for `say` output (browser/WASM embedding).
    /// None = print to stdout, the CLI behaviour.
    output_sink: Option<Rc<RefCell<String>>>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeState {
    pub(crate) fn new() -> Self {
        Self {
            workspace_root: None,
            memory_budget: MemoryBudget::new(),
            object_store: Rc::new(RefCell::new(ObjectStore::default())),
            module_loading: Vec::new(),
            module_cache: HashMap::new(),
            execution_depth: Rc::new(Cell::new(0)),
            execution_depth_limit: configured_execution_depth_limit(
                crate::env_compat::env_var("ZEPA_EXECUTION_DEPTH_LIMIT").ok(),
            ),
            language_scheduler: LanguageScheduler::default(),
            atomic_write_counter: AtomicU64::new(0),
            web_request_ids: AtomicU64::new(1),
            pending_raise: None,
            guest_dbs: RefCell::new(crate::stdlib_db::GuestDbStore::new()),
            output_sink: None,
        }
    }

    pub(crate) fn set_output_sink(&mut self, sink: Rc<RefCell<String>>) {
        self.output_sink = Some(sink);
    }

    /// Emit one `say` line: reserve output budget, then capture or print.
    pub(crate) fn emit_line(&mut self, rendered: &str) -> Result<(), String> {
        self.memory_budget
            .reserve_output(rendered.len() as u64 + 1)?;
        match &self.output_sink {
            Some(sink) => {
                let mut buffer = sink.borrow_mut();
                buffer.push_str(rendered);
                buffer.push('\n');
            }
            None => println!("{rendered}"),
        }
        Ok(())
    }

    pub(crate) fn reset_for_run(&mut self) {
        self.workspace_root = None;
        self.memory_budget = MemoryBudget::new();
        // Detach the old store so objects retained by the previous run cannot
        // mutate the counters belonging to the reset run when they are dropped.
        self.object_store = Rc::new(RefCell::new(ObjectStore::default()));
        self.module_loading.clear();
        self.module_cache.clear();
        self.execution_depth.set(0);
        self.execution_depth_limit = configured_execution_depth_limit(
            crate::env_compat::env_var("ZEPA_EXECUTION_DEPTH_LIMIT").ok(),
        );
        self.language_scheduler = LanguageScheduler::default();
        self.atomic_write_counter = AtomicU64::new(0);
        self.web_request_ids = AtomicU64::new(1);
        self.pending_raise = None;
        // Close guest databases (rolling back open transactions). The
        // handle counter inside the store keeps increasing so a stale
        // handle value cannot alias a database opened by the next run.
        self.guest_dbs.borrow_mut().clear();
    }

    #[cfg_attr(not(feature = "host"), allow(dead_code))]
    pub(crate) fn guest_dbs(&self) -> &RefCell<crate::stdlib_db::GuestDbStore> {
        &self.guest_dbs
    }

    pub(crate) fn set_pending_raise(&mut self, value: Value) {
        self.pending_raise = Some(value);
    }

    pub(crate) fn take_pending_raise(&mut self) -> Option<Value> {
        self.pending_raise.take()
    }

    pub(crate) fn workspace_root(&self) -> Option<&Path> {
        self.workspace_root.as_deref()
    }

    pub(crate) fn set_workspace_root(&mut self, root: PathBuf) {
        self.workspace_root = Some(root);
    }

    #[cfg(test)]
    pub(crate) fn memory_budget(&self) -> &MemoryBudget {
        &self.memory_budget
    }

    #[allow(dead_code)]
    pub(crate) fn memory_budget_mut(&mut self) -> &mut MemoryBudget {
        &mut self.memory_budget
    }

    pub(crate) fn object_store(&self) -> &Rc<RefCell<ObjectStore>> {
        &self.object_store
    }

    pub(crate) fn memory_budget_stats(&self) -> MemoryBudgetStats {
        self.memory_budget.stats()
    }

    pub(crate) fn reserve_value(&mut self, value: &Value) -> Result<(), String> {
        let bytes = value.logical_size()?;
        self.memory_budget.reserve_bytes(bytes)
    }

    pub(crate) fn reserve_shallow_value(&mut self, value: &Value) -> Result<(), String> {
        let bytes = value.logical_shallow_size()?;
        self.memory_budget.reserve_bytes(bytes)
    }

    /// Charge only the one-slot growth of an `append` result. See
    /// `LOGICAL_LIST_SLOT_BYTES`: elements are charged at materialization,
    /// so re-charging the whole list per append is quadratic double-counting.
    pub(crate) fn reserve_append_delta(&mut self) -> Result<(), String> {
        self.memory_budget.reserve_bytes(LOGICAL_LIST_SLOT_BYTES)
    }

    pub(crate) fn memory_checkpoint(&self) -> MemoryBudgetCheckpoint {
        self.memory_budget.checkpoint()
    }

    pub(crate) fn rollback_memory(&mut self, checkpoint: MemoryBudgetCheckpoint) {
        self.memory_budget.rollback_to(checkpoint);
    }

    pub(crate) fn module_loading(&self) -> &[PathBuf] {
        &self.module_loading
    }

    pub(crate) fn module_loading_mut(&mut self) -> &mut Vec<PathBuf> {
        &mut self.module_loading
    }

    pub(crate) fn module_cache(&self) -> &HashMap<PathBuf, ModuleCacheEntry> {
        &self.module_cache
    }

    pub(crate) fn module_cache_mut(&mut self) -> &mut HashMap<PathBuf, ModuleCacheEntry> {
        &mut self.module_cache
    }

    pub(crate) fn atomic_write_counter(&self) -> &AtomicU64 {
        &self.atomic_write_counter
    }

    pub(crate) fn web_request_ids(&self) -> &AtomicU64 {
        &self.web_request_ids
    }

    #[cfg(test)]
    pub(crate) fn execution_depth(&self) -> usize {
        self.execution_depth.get()
    }

    #[cfg(test)]
    pub(crate) fn increment_execution_depth(&mut self) {
        self.execution_depth.set(self.execution_depth.get() + 1);
    }

    pub(crate) fn execution_depth_handle(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.execution_depth)
    }

    pub(crate) fn execution_depth_limit(&self) -> usize {
        self.execution_depth_limit
    }

    pub(crate) fn schedule_language_task(
        &mut self,
        value: Value,
    ) -> Result<LanguageTaskId, String> {
        self.memory_budget.admit_task()?;
        match self.language_scheduler.schedule(value) {
            Ok(id) => Ok(id),
            Err(error) => {
                self.memory_budget.complete_task();
                Err(error)
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn run_language_tasks_until_idle(&mut self) {
        self.language_scheduler.run_until_idle();
    }

    pub(crate) fn language_task_is_ready(&self, id: LanguageTaskId) -> bool {
        self.language_scheduler.is_ready(id)
    }

    pub(crate) fn cancel_language_task(&mut self, id: LanguageTaskId) -> bool {
        self.language_scheduler.cancel(id)
    }

    pub(crate) fn join_language_task(
        &mut self,
        id: LanguageTaskId,
        poll_budget: Option<usize>,
    ) -> Result<Value, LanguageTaskError> {
        let (result, release_budget) = self.language_scheduler.join(id, poll_budget);
        if release_budget {
            self.memory_budget.complete_task();
        }
        result
    }
}

/// Explicit execution context passed through the runtime entrypoint.
#[derive(Debug, Default)]
pub struct ExecutionContext {
    state: RuntimeState,
}

impl ExecutionContext {
    pub fn new() -> Self {
        Self {
            state: RuntimeState::new(),
        }
    }

    pub(crate) fn reset_for_run(&mut self) {
        self.state.reset_for_run();
    }

    pub(crate) fn state(&self) -> &RuntimeState {
        &self.state
    }

    pub(crate) fn state_mut(&mut self) -> &mut RuntimeState {
        &mut self.state
    }
}

#[cfg(test)]
mod tests {
    use super::ExecutionContext;
    use crate::Value;
    use std::path::Path;
    use std::sync::atomic::Ordering;

    #[test]
    fn configured_budget_bytes_is_bounded_by_default_and_cap() {
        // Unset, unparsable, and below-default values keep the default.
        assert_eq!(super::configured_budget_bytes(None, 64, 256), 64);
        assert_eq!(
            super::configured_budget_bytes(Some("nope".into()), 64, 256),
            64
        );
        assert_eq!(
            super::configured_budget_bytes(Some("32".into()), 64, 256),
            64
        );
        // In-range values are honoured; above-cap values clamp to the cap.
        assert_eq!(
            super::configured_budget_bytes(Some("128".into()), 64, 256),
            128
        );
        assert_eq!(
            super::configured_budget_bytes(Some("1024".into()), 64, 256),
            256
        );
    }

    #[test]
    fn configured_execution_depth_limit_is_bounded_by_default_and_cap() {
        // Unset, unparsable, and below-default values keep the default.
        assert_eq!(super::configured_execution_depth_limit(None), 256);
        assert_eq!(
            super::configured_execution_depth_limit(Some("nope".into())),
            256
        );
        assert_eq!(
            super::configured_execution_depth_limit(Some("64".into())),
            256
        );
        // In-range values are honoured; above-cap values clamp to the cap.
        assert_eq!(
            super::configured_execution_depth_limit(Some("2048".into())),
            2048
        );
        assert_eq!(
            super::configured_execution_depth_limit(Some("100000".into())),
            4096
        );
        // A fresh context carries the default profile unless the
        // environment opts in (the test environment does not set it).
        if crate::env_compat::env_var("ZEPA_EXECUTION_DEPTH_LIMIT").is_err() {
            assert_eq!(ExecutionContext::new().state().execution_depth_limit(), 256);
        }
    }

    #[test]
    fn independent_contexts_do_not_share_runtime_state() {
        let mut first = ExecutionContext::new();
        let second = ExecutionContext::new();

        first
            .state_mut()
            .module_loading_mut()
            .push("first.zp".into());
        first.state_mut().increment_execution_depth();

        assert!(second.state().module_loading().is_empty());
        assert!(second.state().workspace_root().is_none());
        assert_eq!(second.state().execution_depth(), 0);
        assert_eq!(first.state().execution_depth(), 1);
    }

    #[test]
    fn memory_budget_and_object_store_are_isolated_and_reset() {
        let mut first = ExecutionContext::new();
        let second = ExecutionContext::new();
        first.state_mut().memory_budget_mut().set_limits(10, 1, 5);
        first
            .state_mut()
            .memory_budget_mut()
            .reserve_bytes(4)
            .expect("reservation should fit");
        assert!(first
            .state_mut()
            .memory_budget_mut()
            .reserve_bytes(7)
            .is_err());
        first.state_mut().memory_budget_mut().release_bytes(2);
        assert_eq!(first.state().memory_budget().usage(), (2, 0, 0));
        first
            .state_mut()
            .memory_budget_mut()
            .admit_task()
            .expect("first task should fit");
        assert!(first.state_mut().memory_budget_mut().admit_task().is_err());
        first.state_mut().memory_budget_mut().complete_task();
        first
            .state_mut()
            .memory_budget_mut()
            .reserve_output(5)
            .expect("output reservation should fit");
        assert_eq!(second.state().memory_budget().usage(), (0, 0, 0));

        let store = first.state().object_store().clone();
        store.borrow_mut().record_allocation();
        assert_eq!(store.borrow().stats(), (1, 1, 0));
        assert_eq!(
            first.state().memory_budget_stats(),
            super::MemoryBudgetStats {
                max_bytes: 10,
                used_bytes: 2,
                max_tasks: 1,
                admitted_tasks: 0,
                max_output_bytes: 5,
                used_output_bytes: 5,
            }
        );
        first.reset_for_run();
        assert_eq!(first.state().memory_budget().usage(), (0, 0, 0));
        assert_eq!(first.state().object_store().borrow().stats(), (0, 0, 0));
        assert_eq!(store.borrow().stats(), (1, 1, 0));
    }

    #[test]
    fn logical_object_charge_is_bounded_and_deterministic() {
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(100, 1, 100);
        context
            .state_mut()
            .memory_budget_mut()
            .reserve_object(4, 1)
            .expect("the deterministic object charge should fit");
        assert_eq!(context.state().memory_budget().usage(), (100, 0, 0));
        assert!(context
            .state_mut()
            .memory_budget_mut()
            .reserve_object(1, 0)
            .is_err());
        assert_eq!(context.state().memory_budget().usage(), (100, 0, 0));
    }

    #[test]
    fn language_scheduler_is_executor_backed_and_reset_safe() {
        let mut context = ExecutionContext::new();
        let id = context
            .state_mut()
            .schedule_language_task(Value::Number(7))
            .expect("language task should be admitted");
        assert!(!context.state().language_task_is_ready(id));
        assert_eq!(context.state().memory_budget().usage(), (0, 1, 0));
        context.state_mut().run_language_tasks_until_idle();
        assert!(context.state().language_task_is_ready(id));
        assert_eq!(
            context.state_mut().join_language_task(id, None),
            Ok(Value::Number(7))
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
        assert_eq!(
            context.state_mut().join_language_task(id, None),
            Err(super::LanguageTaskError::AlreadyJoined)
        );
        assert_eq!(
            context.state_mut().join_language_task(id + 100, None),
            Err(super::LanguageTaskError::UnknownTask)
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));

        let pending_id = context
            .state_mut()
            .schedule_language_task(Value::Number(9))
            .expect("second language task should be admitted");
        context.reset_for_run();
        assert!(!context.state().language_task_is_ready(pending_id));
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
    }

    #[test]
    fn cancelled_and_timed_out_tasks_release_budget_once() {
        let mut context = ExecutionContext::new();
        let cancelled = context
            .state_mut()
            .schedule_language_task(Value::Number(1))
            .expect("cancelled task should be admitted");
        assert!(context.state_mut().cancel_language_task(cancelled));
        assert_eq!(context.state().memory_budget().usage(), (0, 1, 0));
        assert_eq!(
            context.state_mut().join_language_task(cancelled, None),
            Err(super::LanguageTaskError::Cancelled)
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
        assert!(!context.state_mut().cancel_language_task(cancelled));
        assert_eq!(
            context.state_mut().join_language_task(cancelled, None),
            Err(super::LanguageTaskError::AlreadyJoined)
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));

        let timed_out = context
            .state_mut()
            .schedule_language_task(Value::Number(2))
            .expect("timed-out task should be admitted");
        assert_eq!(
            context.state_mut().join_language_task(timed_out, Some(0)),
            Err(super::LanguageTaskError::TimedOut)
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
        assert_eq!(
            context.state_mut().join_language_task(timed_out, Some(0)),
            Err(super::LanguageTaskError::AlreadyJoined)
        );
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
    }

    #[test]
    fn reset_for_run_clears_module_and_depth_state() {
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .set_workspace_root(Path::new("/workspace").into());
        context
            .state_mut()
            .module_loading_mut()
            .push("module.zp".into());
        context.state_mut().increment_execution_depth();
        context.reset_for_run();

        assert!(context.state().workspace_root().is_none());
        assert!(context.state().module_loading().is_empty());
        assert!(context.state().module_cache().is_empty());
        assert_eq!(context.state().execution_depth(), 0);
    }

    #[test]
    fn atomic_write_counter_is_isolated_and_reset() {
        let mut first = ExecutionContext::new();
        let second = ExecutionContext::new();

        let c1_1 = first
            .state()
            .atomic_write_counter()
            .fetch_add(1, Ordering::Relaxed);
        let c1_2 = first
            .state()
            .atomic_write_counter()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(c1_1, 0);
        assert_eq!(c1_2, 1);

        let c2_1 = second
            .state()
            .atomic_write_counter()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(c2_1, 0);

        first.reset_for_run();
        let c1_after = first
            .state()
            .atomic_write_counter()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(c1_after, 0);
    }

    #[test]
    fn web_request_ids_is_isolated_and_reset() {
        let mut first = ExecutionContext::new();
        let second = ExecutionContext::new();

        let w1_1 = first
            .state()
            .web_request_ids()
            .fetch_add(1, Ordering::Relaxed);
        let w1_2 = first
            .state()
            .web_request_ids()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(w1_1, 1);
        assert_eq!(w1_2, 2);

        let w2_1 = second
            .state()
            .web_request_ids()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(w2_1, 1);

        first.reset_for_run();
        let w1_after = first
            .state()
            .web_request_ids()
            .fetch_add(1, Ordering::Relaxed);
        assert_eq!(w1_after, 1);
    }
}
