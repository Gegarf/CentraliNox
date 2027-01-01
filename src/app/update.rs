use crate::update::{self, AvailableUpdate, ReleaseAvailability};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(crate) struct UpdateState {
    pub(crate) check_receiver: Option<Receiver<Result<ReleaseAvailability, String>>>,
    pub(crate) download_receiver: Option<Receiver<Result<(), String>>>,
    pub(crate) available: Option<AvailableUpdate>,
    pub(crate) status: Option<String>,
    pub(crate) should_exit: bool,
}

impl UpdateState {
    pub(crate) fn check_for_updates(&mut self) {
        if self.check_receiver.is_some() || self.download_receiver.is_some() {
            return;
        }
        self.available = None;
        self.status = Some("Vérification en cours…".to_owned());
        let (sender, receiver) = mpsc::channel();
        self.check_receiver = Some(receiver);
        std::thread::spawn(move || {
            let result = update::check_latest_release();
            let _ = sender.send(result);
        });
    }

    pub(crate) fn download_update(&mut self) {
        if self.download_receiver.is_some() {
            return;
        }
        let Some(update) = self.available.clone() else {
            return;
        };
        self.status = Some("Téléchargement de la mise à jour…".to_owned());
        let (sender, receiver) = mpsc::channel();
        self.download_receiver = Some(receiver);
        std::thread::spawn(move || {
            let result = update::install::download_and_install_update(&update);
            let _ = sender.send(result);
        });
    }

    pub(crate) fn is_active(&self) -> bool {
        self.check_receiver.is_some() || self.download_receiver.is_some()
    }

    pub(crate) fn poll(&mut self) {
        match poll_task(&mut self.check_receiver) {
            Some(Ok(Ok(ReleaseAvailability::Available(update)))) => {
                self.available = Some(update);
                self.status = None;
            }
            Some(Ok(Ok(ReleaseAvailability::UpToDate))) => {
                self.available = None;
                self.status = Some("✓ CentraliNox est à jour.".to_owned());
            }
            Some(Ok(Ok(ReleaseAvailability::Pending(version)))) => {
                self.available = None;
                self.status = Some(format!(
                    "Mise à jour pas encore disponible. Les fichiers de la version {version} sont en cours de publication."
                ));
            }
            Some(Ok(Err(error))) => {
                self.available = None;
                self.status = Some(format!("Vérification impossible : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.available = None;
                self.status = Some("La vérification des mises à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        match poll_task(&mut self.download_receiver) {
            Some(Ok(Ok(()))) => {
                self.status =
                    Some("Mise à jour téléchargée. Redémarrage pour l’installer…".to_owned());
                self.should_exit = true;
            }
            Some(Ok(Err(error))) => {
                self.status = Some(format!("Échec de la mise à jour : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.status = Some("Le téléchargement de la mise à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }
}

pub(crate) fn is_error_status(status: &str) -> bool {
    status.starts_with("Échec")
        || status.starts_with("Vérification impossible")
        || status.starts_with("La vérification")
        || status.starts_with("Le téléchargement")
}

fn poll_task<T>(task: &mut Option<Receiver<T>>) -> Option<Result<T, TryRecvError>> {
    let result = task.as_ref()?.try_recv();
    if !matches!(&result, Err(TryRecvError::Empty)) {
        *task = None;
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_task_keeps_pending_and_drops_finished_tasks() {
        let (sender, receiver) = mpsc::channel();
        let mut task = Some(receiver);
        assert!(matches!(
            poll_task(&mut task),
            Some(Err(TryRecvError::Empty))
        ));
        assert!(task.is_some());

        sender.send(42).unwrap();
        assert!(matches!(poll_task(&mut task), Some(Ok(42))));
        assert!(task.is_none());

        let (sender, receiver) = mpsc::channel::<()>();
        drop(sender);
        let mut task = Some(receiver);
        assert!(matches!(
            poll_task(&mut task),
            Some(Err(TryRecvError::Disconnected))
        ));
        assert!(task.is_none());
    }

    #[test]
    fn poll_handles_update_results() {
        let (sender, receiver) = mpsc::channel();
        let mut state = UpdateState {
            check_receiver: Some(receiver),
            ..Default::default()
        };
        sender.send(Ok(ReleaseAvailability::UpToDate)).unwrap();
        state.poll();
        assert!(state.check_receiver.is_none());
        assert_eq!(state.status.as_deref(), Some("✓ CentraliNox est à jour."));
    }

    #[test]
    fn successful_download_requests_exit() {
        let (sender, receiver) = mpsc::channel();
        let mut state = UpdateState {
            download_receiver: Some(receiver),
            ..Default::default()
        };
        sender.send(Ok(())).unwrap();
        state.poll();
        assert!(state.download_receiver.is_none());
        assert!(state.should_exit);
    }

    #[test]
    fn all_update_failures_are_errors() {
        assert!(is_error_status("Échec de la mise à jour : réseau"));
        assert!(is_error_status("Vérification impossible : réseau"));
        assert!(is_error_status(
            "La vérification des mises à jour a échoué."
        ));
        assert!(is_error_status(
            "Le téléchargement de la mise à jour a échoué."
        ));
        assert!(!is_error_status("✓ CentraliNox est à jour."));
    }
}
