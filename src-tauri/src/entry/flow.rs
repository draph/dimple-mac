//! Write flow: prepare, confirm, execute and recover icon operations.
use super::*;
use crate::{
    localization::AppError,
    operation::{self, ItemStatus, Phase},
    targets,
};
use tauri::Manager;

pub(super) fn begin_prepare(
    s: &mut Snapshot,
    input: &operation::Request,
) -> Result<Vec<targets::Target>, AppError> {
    if s.busy() {
        return Err(AppError::reason("busy", "busy"));
    }
    if s.operation.is_some() {
        return Err(crate::icon::error("edit"));
    }
    if s.revision != input.revision {
        return Err(AppError::reason("target_changed", "changed"));
    }
    if let operation::Action::Apply {
        badge_id, params, ..
    } = &input.action
        && (s.badge_error.is_some()
            || !operation::allows_apply(badge_id, params)
            || *badge_id != s.badge.id
            || *params != s.params
            || !s.badge.effects.contains(&params.effect))
    {
        return Err(AppError::reason("invalid_input", "asset"));
    }
    let selected = operation::resolve(
        &input.target_ids,
        &s.items
            .iter()
            .filter_map(|i| {
                i.identity.clone().map(|identity| targets::Target {
                    id: i.id.clone(),
                    path: i.path.clone(),
                    actual_path: i.actual_path.clone(),
                    linked: i.linked,
                    identity,
                    aliases: i.aliases.clone(),
                })
            })
            .collect::<Vec<_>>(),
    )?;
    s.preparing = true;
    s.request += 1;
    Ok(selected)
}
pub(super) fn finish_prepare(
    s: &mut Snapshot,
    token: u64,
    result: Result<operation::Prepared, AppError>,
) -> Result<operation::Summary, AppError> {
    if s.request != token {
        return Err(AppError::reason("target_changed", "changed"));
    }
    s.preparing = false;
    result.map(|prepared| {
        let summary = prepared.summary();
        s.prepared = Some(std::sync::Arc::new(prepared));
        summary
    })
}
#[tauri::command]
pub async fn prepare_operation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    request: String,
) -> Result<operation::Summary, AppError> {
    let input = operation::parse(&request)?;
    drop(request);
    let (selected, token) = {
        let inbox = app.state::<Inbox>();
        let mut s = inbox.0.lock().unwrap();
        let selected = begin_prepare(&mut s, &input)?;
        let token = s.request;
        commit_update(&app, s);
        (selected, token)
    };
    let result =
        tauri::async_runtime::spawn_blocking(move || operation::Prepared::build(input, selected))
            .await
            .unwrap_or_else(|_| Err(AppError::reason("invalid_input", "check")));
    let inbox = app.state::<Inbox>();
    let mut s = inbox.0.lock().unwrap();
    let result = finish_prepare(&mut s, token, result);
    commit_update(&app, s);
    result
}
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryMode {
    RetryFailed,
    ContinuePending,
}
impl RecoveryMode {
    fn status(self) -> ItemStatus {
        match self {
            Self::RetryFailed => ItemStatus::Failed,
            Self::ContinuePending => ItemStatus::Pending,
        }
    }
}
pub(super) fn recovery_available(s: &Snapshot, mode: RecoveryMode) -> bool {
    !s.busy()
        && !s.quit_pending
        && s.retained.is_some()
        && s.operation.as_ref().is_some_and(|p| {
            p.phase == Phase::Completed
                && !p.items.iter().any(|i| i.status == ItemStatus::Unknown)
                && p.items.iter().any(|i| i.status == mode.status())
        })
}
pub(super) fn begin_recovery(
    s: &mut Snapshot,
    operation_id: &str,
    expected_revision: u64,
    mode: RecoveryMode,
) -> Result<operation::Prepared, AppError> {
    if s.revision != expected_revision
        || s.operation
            .as_ref()
            .is_none_or(|p| p.operation_id != operation_id)
    {
        return Err(AppError::reason("target_changed", "operation"));
    }
    if !recovery_available(s, mode) {
        return Err(crate::icon::error("busy"));
    }
    let previous = s.operation.as_ref().unwrap().clone();
    let ids: Vec<_> = previous
        .items
        .iter()
        .filter(|i| i.status == mode.status())
        .map(|i| i.target_id.clone())
        .collect();
    let mut p = s.retained.as_ref().unwrap().as_ref().clone();
    let selected: Vec<_> = p
        .targets
        .iter()
        .cloned()
        .zip(p.fingerprints.iter().cloned())
        .filter(|(t, _)| ids.contains(&t.id))
        .collect();
    (p.targets, p.fingerprints) = selected.into_iter().unzip();
    p.id = targets::next_id("operation");
    p.previous = Some(previous);
    p.confirmation_ids = Some(vec![]);
    s.preparing = true;
    s.request += 1;
    Ok(p)
}
#[tauri::command]
pub async fn prepare_recovery<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    operation_id: String,
    expected_revision: u64,
    mode: RecoveryMode,
) -> Result<operation::Summary, AppError> {
    let (p, token) = {
        let inbox = app.state::<Inbox>();
        let mut s = inbox.0.lock().unwrap();
        let p = begin_recovery(&mut s, &operation_id, expected_revision, mode)?;
        let token = s.request;
        commit_update(&app, s);
        (p, token)
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut current = p.refreshed()?;
        current.confirmation_ids = Some(current.changed_consent(&p));
        Ok(current)
    })
    .await
    .unwrap_or_else(|_| Err(AppError::reason("invalid_input", "check")));
    let inbox = app.state::<Inbox>();
    let mut s = inbox.0.lock().unwrap();
    let result = finish_prepare(&mut s, token, result);
    commit_update(&app, s);
    result
}
pub(super) fn stop(s: &mut Snapshot, operation_id: &str) -> Result<(), AppError> {
    let p = s
        .operation
        .as_mut()
        .filter(|p| p.operation_id == operation_id)
        .ok_or_else(|| AppError::reason("target_changed", "operation"))?;
    if !p.phase.active() {
        return Err(crate::icon::error("busy"));
    }
    p.stopped = true;
    p.sequence += 1;
    Ok(())
}
#[tauri::command]
pub fn stop_operation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    operation_id: String,
) -> Result<(), AppError> {
    let inbox = app.state::<Inbox>();
    let mut s = inbox.0.lock().unwrap();
    stop(&mut s, &operation_id)?;
    commit_update(&app, s);
    Ok(())
}
#[tauri::command]
pub fn cancel_prepared<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    operation_id: String,
) -> Result<(), AppError> {
    let inbox = app.state::<Inbox>();
    let mut s = inbox.0.lock().unwrap();
    if s.preparing || s.operation.as_ref().is_some_and(|p| p.busy()) {
        return Err(AppError::reason("busy", "busy"));
    }
    if s.prepared.as_ref().is_none_or(|p| p.id != operation_id) {
        return Err(AppError::reason("target_changed", "operation"));
    }
    s.prepared = None;
    if s.operation.is_none() {
        s.retained = None;
    }
    commit_update(&app, s);
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationState {
    revision: u64,
    prepared: Option<operation::Summary>,
    progress: Option<operation::Progress>,
    can_stop: bool,
    pub(super) can_retry: bool,
    pub(super) can_continue: bool,
}
#[tauri::command]
pub fn get_operation<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> OperationState {
    let inbox = app.state::<Inbox>();
    let s = inbox.0.lock().unwrap();
    operation_state(&s)
}
pub(super) fn operation_state(s: &Snapshot) -> OperationState {
    OperationState {
        revision: s.revision,
        prepared: if s.operation.as_ref().is_some_and(|p| p.busy()) {
            None
        } else {
            s.prepared.as_ref().map(|p| p.summary())
        },
        progress: s.operation.clone(),
        can_stop: s.operation.as_ref().is_some_and(|p| {
            p.phase.active()
                && !p.stopped
                && p.items.iter().any(|i| i.status == ItemStatus::Pending)
        }),
        can_retry: recovery_available(s, RecoveryMode::RetryFailed),
        can_continue: recovery_available(s, RecoveryMode::ContinuePending),
    }
}
pub fn session<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> (Snapshot, OperationState) {
    let inbox = app.state::<Inbox>();
    let s = inbox.0.lock().unwrap();
    (s.clone(), operation_state(&s))
}
pub(super) fn claim_commit(
    s: &mut Snapshot,
    operation_id: &str,
    token: Option<&str>,
) -> Result<Option<std::sync::Arc<operation::Prepared>>, AppError> {
    if let Some(progress) = &s.operation {
        if progress.operation_id == operation_id {
            return Ok(None);
        }
        if progress.busy() {
            return Err(crate::icon::error("busy"));
        }
    }
    let p = s
        .prepared
        .as_ref()
        .filter(|p| p.id == operation_id)
        .ok_or_else(|| crate::icon::error("operation"))?;
    if p.needs_confirmation() && token != Some(p.token.as_str()) {
        return Err(crate::icon::error("confirmation"));
    }
    let mut progress = p
        .previous
        .clone()
        .unwrap_or_else(|| operation::Progress::new(p));
    progress.operation_id = p.id.clone();
    progress.phase = Phase::Checking;
    progress.sequence += 1;
    progress.slow = false;
    progress.stopped = false;
    for item in &mut progress.items {
        if p.targets.iter().any(|t| t.id == item.target_id) {
            item.status = ItemStatus::Pending;
            item.error = None;
        }
    }
    if p.previous.is_none() {
        s.retained = Some(p.clone());
    } else {
        let retained = std::sync::Arc::make_mut(s.retained.as_mut().unwrap());
        for (target, fingerprint) in p.targets.iter().zip(&p.fingerprints) {
            let index = retained
                .targets
                .iter()
                .position(|t| t.id == target.id)
                .unwrap();
            if fingerprint.is_ok() {
                retained.fingerprints[index] = fingerprint.clone();
            }
        }
    }
    s.operation = Some(progress);
    Ok(Some(p.clone()))
}
#[tauri::command]
pub fn commit_operation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    operation_id: String,
    confirmation_token: Option<String>,
) -> Result<(), AppError> {
    let p = {
        let inbox = app.state::<Inbox>();
        let mut s = inbox.0.lock().unwrap();
        let p = claim_commit(&mut s, &operation_id, confirmation_token.as_deref())?;
        commit_update(&app, s);
        p
    };
    if let Some(p) = p {
        tauri::async_runtime::spawn_blocking(move || execute_operation(app, p));
    }
    Ok(())
}
pub(super) fn progress<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    f: impl FnOnce(&mut operation::Progress),
) {
    update(app, |s| {
        if let Some(p) = s.operation.as_mut() {
            f(p);
            p.sequence += 1;
        }
    });
}
pub(super) fn execute_operation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    p: std::sync::Arc<operation::Prepared>,
) {
    execute_with_writer(app, p, crate::icon::write, WRITE_WAIT);
}
pub(super) const WRITE_WAIT: [std::time::Duration; 2] = [
    std::time::Duration::from_secs(10),
    std::time::Duration::from_secs(20),
];
pub(super) fn execute_with_writer<R: tauri::Runtime, F>(
    app: tauri::AppHandle<R>,
    p: std::sync::Arc<operation::Prepared>,
    write: F,
    waits: [std::time::Duration; 2],
) where
    F: Fn(&targets::Target, &crate::icon::Fingerprint, Option<&[u8]>) -> Result<(), AppError>
        + Clone
        + Send
        + 'static,
{
    use std::sync::mpsc;
    // No item starts before renewed consent for the affected subset is collected.
    let current = match p.refreshed() {
        Ok(current) => current,
        Err(e) => {
            update(&app, |s| {
                s.prepared = None;
                let v = s.operation.as_mut().unwrap();
                v.phase = Phase::Completed;
                v.sequence += 1;
                for item in &mut v.items {
                    if !v.stopped && p.targets.iter().any(|t| t.id == item.target_id) {
                        item.status = ItemStatus::Failed;
                        item.error = Some(e.clone());
                    }
                }
            });
            finish_quit(&app);
            return;
        }
    };
    let changed = current.changed_consent(&p);
    if !changed.is_empty() {
        let inbox = app.state::<Inbox>();
        let mut s = inbox.0.lock().unwrap();
        if !s.quit_pending && !s.operation.as_ref().unwrap().stopped {
            let mut current = current;
            current.confirmation_ids = Some(changed);
            s.operation = p.previous.clone();
            s.prepared = Some(std::sync::Arc::new(current));
            commit_update(&app, s);
            finish_quit(&app);
            return;
        }
    }
    let p = std::sync::Arc::new(current);
    for index in 0..p.targets.len() {
        {
            let inbox = app.state::<Inbox>();
            let mut s = inbox.0.lock().unwrap();
            let quit = s.quit_pending;
            let v = s.operation.as_mut().unwrap();
            if quit || v.stopped {
                break;
            }
            let item_index = v
                .items
                .iter()
                .position(|i| i.target_id == p.targets[index].id)
                .unwrap();
            if let Err(e) = &p.fingerprints[index] {
                v.items[item_index].status = ItemStatus::Failed;
                v.items[item_index].error = Some(e.clone());
                v.sequence += 1;
                commit_update(&app, s);
                continue;
            }
            v.phase = Phase::Running;
            v.items[item_index].status = ItemStatus::Running;
            v.slow = false;
            v.sequence += 1;
            commit_update(&app, s);
        }
        let (tx, rx) = mpsc::channel();
        let writing = p.clone();
        let write = write.clone();
        std::thread::spawn(move || {
            let result = write(
                &writing.targets[index],
                writing.fingerprints[index].as_ref().unwrap(),
                writing.icon.as_deref(),
            );
            let _ = tx.send(result);
        });
        let result = wait_for_write(rx, waits[0], waits[1], |unknown| {
            progress(&app, |v| {
                v.slow = true;
                if unknown {
                    let item = v
                        .items
                        .iter_mut()
                        .find(|i| i.target_id == p.targets[index].id)
                        .unwrap();
                    item.status = ItemStatus::Unknown;
                    v.stopped = true;
                }
            });
        });
        // A missing result means the writer died and may still have written; fail closed.
        let uncertain = result
            .as_ref()
            .is_none_or(|r| r.as_ref().is_err_and(crate::icon::is_uncertain));
        progress(&app, |v| {
            v.slow = false;
            let item = v
                .items
                .iter_mut()
                .find(|i| i.target_id == p.targets[index].id)
                .unwrap();
            if uncertain {
                v.phase = Phase::Uncertain;
                item.status = ItemStatus::Unknown;
                item.error = Some(crate::icon::error("uncertain"));
                v.stopped = true;
            } else {
                match result.unwrap() {
                    Ok(()) => item.status = ItemStatus::Succeeded,
                    Err(e) => {
                        item.status = ItemStatus::Failed;
                        item.error = Some(e);
                    }
                }
            }
        });
        // A returned uncertain result keeps writes blocked, but no longer delays normal exit.
        if uncertain {
            finish_quit(&app);
            return;
        }
    }
    update(&app, |s| {
        s.prepared = None;
        let v = s.operation.as_mut().unwrap();
        v.phase = Phase::Completed;
        v.sequence += 1;
    });
    finish_quit(&app);
}
pub(super) fn wait_for_write<T>(
    rx: std::sync::mpsc::Receiver<T>,
    slow: std::time::Duration,
    uncertain: std::time::Duration,
    mut feedback: impl FnMut(bool),
) -> Option<T> {
    use std::sync::mpsc::RecvTimeoutError;
    match rx.recv_timeout(slow) {
        Ok(r) => Some(r),
        Err(RecvTimeoutError::Timeout) => {
            feedback(false);
            match rx.recv_timeout(uncertain) {
                Ok(r) => Some(r),
                Err(RecvTimeoutError::Timeout) => {
                    feedback(true);
                    // Never cancel a system write already in progress; wait for its definite result.
                    rx.recv().ok()
                }
                Err(_) => None,
            }
        }
        Err(_) => None,
    }
}
