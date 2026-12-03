use bw_app::{
    AppState, DeleteInternalDocReq, GuardedMachineActionReq, InternalDocDto,
    MachineBackupDto, MachineConnectReq, MachineStatusDto, SafeWriteRegisterReq,
};
use bw_cad::Document;
use bw_cam::CamPlan;
use eframe::egui;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug, Clone)]
pub struct MachineSyncPayload {
    pub machine_status: MachineStatusDto,
    pub machine_conn: Option<MachineConnectReq>,
    pub machine_backups: Vec<MachineBackupDto>,
    pub machine_docs: Vec<InternalDocDto>,
    pub simulated_regs: BTreeMap<u16, u32>,
    pub simulate_mode: bool,
}

#[derive(Debug, Clone)]
pub enum MachineTask {
    Connect(MachineConnectReq),
    Disconnect,
    ExecuteGuarded {
        req: GuardedMachineActionReq,
        doc_snapshot: Option<Box<(Document, Option<CamPlan>)>>,
    },
    CaptureBackup(Option<String>),
    DeleteInternalDoc(DeleteInternalDocReq),
    WriteRegisterSafe(SafeWriteRegisterReq),
}

#[derive(Debug, Clone)]
pub struct MachineWorkerResponse {
    pub action_label: String,
    pub result: Result<MachineSyncPayload, String>,
}

pub struct MachineWorkerHandle {
    tx: Sender<(MachineTask, Option<egui::Context>)>,
    rx: Receiver<MachineWorkerResponse>,
    pub busy: bool,
}

impl Default for MachineWorkerHandle {
    fn default() -> Self {
        Self::spawn()
    }
}

impl MachineWorkerHandle {
    pub fn spawn() -> Self {
        let (tx, rx_in) = mpsc::channel::<(MachineTask, Option<egui::Context>)>();
        let (tx_out, rx) = mpsc::channel::<MachineWorkerResponse>();

        thread::Builder::new()
            .name("beeworks-machine-worker".to_string())
            .spawn(move || {
                let mut worker_state = AppState::new_demo();
                while let Ok((task, ctx_opt)) = rx_in.recv() {
                    let (label, res) = Self::process_task(&mut worker_state, task);
                    let _ = tx_out.send(MachineWorkerResponse {
                        action_label: label,
                        result: res,
                    });
                    if let Some(ctx) = ctx_opt {
                        ctx.request_repaint();
                    }
                }
            })
            .expect("failed to spawn BeeWorks machine worker thread");

        Self {
            tx,
            rx,
            busy: false,
        }
    }

    fn sync_from_worker(state: &AppState) -> MachineSyncPayload {
        MachineSyncPayload {
            machine_status: state.machine_status.clone(),
            machine_conn: state.machine_conn.clone(),
            machine_backups: state.machine_backups.clone(),
            machine_docs: state.machine_docs.clone(),
            simulated_regs: state.simulated_regs.clone(),
            simulate_mode: state.simulate_mode,
        }
    }

    fn process_task(
        worker_state: &mut AppState,
        task: MachineTask,
    ) -> (String, Result<MachineSyncPayload, String>) {
        match task {
            MachineTask::Connect(req) => {
                let res = worker_state
                    .machine_connect_readonly(req)
                    .map(|_| Self::sync_from_worker(worker_state));
                ("Conexão com controladora".to_string(), res)
            }
            MachineTask::Disconnect => {
                worker_state.machine_disconnect();
                (
                    "Desconexão da controladora".to_string(),
                    Ok(Self::sync_from_worker(worker_state)),
                )
            }
            MachineTask::ExecuteGuarded { req, doc_snapshot } => {
                if let Some(boxed) = doc_snapshot {
                    let (doc, cam_plan) = *boxed;
                    let tab = worker_state.active_tab_mut();
                    tab.doc = doc;
                    tab.cam_plan = cam_plan;
                }
                let action_name = req.action.clone();
                let res = worker_state
                    .machine_execute_guarded(req)
                    .map(|_| Self::sync_from_worker(worker_state));
                (format!("Comando '{action_name}'"), res)
            }
            MachineTask::CaptureBackup(label) => {
                let res = worker_state
                    .machine_capture_backup(label)
                    .map(|_| Self::sync_from_worker(worker_state));
                ("Captura de backup de registradores".to_string(), res)
            }
            MachineTask::DeleteInternalDoc(req) => {
                let res = worker_state
                    .machine_delete_internal_doc(req)
                    .map(|_| Self::sync_from_worker(worker_state));
                ("Exclusão de arquivo interno".to_string(), res)
            }
            MachineTask::WriteRegisterSafe(req) => {
                let res = worker_state
                    .machine_write_register_safe(req)
                    .map(|_| Self::sync_from_worker(worker_state));
                ("Escrita verificada de registrador".to_string(), res)
            }
        }
    }

    pub fn send(&mut self, task: MachineTask, ctx: Option<egui::Context>) {
        self.busy = true;
        let _ = self.tx.send((task, ctx));
    }

    pub fn poll(&mut self) -> Vec<MachineWorkerResponse> {
        let mut out = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            self.busy = false;
            out.push(msg);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bw_app::MachineLifecycleState;

    #[test]
    fn worker_connects_offline_guards_physical_ops_and_downloads_job() {
        let mut state = AppState::new_demo();
        let (_, conn_res) = MachineWorkerHandle::process_task(
            &mut state,
            MachineTask::Connect(MachineConnectReq {
                mode: "usb".to_string(),
                usb_port: Some("COM5".to_string()),
                udp_ip: None,
                timeout_ms: Some(300),
                simulate_offline: Some(true),
            }),
        );
        let payload = conn_res.expect("offline simulated connect should succeed");
        assert_eq!(payload.machine_status.state, MachineLifecycleState::ConnectedReadOnly);

        // Unconfirmed download must be blocked by safety guard
        let (_, blocked) = MachineWorkerHandle::process_task(
            &mut state,
            MachineTask::ExecuteGuarded {
                req: GuardedMachineActionReq {
                    action: "download".to_string(),
                    axis: None,
                    delta_mm: None,
                    doc_name: Some("TEST01".to_string()),
                    confirmed_by_operator: false,
                },
                doc_snapshot: None,
            },
        );
        assert!(blocked.is_err());

        // Confirmed download compiles & uploads cleanly in simulated mode
        let (_, dl_ok) = MachineWorkerHandle::process_task(
            &mut state,
            MachineTask::ExecuteGuarded {
                req: GuardedMachineActionReq {
                    action: "download".to_string(),
                    axis: None,
                    delta_mm: None,
                    doc_name: Some("TEST01".to_string()),
                    confirmed_by_operator: true,
                },
                doc_snapshot: None,
            },
        );
        let dl_payload = dl_ok.expect("confirmed download should succeed");
        assert!(dl_payload.machine_docs.iter().any(|d| d.name == "TEST01"));
    }
}
