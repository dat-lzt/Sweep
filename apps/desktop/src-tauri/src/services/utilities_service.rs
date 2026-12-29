use std::process::Child;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::error::SweepError;
use crate::domain::utilities::{ExternalVolume, KeepAwakeMode, KeepAwakeStatus, PrivacyStatus};
use crate::infra::platform::PlatformAdapter;

struct AwakeState {
    mode: KeepAwakeMode,
    expires_at_ms: Option<i64>,
    child: Option<Child>,
}

pub struct UtilitiesService {
    awake: Mutex<AwakeState>,
}

impl Default for UtilitiesService {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for UtilitiesService {
    fn drop(&mut self) {
        if let Ok(mut state) = self.awake.lock() {
            if let Some(mut child) = state.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl UtilitiesService {
    pub fn new() -> Self {
        Self {
            awake: Mutex::new(AwakeState {
                mode: KeepAwakeMode::Off,
                expires_at_ms: None,
                child: None,
            }),
        }
    }

    pub fn get_keep_awake(&self) -> KeepAwakeStatus {
        let mut state = self.awake.lock().unwrap_or_else(|e| e.into_inner());
        refresh_child_state(&mut state);
        #[cfg(target_os = "macos")]
        let (supported, reason_key) = (true, None);
        #[cfg(not(target_os = "macos"))]
        let (supported, reason_key) = (false, Some("utilities.keepAwakeUnsupported".to_string()));
        KeepAwakeStatus {
            active: state.mode != KeepAwakeMode::Off,
            mode: state.mode,
            expires_at_ms: state.expires_at_ms,
            supported,
            reason_key,
        }
    }

    pub fn set_keep_awake(&self, mode: KeepAwakeMode) -> Result<KeepAwakeStatus, SweepError> {
        let mut state = self.awake.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut child) = state.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        state.mode = KeepAwakeMode::Off;
        state.expires_at_ms = None;

        if mode == KeepAwakeMode::Off {
            return Ok(KeepAwakeStatus {
                active: false,
                mode: KeepAwakeMode::Off,
                expires_at_ms: None,
                supported: cfg!(target_os = "macos"),
                reason_key: if cfg!(target_os = "macos") {
                    None
                } else {
                    Some("utilities.keepAwakeUnsupported".to_string())
                },
            });
        }

        #[cfg(target_os = "macos")]
        {
            use std::process::{Command, Stdio};
            let mut cmd = Command::new("/usr/bin/caffeinate");
            cmd.args(["-d", "-i"]);
            let expires_at_ms = mode.duration_secs().map(|secs| {
                cmd.arg("-t").arg(secs.to_string());
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                now_ms.saturating_add((secs * 1000) as i64)
            });
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let child = cmd
                .spawn()
                .map_err(|e| SweepError::io(None, format!("caffeinate_spawn:{e}")))?;
            state.child = Some(child);
            state.mode = mode;
            state.expires_at_ms = expires_at_ms;
            Ok(KeepAwakeStatus {
                active: true,
                mode,
                expires_at_ms,
                supported: true,
                reason_key: None,
            })
        }

        #[cfg(not(target_os = "macos"))]
        {
            let _ = SystemTime::now().duration_since(UNIX_EPOCH);
            Ok(KeepAwakeStatus {
                active: false,
                mode: KeepAwakeMode::Off,
                expires_at_ms: None,
                supported: false,
                reason_key: Some("utilities.keepAwakeUnsupported".to_string()),
            })
        }
    }

    pub fn list_volumes(&self, adapter: &dyn PlatformAdapter) -> Vec<ExternalVolume> {
        adapter.list_external_volumes()
    }

    pub fn eject_volume(
        &self,
        adapter: &dyn PlatformAdapter,
        device_id: &str,
    ) -> Result<(), SweepError> {
        adapter.eject_external_volume(device_id)
    }

    pub fn privacy_status(&self, adapter: &dyn PlatformAdapter) -> PrivacyStatus {
        adapter.privacy_status()
    }
}

fn refresh_child_state(state: &mut AwakeState) {
    let exited = state
        .child
        .as_mut()
        .is_some_and(|c| matches!(c.try_wait(), Ok(Some(_)) | Err(_)));
    if exited {
        state.child = None;
        state.mode = KeepAwakeMode::Off;
        state.expires_at_ms = None;
    }
}
